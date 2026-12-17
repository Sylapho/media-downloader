//! Dedicated streaming adapter. Unlike metadata extraction, no transcript is
//! accumulated or logged. Both pipes are drained with bounded lines and volume.
use super::{DownloadError, ErrorCode, Event, Phase, Progress};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, sync::watch};

pub(super) struct Request {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub directory: PathBuf,
    pub deadline: Duration,
    /// Pinned source format IDs, used only to number the stream in progress.
    pub format_ids: Vec<String>,
    pub cancel: watch::Receiver<bool>,
}

const DOWNLOAD: &[u8] = b"__MD_DOWNLOAD__";

/// Parses `downloaded|total|estimate|speed|eta|format_id`. yt-dlp prints `NA`
/// for missing values. Malformed or inconsistent fields become `None` rather
/// than failing the download or inventing a value.
pub(super) fn progress(fields: &[u8], format_ids: &[String]) -> Option<Progress> {
    let text = std::str::from_utf8(fields).ok()?;
    let mut parts = text.splitn(6, '|');
    let mut number = || -> Option<u64> {
        let value: f64 = parts.next()?.trim().parse().ok()?;
        // Reject NaN, infinities, negatives and absurd values (> 1 PiB).
        (value.is_finite() && (0.0..=1_125_899_906_842_624.0).contains(&value))
            .then(|| value.round() as u64)
    };
    let downloaded_bytes = number()?;
    let exact = number().filter(|total| *total > 0);
    let estimate = number().filter(|total| *total > 0);
    let speed_bytes_per_second = number();
    let eta_seconds = number();
    let stream = parts.next().and_then(|id| {
        format_ids
            .iter()
            .position(|known| known == id)
            .and_then(|index| u32::try_from(index + 1).ok())
    });
    let (total_bytes, total_is_estimate) = match (exact, estimate) {
        (Some(total), _) => (Some(total), false),
        (None, Some(total)) => (Some(total), true),
        _ => (None, false),
    };
    // A total below the bytes already received is not trustworthy.
    let total_bytes = total_bytes.filter(|total| *total >= downloaded_bytes);
    Some(Progress {
        downloaded_bytes,
        total_is_estimate: total_bytes.is_some() && total_is_estimate,
        total_bytes,
        speed_bytes_per_second,
        eta_seconds,
        stream,
        streams: u32::try_from(format_ids.len()).unwrap_or(u32::MAX),
    })
}

async fn drain(
    mut reader: impl tokio::io::AsyncRead + Unpin,
    stdout: bool,
    format_ids: &[String],
    events: &(impl Fn(Event) + Sync),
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
                consume(&line, stdout, format_ids, events, &mut output)?;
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
        consume(&line, stdout, format_ids, events, &mut output)?;
    }
    Ok(output)
}

fn consume(
    line: &[u8],
    stdout: bool,
    format_ids: &[String],
    events: &impl Fn(Event),
    output: &mut Option<PathBuf>,
) -> Result<(), DownloadError> {
    match line {
        _ if line.starts_with(DOWNLOAD) => {
            events(Event::Phase(Phase::Downloading));
            if let Some(progress) = progress(&line[DOWNLOAD.len()..], format_ids) {
                events(Event::Progress(progress));
            }
        }
        b"__MD_PROCESS__" => events(Event::Phase(Phase::PostProcessing)),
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
    mut request: Request,
    events: impl Fn(Event) + Sync,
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
    let format_ids = request.format_ids;
    let work = tokio::time::timeout(request.deadline, async {
        tokio::try_join!(
            async {
                child
                    .wait()
                    .await
                    .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))
            },
            drain(stdout, true, &format_ids, &events),
            drain(stderr, false, &format_ids, &events),
        )
    });
    let result = tokio::select! {
        biased;
        _ = super::cancelled(&mut request.cancel) => Ok(Err(DownloadError::new(ErrorCode::Cancelled))),
        result = work => result,
    };
    // Kill descendants as well as yt-dlp on cancellation, timeout, protocol
    // errors and drop. Windows terminates the whole job object at once.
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
