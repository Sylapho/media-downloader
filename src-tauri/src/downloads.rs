//! One managed download, no queue/history. UI sends a URL and a profile only.
use crate::{
    dependencies::{ExecutableResolver, LocalExecutables, Tool},
    destinations::{self, DestinationManager, ValidatedDestination},
    download_profiles::{
        self, DownloadIntent, DownloadProfile, DownloadRequest, ProcessingSupport,
    },
    extractor::{MediaInfo, YtDlpExtractor},
    process::TokioProcessRunner,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;

mod stream;
#[cfg(test)]
mod tests;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CreateRequest {
    pub url: String,
    pub profile: DownloadProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    Preparing,
    Downloading,
    PostProcessing,
    Completed,
    Failed,
    Cancelled,
}
impl Phase {
    fn terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

/// Latest transfer snapshot. Values come from yt-dlp and are never invented:
/// an unknown total stays `None`, so no percentage can be derived from it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Progress {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub total_is_estimate: bool,
    pub speed_bytes_per_second: Option<u64>,
    pub eta_seconds: Option<u64>,
    /// 1-based index of the source stream being transferred, when known.
    pub stream: Option<u32>,
    pub streams: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Event {
    Phase(Phase),
    Progress(Progress),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ErrorCode {
    Busy,
    NotFound,
    InvalidUrl,
    AnalysisFailed,
    InvalidSelection,
    UnavailableTools,
    DestinationUnavailable,
    ProcessFailed,
    Timeout,
    OutputLimit,
    InvalidOutput,
    WriteFailed,
    Cancelled,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct DownloadError {
    pub code: ErrorCode,
    pub message: &'static str,
}
impl DownloadError {
    fn new(code: ErrorCode) -> Self {
        let message = match code {
            ErrorCode::Busy => "A download is already running. Wait for it to finish.",
            ErrorCode::NotFound => "This download is no longer available in this app session.",
            ErrorCode::InvalidUrl => "Enter a public HTTP or HTTPS media URL without credentials or private addresses.",
            ErrorCode::AnalysisFailed => "Could not revalidate the media. Check your tools in Settings and analyze the public URL again.",
            ErrorCode::InvalidSelection => "This output is no longer available. Analyze the media again and choose a supported output.",
            ErrorCode::UnavailableTools => "Check yt-dlp, FFmpeg, ffprobe and runtime setup in Settings. FFmpeg and ffprobe must be companion executables in the same folder for processing.",
            ErrorCode::DestinationUnavailable => "The saved destination cannot be used. Check the folder and available space in Settings, then try again.",
            ErrorCode::ProcessFailed => "yt-dlp or FFmpeg failed. Check your network and tools, then try again. No completed file was published.",
            ErrorCode::Timeout => "The download exceeded the two-hour limit. Try a shorter media file or a faster connection.",
            ErrorCode::OutputLimit => "The tool produced excessive output. Update yt-dlp and try a single media URL.",
            ErrorCode::InvalidOutput => "The tool did not produce one valid completed output matching the selected container.",
            ErrorCode::WriteFailed => "Could not publish the completed file. Check destination permissions and disk space, then retry.",
            ErrorCode::Cancelled => "The download was cancelled. No file was published.",
        };
        Self { code, message }
    }
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DownloadStatus {
    pub id: String,
    pub phase: Phase,
    pub profile: DownloadProfile,
    pub output_path: Option<String>,
    pub error: Option<DownloadError>,
    pub progress: Option<Progress>,
    /// Set once publication starts: from then on the task can only complete
    /// or fail, so cancellation can never race a file being published.
    #[serde(skip)]
    publishing: bool,
}

type CancelSignal = (String, watch::Sender<bool>);

#[derive(Default)]
pub(crate) struct DownloadManager {
    status: Arc<Mutex<Option<DownloadStatus>>>,
    worker: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    cancel: Mutex<Option<CancelSignal>>,
}
impl Drop for DownloadManager {
    fn drop(&mut self) {
        if let Ok(worker) = self.worker.get_mut() {
            if let Some(worker) = worker.take() {
                worker.abort();
            }
        }
    }
}
fn identifier() -> Result<String, DownloadError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
impl DownloadManager {
    fn begin(&self, profile: DownloadProfile) -> Result<DownloadStatus, DownloadError> {
        let mut current = self
            .status
            .lock()
            .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))?;
        if current
            .as_ref()
            .is_some_and(|status| !status.phase.terminal())
        {
            return Err(DownloadError::new(ErrorCode::Busy));
        }
        let status = DownloadStatus {
            id: identifier()?,
            phase: Phase::Preparing,
            profile,
            output_path: None,
            error: None,
            progress: None,
            publishing: false,
        };
        *current = Some(status.clone());
        Ok(status)
    }
    fn query(&self, id: &str) -> Result<DownloadStatus, DownloadError> {
        self.status
            .lock()
            .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))?
            .as_ref()
            .filter(|status| status.id == id)
            .cloned()
            .ok_or_else(|| DownloadError::new(ErrorCode::NotFound))
    }
    /// Idempotent: an active task becomes `cancelled` at once and its worker is
    /// signalled; a terminal or publishing task is returned unchanged.
    fn cancel(&self, id: &str) -> Result<DownloadStatus, DownloadError> {
        let status = {
            let mut current = self
                .status
                .lock()
                .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))?;
            let status = current
                .as_mut()
                .filter(|status| status.id == id)
                .ok_or_else(|| DownloadError::new(ErrorCode::NotFound))?;
            if !status.phase.terminal() && !status.publishing {
                status.phase = Phase::Cancelled;
                status.progress = None;
            }
            status.clone()
        };
        if status.phase == Phase::Cancelled {
            if let Ok(signal) = self.cancel.lock() {
                if let Some((owner, sender)) = signal.as_ref() {
                    if owner == id {
                        let _ = sender.send(true);
                    }
                }
            }
        }
        Ok(status)
    }
}
/// Records the latest progress of a running transfer. Snapshots replace each
/// other, so memory stays constant however long the download is.
fn record(state: &Mutex<Option<DownloadStatus>>, id: &str, event: Event) {
    match event {
        Event::Phase(phase) => update(state, id, phase, None),
        Event::Progress(progress) => {
            if let Ok(mut current) = state.lock() {
                if let Some(status) = current
                    .as_mut()
                    .filter(|status| status.id == id && status.phase == Phase::Downloading)
                {
                    status.progress = Some(progress);
                }
            }
        }
    }
}
/// Pushes status snapshots to the window that started the task. Phase changes
/// and the terminal state are always sent; progress is throttled to about four
/// updates per second. Sends never block the download.
struct Notifier<S> {
    state: Arc<Mutex<Option<DownloadStatus>>>,
    id: String,
    send: S,
    last: Mutex<Option<(Phase, std::time::Instant)>>,
}
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
impl<S: Fn(DownloadStatus)> Notifier<S> {
    fn event(&self, event: Event) {
        record(&self.state, &self.id, event);
        self.emit(false);
    }
    fn emit(&self, always: bool) {
        let Some(status) = self.state.lock().ok().and_then(|current| {
            current
                .as_ref()
                .filter(|status| status.id == self.id)
                .cloned()
        }) else {
            return;
        };
        let Ok(mut last) = self.last.lock() else {
            return;
        };
        let now = std::time::Instant::now();
        let due = match *last {
            None => true,
            Some((phase, at)) => {
                phase != status.phase || now.duration_since(at) >= PROGRESS_INTERVAL
            }
        };
        if always || due {
            *last = Some((status.phase, now));
            drop(last);
            (self.send)(status);
        }
    }
}
/// Claims the task for publication unless it was cancelled first.
fn commit(state: &Mutex<Option<DownloadStatus>>, id: &str) -> bool {
    let Ok(mut current) = state.lock() else {
        return false;
    };
    match current
        .as_mut()
        .filter(|status| status.id == id && !status.phase.terminal())
    {
        Some(status) => {
            status.publishing = true;
            true
        }
        None => false,
    }
}
async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    // A dropped sender is not a cancellation request.
    if cancel.wait_for(|flag| *flag).await.is_err() {
        std::future::pending::<()>().await;
    }
}
async fn cancellable<T>(
    cancel: &mut watch::Receiver<bool>,
    work: impl std::future::Future<Output = T>,
) -> Result<T, DownloadError> {
    tokio::select! {
        biased;
        _ = cancelled(cancel) => Err(DownloadError::new(ErrorCode::Cancelled)),
        value = work => Ok(value),
    }
}
fn update(
    state: &Mutex<Option<DownloadStatus>>,
    id: &str,
    phase: Phase,
    outcome: Option<Result<String, DownloadError>>,
) {
    if let Ok(mut current) = state.lock() {
        if let Some(status) = current
            .as_mut()
            .filter(|status| status.id == id && !status.phase.terminal())
        {
            // Separate streams can emit another download event after processing;
            // don't let late progress regress a post-processing status.
            if !(status.phase == Phase::PostProcessing && phase == Phase::Downloading) {
                status.phase = phase;
            }
            if status.phase != Phase::Downloading {
                // FFmpeg processing has no reliable progress: show it as indeterminate.
                status.progress = None;
            }
            if let Some(outcome) = outcome {
                match outcome {
                    Ok(path) => status.output_path = Some(path),
                    Err(error) => status.error = Some(error),
                }
            }
        }
    }
}

