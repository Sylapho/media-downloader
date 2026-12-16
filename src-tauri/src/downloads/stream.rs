//! Dedicated streaming adapter. Unlike metadata extraction, no transcript is
//! accumulated or logged. Both pipes are drained with bounded lines and volume.
use super::{DownloadError, ErrorCode, Phase};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::AsyncReadExt;

pub(super) struct Request {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub directory: PathBuf,
    pub deadline: Duration,
}

async fn drain(
    mut reader: impl tokio::io::AsyncRead + Unpin,
    stdout: bool,
    phase: &(impl Fn(Phase) + Sync),
) -> Result<Option<PathBuf>, DownloadError> {
    let mut buffer = [0; 4096];
    let mut line = Vec::new();
    let mut total = 0usize;
    let mut output = None;
    loop {
        let count = reader
            .read(&mut buffer)
            .await
            .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))?;
        if count == 0 {
            break;
        }
        total += count;
        if total > 64 * 1024 * 1024 {
            return Err(DownloadError::new(ErrorCode::OutputLimit));
        }
        for byte in &buffer[..count] {
            if *byte == b'\n' {
                consume(&line, stdout, phase, &mut output)?;
                line.clear();
            } else if *byte != b'\r' {
                if line.len() == 8192 {
                    return Err(DownloadError::new(ErrorCode::OutputLimit));
                }
                line.push(*byte);
            }
        }
    }
    if !line.is_empty() {
        consume(&line, stdout, phase, &mut output)?;
    }
    Ok(output)
}

fn consume(
    line: &[u8],
    stdout: bool,
    phase: &impl Fn(Phase),
    output: &mut Option<PathBuf>,
) -> Result<(), DownloadError> {
    match line {
        b"__MD_DOWNLOAD__" => phase(Phase::Downloading),
        b"__MD_PROCESS__" => phase(Phase::PostProcessing),
        _ if stdout && line.starts_with(b"__MD_FILE__") => {
            if output.is_some() {
                return Err(DownloadError::new(ErrorCode::InvalidOutput));
            }
            let path: String = serde_json::from_slice(&line[b"__MD_FILE__".len()..])
                .map_err(|_| DownloadError::new(ErrorCode::InvalidOutput))?;
            *output = Some(PathBuf::from(path));
        }
        _ => {} // Never forward extractor titles, signed URLs or diagnostics.
    }
    Ok(())
}

pub(super) async fn run(
    request: Request,
    phase: impl Fn(Phase) + Sync,
) -> Result<PathBuf, DownloadError> {
    let mut command = crate::process::native_command(&request.program);
    command
        .args(request.args)
        .current_dir(&request.directory)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command
        .spawn()
        .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))?;
    let tree = match ProcessTree::attach(&child) {
        Ok(tree) => tree,
        Err(error) => {
            let _ = child.kill().await;
            return Err(error);
        }
    };
    let stdout = child.stdout.take().expect("configured stdout pipe");
    let stderr = child.stderr.take().expect("configured stderr pipe");
    let result = tokio::time::timeout(request.deadline, async {
        tokio::try_join!(
            async {
                child
                    .wait()
                    .await
                    .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))
            },
            drain(stdout, true, &phase),
            drain(stderr, false, &phase),
        )
    })
    .await;
    // Kill descendants as well as yt-dlp on timeout, protocol errors, and drop.
    drop(tree);
    match result {
        Ok(Ok((status, Some(path), _))) if status.success() => Ok(path),
        other => {
            let _ = child.kill().await;
            Err(match other {
                Err(_) => DownloadError::new(ErrorCode::Timeout),
                Ok(Err(error)) => error,
                Ok(Ok((status, _, _))) if status.success() => {
                    DownloadError::new(ErrorCode::InvalidOutput)
                }
                _ => DownloadError::new(ErrorCode::ProcessFailed),
            })
        }
    }
}

#[cfg(windows)]
struct ProcessTree(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
// SAFETY: the owned job handle may move between executor threads. It is never
// shared for concurrent mutation and CloseHandle is called exactly once.
unsafe impl Send for ProcessTree {}
#[cfg(windows)]
impl ProcessTree {
    fn attach(child: &tokio::process::Child) -> Result<Self, DownloadError> {
        use windows_sys::Win32::System::{JobObjects::*, Threading::*};
        // The handle belongs to this guard; children inherit job membership.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err(DownloadError::new(ErrorCode::ProcessFailed));
            }
            let guard = Self(job);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const _,
                std::mem::size_of_val(&limits) as u32,
            ) == 0
            {
                return Err(DownloadError::new(ErrorCode::ProcessFailed));
            }
            let process = OpenProcess(
                PROCESS_SET_QUOTA | PROCESS_TERMINATE,
                0,
                child
                    .id()
                    .ok_or_else(|| DownloadError::new(ErrorCode::ProcessFailed))?,
            );
            if process.is_null() {
                return Err(DownloadError::new(ErrorCode::ProcessFailed));
            }
            let assigned = AssignProcessToJobObject(job, process);
            windows_sys::Win32::Foundation::CloseHandle(process);
            if assigned == 0 {
                return Err(DownloadError::new(ErrorCode::ProcessFailed));
            }
            Ok(guard)
        }
    }
}
#[cfg(windows)]
impl Drop for ProcessTree {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(unix)]
struct ProcessTree(i32);
#[cfg(unix)]
impl ProcessTree {
    fn attach(child: &tokio::process::Child) -> Result<Self, DownloadError> {
        child
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .map(Self)
            .ok_or_else(|| DownloadError::new(ErrorCode::ProcessFailed))
    }
}
#[cfg(unix)]
impl Drop for ProcessTree {
    fn drop(&mut self) {
        unsafe {
            libc::kill(-self.0, libc::SIGKILL);
        }
    }
}

pub(super) fn output_path(directory: &Path, reported: &Path) -> Result<PathBuf, DownloadError> {
    let path = if reported.is_absolute() {
        reported.to_owned()
    } else {
        directory.join(reported)
    };
    let metadata = path
        .symlink_metadata()
        .map_err(|_| DownloadError::new(ErrorCode::InvalidOutput))?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(DownloadError::new(ErrorCode::InvalidOutput));
    }
    let canonical = path
        .canonicalize()
        .map_err(|_| DownloadError::new(ErrorCode::InvalidOutput))?;
    if canonical.parent() != Some(directory) {
        return Err(DownloadError::new(ErrorCode::InvalidOutput));
    }
    Ok(canonical)
}
