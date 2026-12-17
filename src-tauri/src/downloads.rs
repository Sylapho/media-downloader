//! Rust-owned download queue: FIFO, bounded concurrency, kept in memory for
//! this app session only. The UI sends a URL and a profile, nothing else.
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
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::watch;

mod stream;
#[cfg(test)]
mod tests;

/// Downloads that may run at once. Each one runs yt-dlp and possibly FFmpeg.
pub(crate) const DEFAULT_CONCURRENCY: usize = 2;
/// Queued and running tasks accepted at once; further requests are refused.
const MAX_UNFINISHED: usize = 20;
/// Finished tasks kept for display; the oldest are forgotten first.
const MAX_FINISHED: usize = 50;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CreateRequest {
    pub url: String,
    pub profile: DownloadProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    Queued,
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
    NotRetryable,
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
            ErrorCode::Busy => "The download queue is full. Wait for a download to finish or cancel one, then try again.",
            ErrorCode::NotFound => "This download is no longer available in this app session.",
            ErrorCode::NotRetryable => "Only a failed or cancelled download can be retried.",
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
    /// The public URL the user submitted, so a card can be identified before
    /// its metadata is known.
    pub url: String,
    /// Media title, once preparation has revalidated the metadata.
    pub title: Option<String>,
    pub output_path: Option<String>,
    pub error: Option<DownloadError>,
    pub progress: Option<Progress>,
    /// Set once publication starts: from then on the task can only complete
    /// or fail, so cancellation can never race a file being published.
    #[serde(skip)]
    publishing: bool,
}

/// Everything the UI needs to rebuild the Downloads view, oldest task first.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DownloadList {
    pub limit: usize,
    pub tasks: Vec<DownloadStatus>,
}

type Outcome = Result<String, DownloadError>;
type Run = Pin<Box<dyn Future<Output = Outcome> + Send>>;
/// Turns a request into the work of one task. Production prepares and runs
/// yt-dlp; tests substitute controlled fake work.
type Launcher = Arc<dyn Fn(CreateRequest, Task) -> Run + Send + Sync>;
type Subscriber = Box<dyn Fn(DownloadStatus) + Send + Sync>;

struct Entry {
    status: DownloadStatus,
    request: CreateRequest,
    /// Present while a worker owns this task.
    cancel: Option<watch::Sender<bool>>,
    worker: Option<tauri::async_runtime::JoinHandle<()>>,
    /// Holds a slot until the worker has really exited, even when the task
    /// already shows as cancelled: no more than `limit` process trees exist.
    running: bool,
    sent: Option<(Phase, Instant)>,
}

#[derive(Default)]
struct Queue {
    entries: Vec<Entry>,
    subscriber: Option<Subscriber>,
}
impl Queue {
    fn entry(&mut self, id: &str) -> Result<&mut Entry, DownloadError> {
        self.entries
            .iter_mut()
            .find(|entry| entry.status.id == id)
            .ok_or_else(|| DownloadError::new(ErrorCode::NotFound))
    }
    /// Pushes a snapshot to the window that watches the queue. Phase changes
    /// and terminal states are always sent; progress is throttled to about
    /// four updates per second. Sends never block a download.
    fn notify(&mut self, id: &str, always: bool) {
        let Queue {
            entries,
            subscriber,
        } = self;
        let Some(entry) = entries.iter_mut().find(|entry| entry.status.id == id) else {
            return;
        };
        let now = Instant::now();
        let due = match entry.sent {
            None => true,
            Some((phase, at)) => {
                phase != entry.status.phase || now.duration_since(at) >= PROGRESS_INTERVAL
            }
        };
        if always || due {
            entry.sent = Some((entry.status.phase, now));
            if let Some(send) = subscriber {
                send(entry.status.clone());
            }
        }
    }
    fn prune(&mut self) {
        let finished = |entry: &Entry| entry.status.phase.terminal() && !entry.running;
        let mut excess = self
            .entries
            .iter()
            .filter(|entry| finished(entry))
            .count()
            .saturating_sub(MAX_FINISHED);
        self.entries.retain(|entry| {
            if excess > 0 && finished(entry) {
                excess -= 1;
                false
            } else {
                true
            }
        });
    }
}