#[tauri::command]
pub(crate) async fn create_download<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    mut request: CreateRequest,
    on_event: tauri::ipc::Channel<DownloadStatus>,
    downloads: tauri::State<'_, DownloadManager>,
    destination: tauri::State<'_, Arc<DestinationManager>>,
) -> Result<DownloadStatus, DownloadError> {
    // Cheap syntax policy before reserving a task. Full DNS/metadata/format and
    // destination validation happen inside the Rust-owned preparation task.
    crate::url_policy::media_url(&request.url)
        .ok_or_else(|| DownloadError::new(ErrorCode::InvalidUrl))?;
    request.url = request.url.trim().to_owned();
    let mut worker_slot = downloads
        .worker
        .lock()
        .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))?;
    let status = downloads.begin(request.profile)?;
    let state = downloads.status.clone();
    let id = status.id.clone();
    let destination = destination.inner().clone();
    let (sender, mut cancel) = watch::channel(false);
    *downloads
        .cancel
        .lock()
        .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))? = Some((id.clone(), sender));
    let notifier = Notifier {
        state,
        id,
        send: move |status| {
            // The window may be gone or reloaded; the task must go on regardless.
            let _ = on_event.send(status);
        },
        last: Mutex::new(None),
    };
    let worker = tauri::async_runtime::spawn(async move {
        let (state, id) = (&notifier.state, &notifier.id);
        let outcome = async {
            // Preparation only runs bounded child processes with kill_on_drop:
            // abandoning them on cancellation leaves nothing behind.
            let root = cancellable(&mut cancel, destination.for_download(&app))
                .await?
                .map_err(|_| DownloadError::new(ErrorCode::DestinationUnavailable))?;
            drop(app);
            let resolver = LocalExecutables::from_environment();
            let runner = TokioProcessRunner;
            let media = cancellable(
                &mut cancel,
                YtDlpExtractor::new(&runner, &resolver).extract(&request.url),
            )
            .await?
            .map_err(|_| DownloadError::new(ErrorCode::AnalysisFailed))?;
            let support =
                cancellable(&mut cancel, ProcessingSupport::detect(&runner, &resolver)).await?;
            let intent = execution_intent(&media, request.profile, &support)?;
            let runtime = cancellable(
                &mut cancel,
                crate::js_runtime::select_runtime(&runner, &resolver),
            )
            .await?
            .map_err(|_| DownloadError::new(ErrorCode::UnavailableTools))?;
            let program = resolver
                .resolve(Tool::YtDlp)
                .map_err(|_| DownloadError::new(ErrorCode::UnavailableTools))?;
            let ffmpeg = processing_path(&intent, &resolver)?;
            execute(
                root,
                media,
                intent,
                request.url,
                program,
                runtime.argument,
                ffmpeg,
                cancel,
                |event| notifier.event(event),
                || commit(state, id),
            )
            .await
        }
        .await;
        let phase = if outcome.is_ok() {
            Phase::Completed
        } else {
            Phase::Failed
        };
        // A cancelled task is already terminal, so this cannot overwrite it.
        update(state, id, phase, Some(outcome));
        notifier.emit(true);
    });
    *worker_slot = Some(worker);
    Ok(status)
}

#[tauri::command]
pub(crate) fn cancel_download(
    download_id: String,
    downloads: tauri::State<'_, DownloadManager>,
) -> Result<DownloadStatus, DownloadError> {
    downloads.cancel(&download_id)
}

#[tauri::command]
pub(crate) fn get_download_status(
    download_id: String,
    downloads: tauri::State<'_, DownloadManager>,
) -> Result<DownloadStatus, DownloadError> {
    downloads.query(&download_id)
}

fn processing_path(
    intent: &DownloadIntent,
    resolver: &impl ExecutableResolver,
) -> Result<Option<PathBuf>, DownloadError> {
    if !intent.requires_ffmpeg {
        return Ok(None);
    }
    let fail = || DownloadError::new(ErrorCode::UnavailableTools);
    let ffmpeg = resolver
        .resolve(Tool::Ffmpeg)
        .map_err(|_| fail())?
        .canonicalize()
        .map_err(|_| fail())?;
    let ffprobe = resolver
        .resolve(Tool::Ffprobe)
        .map_err(|_| fail())?
        .canonicalize()
        .map_err(|_| fail())?;
    // yt-dlp derives ffprobe's path from ffmpeg-location. Verify exactly that
    // companion, rather than probing one tool and silently executing another.
    let companion = ffmpeg
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.replace("ffmpeg", "ffprobe"))
        .ok_or_else(fail)?;
    if ffmpeg.parent() != ffprobe.parent()
        || ffmpeg
            .with_file_name(companion)
            .canonicalize()
            .ok()
            .as_ref()
            != Some(&ffprobe)
    {
        return Err(fail());
    }
    Ok(Some(ffmpeg))
}