pub(crate) struct Registry {
    queue: Mutex<Queue>,
    limit: usize,
    launcher: OnceLock<Launcher>,
}
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

fn identifier() -> Result<String, DownloadError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl Registry {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Queue>, DownloadError> {
        self.queue
            .lock()
            .map_err(|_| DownloadError::new(ErrorCode::ProcessFailed))
    }
    fn snapshot(&self, queue: &Queue) -> DownloadList {
        DownloadList {
            limit: self.limit,
            tasks: queue
                .entries
                .iter()
                .map(|entry| entry.status.clone())
                .collect(),
        }
    }
    /// Adds a task at the back of the queue. Reservation, ordering and slot
    /// assignment all happen under one lock, so concurrent requests can
    /// neither start a task twice nor exceed the limit.
    fn enqueue(self: &Arc<Self>, request: CreateRequest) -> Result<DownloadStatus, DownloadError> {
        let mut queue = self.lock()?;
        let unfinished = queue
            .entries
            .iter()
            .filter(|entry| !entry.status.phase.terminal())
            .count();
        if unfinished >= MAX_UNFINISHED {
            return Err(DownloadError::new(ErrorCode::Busy));
        }
        let id = identifier()?;
        queue.entries.push(Entry {
            status: DownloadStatus {
                id: id.clone(),
                phase: Phase::Queued,
                profile: request.profile,
                url: request.url.clone(),
                title: None,
                output_path: None,
                error: None,
                progress: None,
                publishing: false,
            },
            request,
            cancel: None,
            worker: None,
            running: false,
            sent: None,
        });
        queue.notify(&id, true);
        self.pump(&mut queue);
        queue.prune();
        Ok(queue.entry(&id)?.status.clone())
    }
    /// Starts queued tasks, oldest first, while slots are free.
    fn pump(self: &Arc<Self>, queue: &mut Queue) {
        let Some(launcher) = self.launcher.get().cloned() else {
            return;
        };
        while queue.entries.iter().filter(|entry| entry.running).count() < self.limit {
            let Some(entry) = queue
                .entries
                .iter_mut()
                .find(|entry| entry.status.phase == Phase::Queued)
            else {
                return;
            };
            let id = entry.status.id.clone();
            let (sender, cancel) = watch::channel(false);
            entry.status.phase = Phase::Preparing;
            entry.running = true;
            entry.cancel = Some(sender);
            let run = launcher(
                entry.request.clone(),
                Task {
                    registry: self.clone(),
                    id: id.clone(),
                    cancel,
                },
            );
            let registry = self.clone();
            let task = id.clone();
            // The spawned worker reports back through `finish`, which waits
            // for this lock: the handle is always stored before it is cleared.
            entry.worker = Some(tauri::async_runtime::spawn(async move {
                let outcome = run.await;
                registry.finish(&task, outcome);
            }));
            queue.notify(&id, true);
        }
    }
    fn finish(self: &Arc<Self>, id: &str, outcome: Outcome) {
        let Ok(mut queue) = self.lock() else {
            return;
        };
        if let Ok(entry) = queue.entry(id) {
            entry.running = false;
            entry.cancel = None;
            entry.worker = None;
            let status = &mut entry.status;
            // A cancelled task is already terminal: its late outcome is ignored.
            if !status.phase.terminal() {
                status.progress = None;
                match outcome {
                    Ok(path) => {
                        status.phase = Phase::Completed;
                        status.output_path = Some(path);
                    }
                    Err(error) => {
                        status.phase = Phase::Failed;
                        status.error = Some(error);
                    }
                }
                queue.notify(id, true);
            }
        }
        self.pump(&mut queue);
        queue.prune();
    }
    fn query(&self, id: &str) -> Result<DownloadStatus, DownloadError> {
        Ok(self.lock()?.entry(id)?.status.clone())
    }
    /// Idempotent: an unfinished task becomes `cancelled` at once. A queued
    /// task never starts; a running worker is signalled and frees its slot
    /// when its process tree has exited. Terminal or publishing tasks are
    /// returned unchanged.
    fn cancel(self: &Arc<Self>, id: &str) -> Result<DownloadStatus, DownloadError> {
        let mut queue = self.lock()?;
        let entry = queue.entry(id)?;
        if entry.status.phase.terminal() || entry.status.publishing {
            return Ok(entry.status.clone());
        }
        entry.status.phase = Phase::Cancelled;
        entry.status.progress = None;
        if let Some(sender) = &entry.cancel {
            let _ = sender.send(true);
        }
        let status = entry.status.clone();
        queue.notify(id, true);
        queue.prune();
        Ok(status)
    }
    /// Queues a new task with the same request as a failed or cancelled one.
    fn retry(self: &Arc<Self>, id: &str) -> Result<DownloadStatus, DownloadError> {
        let request = {
            let mut queue = self.lock()?;
            let entry = queue.entry(id)?;
            if !matches!(entry.status.phase, Phase::Failed | Phase::Cancelled) {
                return Err(DownloadError::new(ErrorCode::NotRetryable));
            }
            entry.request.clone()
        };
        self.enqueue(request)
    }
    /// Sends every later change to `subscriber`, replacing any previous one,
    /// and returns the state it starts from. Both happen under the queue lock,
    /// so no change can fall between the snapshot and the subscription.
    fn watch(&self, subscriber: Subscriber) -> Result<DownloadList, DownloadError> {
        let mut queue = self.lock()?;
        queue.subscriber = Some(subscriber);
        Ok(self.snapshot(&queue))
    }
    fn list(&self) -> Result<DownloadList, DownloadError> {
        Ok(self.snapshot(&*self.lock()?))
    }
}