fn execution_intent(
    media: &MediaInfo,
    profile: DownloadProfile,
    support: &ProcessingSupport,
) -> Result<DownloadIntent, DownloadError> {
    let mut intent = download_profiles::prepare(media, &DownloadRequest { profile }, support)
        .map_err(|_| DownloadError::new(ErrorCode::InvalidSelection))?;
    // Pin the highest-ranked validated selection. If it disappears during the
    // download, fail rather than silently change format/container/stream kinds.
    intent.format_selector = intent
        .format_selector
        .split('/')
        .next()
        .expect("nonempty prepared selector")
        .to_owned();
    intent.alternatives.truncate(1);
    let selection = &intent.alternatives[0];
    let mut selectors = Vec::new();
    for (selector, id) in intent.format_selector.split('+').zip(&selection.format_ids) {
        let extension = media
            .formats
            .iter()
            .find(|format| format.format_id == *id)
            .and_then(|format| format.extension.as_deref())
            .ok_or_else(|| DownloadError::new(ErrorCode::InvalidSelection))?;
        destinations::output_name("media", "media", extension, 0)
            .map_err(|_| DownloadError::new(ErrorCode::InvalidSelection))?;
        selectors.push(format!("{selector}[ext='{extension}']"));
    }
    intent.format_selector = selectors.join("+");
    if intent.alternatives[0].container.is_none() {
        return Err(DownloadError::new(ErrorCode::InvalidSelection));
    }
    intent.requires_ffmpeg =
        intent.alternatives[0].processing != download_profiles::Processing::Direct;
    intent.requires_ffprobe = intent.requires_ffmpeg;
    Ok(intent)
}