/// The view a worker has of its own task.
#[derive(Clone)]
pub(crate) struct Task {
    registry: Arc<Registry>,
    id: String,
    cancel: watch::Receiver<bool>,
}
impl Task {
    fn change(&self, always: bool, apply: impl FnOnce(&mut DownloadStatus)) {
        let Ok(mut queue) = self.registry.lock() else {
            return;
        };
        let Ok(entry) = queue.entry(&self.id) else {
            return;
        };
        if entry.status.phase.terminal() {
            return;
        }
        apply(&mut entry.status);
        queue.notify(&self.id, always);
    }
    /// Records the latest phase or progress. Progress snapshots replace each
    /// other, so memory stays constant however long the download is.
    fn event(&self, event: Event) {
        self.change(false, |status| match event {
            Event::Phase(phase) => {
                // Separate streams can emit another download event after
                // processing; don't let it regress a post-processing status.
                if !(status.phase == Phase::PostProcessing && phase == Phase::Downloading) {
                    status.phase = phase;
                }
                if status.phase != Phase::Downloading {
                    // FFmpeg processing has no reliable progress: indeterminate.
                    status.progress = None;
                }
            }
            Event::Progress(progress) => {
                if status.phase == Phase::Downloading {
                    status.progress = Some(progress);
                }
            }
        });
    }
    fn describe(&self, title: Option<String>) {
        self.change(true, |status| status.title = title);
    }
    /// Claims the task for publication unless it was cancelled first.
    fn commit(&self) -> bool {
        let Ok(mut queue) = self.registry.lock() else {
            return false;
        };
        match queue.entry(&self.id) {
            Ok(entry) if !entry.status.phase.terminal() => {
                entry.status.publishing = true;
                true
            }
            _ => false,
        }
    }
}

pub(crate) struct DownloadManager {
    registry: Arc<Registry>,
}
impl Default for DownloadManager {
    fn default() -> Self {
        Self::new(DEFAULT_CONCURRENCY)
    }
}
impl DownloadManager {
    fn new(limit: usize) -> Self {
        Self {
            registry: Arc::new(Registry {
                queue: Mutex::default(),
                limit: limit.max(1),
                launcher: OnceLock::new(),
            }),
        }
    }
    fn launch_with(&self, launcher: impl FnOnce() -> Launcher) {
        self.registry.launcher.get_or_init(launcher);
    }
}
impl Drop for DownloadManager {
    fn drop(&mut self) {
        // Workers keep the registry alive; stop them with the app.
        if let Ok(mut queue) = self.registry.queue.lock() {
            for entry in &mut queue.entries {
                if let Some(worker) = entry.worker.take() {
                    worker.abort();
                }
            }
        }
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

fn launcher<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    destination: Arc<DestinationManager>,
) -> Launcher {
    Arc::new(move |request, task| {
        Box::pin(prepare_and_run(
            app.clone(),
            destination.clone(),
            request,
            task,
        ))
    })
}
async fn prepare_and_run<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    destination: Arc<DestinationManager>,
    request: CreateRequest,
    task: Task,
) -> Outcome {
    let mut cancel = task.cancel.clone();
    // Preparation only runs bounded child processes with kill_on_drop:
    // abandoning them on cancellation leaves nothing behind. Destination,
    // metadata, formats and tools are revalidated when the task starts, not
    // when it was queued.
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
    task.describe(media.title.clone());
    let support = cancellable(&mut cancel, ProcessingSupport::detect(&runner, &resolver)).await?;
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
        |event| task.event(event),
        || task.commit(),
    )
    .await
}

#[tauri::command]
pub(crate) async fn create_download<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    mut request: CreateRequest,
    downloads: tauri::State<'_, DownloadManager>,
    destination: tauri::State<'_, Arc<DestinationManager>>,
) -> Result<DownloadStatus, DownloadError> {
    // Cheap syntax policy before queueing. Full DNS/metadata/format and
    // destination validation happen when the task starts.
    crate::url_policy::media_url(&request.url)
        .ok_or_else(|| DownloadError::new(ErrorCode::InvalidUrl))?;
    request.url = request.url.trim().to_owned();
    downloads.launch_with(|| launcher(app, destination.inner().clone()));
    downloads.registry.enqueue(request)
}

#[tauri::command]
pub(crate) async fn retry_download<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    download_id: String,
    downloads: tauri::State<'_, DownloadManager>,
    destination: tauri::State<'_, Arc<DestinationManager>>,
) -> Result<DownloadStatus, DownloadError> {
    downloads.launch_with(|| launcher(app, destination.inner().clone()));
    downloads.registry.retry(&download_id)
}

#[tauri::command]
pub(crate) fn cancel_download(
    download_id: String,
    downloads: tauri::State<'_, DownloadManager>,
) -> Result<DownloadStatus, DownloadError> {
    downloads.registry.cancel(&download_id)
}

#[tauri::command]
pub(crate) fn get_download_status(
    download_id: String,
    downloads: tauri::State<'_, DownloadManager>,
) -> Result<DownloadStatus, DownloadError> {
    downloads.registry.query(&download_id)
}

/// Subscribes the calling window to every task change. The channel is bound
/// to that webview; a reloaded window subscribes again and replaces it.
#[tauri::command]
pub(crate) fn watch_downloads(
    on_event: tauri::ipc::Channel<DownloadStatus>,
    downloads: tauri::State<'_, DownloadManager>,
) -> Result<DownloadList, DownloadError> {
    downloads.registry.watch(Box::new(move |status| {
        // The window may be gone or reloaded; tasks go on regardless.
        let _ = on_event.send(status);
    }))
}

#[tauri::command]
pub(crate) fn list_downloads(
    downloads: tauri::State<'_, DownloadManager>,
) -> Result<DownloadList, DownloadError> {
    downloads.registry.list()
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