struct Staging(PathBuf);
impl Staging {
    fn new(root: &ValidatedDestination) -> Result<Self, DownloadError> {
        destinations::validate_destination(root.root())
            .map_err(|_| DownloadError::new(ErrorCode::DestinationUnavailable))?;
        let path = root
            .root()
            .join(format!(".media-downloader-{}", identifier()?));
        fs::create_dir(&path).map_err(|_| DownloadError::new(ErrorCode::WriteFailed))?;
        // Exclusively created within the canonical selected root. Only fixed
        // payload files go here; metadata never enters a directory template.
        Ok(Self(path))
    }
}
impl Drop for Staging {
    fn drop(&mut self) {
        // After a cancellation, a terminated FFmpeg may release its file
        // handles slightly later on Windows: retry briefly. Only this
        // exclusively created staging directory is ever removed.
        for _ in 0..20 {
            match fs::remove_dir_all(&self.0) {
                Ok(()) => return,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    }
}

fn arguments(
    intent: &DownloadIntent,
    source_extension: &str,
    url: String,
    runtime: Option<String>,
    ffmpeg: Option<&Path>,
) -> Result<Vec<String>, DownloadError> {
    let mut args = [
        "--ignore-config",
        "--no-plugin-dirs",
        "--no-cache-dir",
        "--no-js-runtimes",
        "--no-remote-components",
        "--no-playlist",
        "--playlist-items",
        "1",
        "--no-simulate",
        "--no-exec",
        "--no-write-info-json",
        "--no-write-thumbnail",
        "--no-write-subs",
        "--no-write-auto-subs",
        "--no-overwrites",
        "--no-continue",
        "--part",
        "--abort-on-unavailable-fragments",
        "--socket-timeout",
        "15",
        "--retries",
        "2",
        "--fragment-retries",
        "2",
        "--extractor-retries",
        "0",
        "--fixup",
        "never",
        "--newline",
        "--no-color",
        "--quiet",
        "--progress",
        "--progress-delta",
        "0.25",
        "--progress-template",
        // Machine-readable fields only: never the URL, title or file name.
        // Field order must match `stream::progress`; the free-form format ID is last.
        "download:__MD_DOWNLOAD__%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(info.format_id)s",
        "--progress-template",
        "postprocess:__MD_PROCESS__",
        "--print",
        "after_move:__MD_FILE__%(filepath)j",
        "--output",
        "payload.%(ext)s",
    ]
    .map(str::to_owned)
    .to_vec();
    // Only the container is interpolated. The pinned selector constrains every
    // source extension to a backend-validated ASCII value; post-processing
    // extensions come from fixed profile options. Titles/IDs never enter it.
    destinations::output_name("media", "media", source_extension, 0)
        .map_err(|_| DownloadError::new(ErrorCode::InvalidSelection))?;
    args.extend(intent.format_arguments());
    if let Some(runtime) = runtime {
        args.extend(["--js-runtimes".into(), runtime]);
    }
    // Disallow yt-dlp's automatic FFmpeg/current-directory resolution for direct
    // outputs. A nonexistent explicit location disables it without a shell.
    args.extend([
        "--ffmpeg-location".into(),
        match ffmpeg {
            Some(path) => path
                .to_str()
                .ok_or_else(|| DownloadError::new(ErrorCode::UnavailableTools))?
                .to_owned(),
            None => "disabled-ffmpeg-location".into(),
        },
    ]);
    args.extend(["--".into(), url]);
    Ok(args)
}

#[allow(clippy::too_many_arguments)]
async fn execute(
    root: ValidatedDestination,
    media: MediaInfo,
    intent: DownloadIntent,
    url: String,
    program: PathBuf,
    runtime: Option<String>,
    ffmpeg: Option<PathBuf>,
    mut cancel: watch::Receiver<bool>,
    events: impl Fn(Event) + Sync,
    commit: impl Fn() -> bool,
) -> Result<String, DownloadError> {
    let source_extension = media
        .formats
        .iter()
        .find(|format| format.format_id == intent.alternatives[0].format_ids[0])
        .and_then(|format| format.extension.as_deref())
        .ok_or_else(|| DownloadError::new(ErrorCode::InvalidSelection))?;
    let args = arguments(&intent, source_extension, url, runtime, ffmpeg.as_deref())?;
    if *cancel.borrow_and_update() {
        return Err(DownloadError::new(ErrorCode::Cancelled));
    }
    let (stage, root) = tauri::async_runtime::spawn_blocking(move || {
        Staging::new(&root).map(|stage| (stage, root))
    })
    .await
    .map_err(|_| DownloadError::new(ErrorCode::WriteFailed))??;
    events(Event::Phase(Phase::Downloading));
    let reported = stream::run(
        stream::Request {
            program,
            args,
            directory: stage.0.clone(),
            deadline: Duration::from_secs(2 * 60 * 60),
            format_ids: intent.alternatives[0].format_ids.clone(),
            cancel,
        },
        &events,
    )
    .await?;
    // Past this point the file is published atomically or not at all.
    if !commit() {
        return Err(DownloadError::new(ErrorCode::Cancelled));
    }
    events(Event::Phase(Phase::PostProcessing));
    tauri::async_runtime::spawn_blocking(move || publish(root, media, intent, stage, reported))
        .await
        .map_err(|_| DownloadError::new(ErrorCode::WriteFailed))?
}

fn publish(
    root: ValidatedDestination,
    media: MediaInfo,
    intent: DownloadIntent,
    stage: Staging,
    reported: PathBuf,
) -> Result<String, DownloadError> {
    let completed = stream::output_path(&stage.0, &reported)?;
    let extension = completed
        .extension()
        .and_then(|ext| ext.to_str())
        .ok_or_else(|| DownloadError::new(ErrorCode::InvalidOutput))?;
    if completed.file_name().and_then(|name| name.to_str())
        != Some(format!("payload.{extension}").as_str())
        || !intent
            .alternatives
            .iter()
            .any(|alternative| alternative.container.as_deref() == Some(extension))
    {
        return Err(DownloadError::new(ErrorCode::InvalidOutput));
    }
    let title = media.title.as_deref().unwrap_or("media");
    // Same-volume hard links publish atomically without copying a large media
    // file or requiring twice its space. Existing entries are never replaced.
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&completed)
        .and_then(|file| file.sync_all())
        .map_err(|_| DownloadError::new(ErrorCode::WriteFailed))?;
    destinations::validate_destination(root.root())
        .map_err(|_| DownloadError::new(ErrorCode::DestinationUnavailable))?;
    for collision in 0..10000 {
        let name = destinations::output_name(title, &media.id, extension, collision)
            .map_err(|_| DownloadError::new(ErrorCode::InvalidOutput))?;
        let path = root.root().join(name);
        match fs::hard_link(&completed, &path) {
            Ok(()) => {
                return destinations::display_path(&path)
                    .ok_or_else(|| DownloadError::new(ErrorCode::InvalidOutput))
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::AlreadyExists
                    || path.symlink_metadata().is_ok() =>
            {
                continue
            }
            Err(error) if error.kind() == std::io::ErrorKind::Unsupported => break,
            Err(_) => return Err(DownloadError::new(ErrorCode::WriteFailed)),
        }
    }
    // Filesystems without hard-link support use exclusive handle-based copying.
    // No overwrite/rename-to-existing race: exclusively reserve and write through
    // that handle. Failed publication removes only the file we created.
    let mut output = root
        .reserve_output(title, &media.id, extension)
        .map_err(|_| DownloadError::new(ErrorCode::WriteFailed))?;
    let published = (|| -> std::io::Result<()> {
        let mut source = fs::File::open(&completed)?;
        std::io::copy(&mut source, &mut output.file)?;
        output.file.sync_all()?;
        if output.file.metadata()?.len() == 0 {
            return Err(std::io::Error::other("Empty output"));
        }
        Ok(())
    })();
    drop(output.file);
    if published.is_err() {
        let _ = fs::remove_file(&output.path);
        return Err(DownloadError::new(ErrorCode::WriteFailed));
    }
    destinations::display_path(&output.path)
        .ok_or_else(|| DownloadError::new(ErrorCode::InvalidOutput))
}
