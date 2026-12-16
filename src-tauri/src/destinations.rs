//! Destination policy shared by IPC and the future download executor.
//! Paths enter through the OS folder picker, never through webview arguments.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
};
use tauri::Manager;

mod naming;
pub use naming::{output_name, validate_destination, ReservedOutput};
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Missing,
    NotDirectory,
    PermissionDenied,
    NoSpace,
    SpaceCheckFailed,
    InvalidPath,
    PreferenceError,
    IoError,
    Busy,
    InvalidExtension,
    CollisionLimit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DestinationError {
    pub code: ErrorCode,
    pub message: &'static str,
}

impl DestinationError {
    fn new(code: ErrorCode) -> Self {
        let message = match code {
            ErrorCode::Missing => "The destination folder no longer exists. Choose another folder or restore it, then check again.",
            ErrorCode::NotDirectory => "The destination is not a folder. Choose another folder.",
            ErrorCode::PermissionDenied => "Cannot write to the destination. Choose a writable folder or fix its permissions, then check again.",
            ErrorCode::NoSpace => "The destination has no available disk space. Free space or choose another folder.",
            ErrorCode::SpaceCheckFailed => "Could not check available disk space. Reconnect the drive or choose another folder.",
            ErrorCode::InvalidPath => "Cannot resolve the destination safely. Choose an existing local folder.",
            ErrorCode::PreferenceError => "Could not read or save the destination preference. Check the app configuration folder permissions, choose again or use Downloads.",
            ErrorCode::Busy => "A folder selection is already in progress. Finish or cancel the native dialog first.",
            ErrorCode::InvalidExtension => "The output extension is invalid.",
            ErrorCode::CollisionLimit => "Too many files have this name. Choose another title or destination.",
            ErrorCode::IoError => "Could not prepare the destination. Reconnect the drive, check its permissions and try again.",
        };
        Self { code, message }
    }
    fn from_io(error: io::Error) -> Self {
        Self::new(match error.kind() {
            io::ErrorKind::NotFound => ErrorCode::Missing,
            io::ErrorKind::PermissionDenied => ErrorCode::PermissionDenied,
            io::ErrorKind::StorageFull => ErrorCode::NoSpace,
            _ => ErrorCode::IoError,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DestinationStatus {
    pub path: Option<String>,
    pub source: DestinationSource,
    pub available: bool,
    pub free_bytes: Option<u64>,
    pub warning: Option<&'static str>,
    pub error: Option<DestinationError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DestinationSource {
    Default,
    Selected,
}

/// Only constructed after canonicalization, a real write probe and a space check.
#[derive(Debug)]
pub struct ValidatedDestination {
    root: PathBuf,
    free_bytes: u64,
}

trait DestinationIo {
    fn probe(&self, root: &Path) -> io::Result<()>;
    fn available_space(&self, root: &Path) -> io::Result<u64>;
}
struct LocalIo;
impl DestinationIo for LocalIo {
    fn probe(&self, root: &Path) -> io::Result<()> {
        let (path, mut file) = temporary_file(root, "probe")?;
        // Always close and remove our own exclusive probe, including on write failure.
        let write = file.write_all(&[0]);
        drop(file);
        let cleanup = fs::remove_file(path);
        write.and(cleanup)
    }
    fn available_space(&self, root: &Path) -> io::Result<u64> {
        fs4::available_space(root)
    }
}

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
fn temporary_file(root: &Path, purpose: &str) -> io::Result<(PathBuf, File)> {
    for _ in 0..100 {
        let counter = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = root.join(format!(
            ".media-downloader-{purpose}-{}-{counter}.tmp",
            std::process::id()
        ));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Temporary file collision limit",
    ))
}

fn validate_with(
    root: &Path,
    io: &impl DestinationIo,
) -> Result<ValidatedDestination, DestinationError> {
    if !root.is_absolute() || root.to_str().is_none() {
        return Err(DestinationError::new(ErrorCode::InvalidPath));
    }
    let metadata = fs::metadata(root).map_err(DestinationError::from_io)?;
    if !metadata.is_dir() {
        return Err(DestinationError::new(ErrorCode::NotDirectory));
    }
    let root = fs::canonicalize(root).map_err(DestinationError::from_io)?;
    if root.to_str().is_none() {
        return Err(DestinationError::new(ErrorCode::InvalidPath));
    }
    io.probe(&root).map_err(DestinationError::from_io)?;
    let free_bytes = io.available_space(&root).map_err(|error| {
        if matches!(
            error.kind(),
            io::ErrorKind::PermissionDenied | io::ErrorKind::StorageFull
        ) {
            DestinationError::from_io(error)
        } else {
            DestinationError::new(ErrorCode::SpaceCheckFailed)
        }
    })?;
    if free_bytes == 0 {
        return Err(DestinationError::new(ErrorCode::NoSpace));
    }
    Ok(ValidatedDestination { root, free_bytes })
}

pub(crate) fn display_path(path: &Path) -> Option<String> {
    let value = path.to_str()?;
    // Retain the extended path for filesystem operations; strip it only for display.
    if cfg!(windows) {
        if let Some(unc) = value.strip_prefix(r"\\?\UNC\") {
            return Some(format!(r"\\{unc}"));
        }
        if let Some(local) = value.strip_prefix(r"\\?\") {
            return Some(local.to_owned());
        }
    }
    Some(value.to_owned())
}

impl DestinationStatus {
    fn inspect(path: Option<&Path>, source: DestinationSource) -> Self {
        let result = path
            .ok_or_else(|| DestinationError::new(ErrorCode::Missing))
            .and_then(|path| validate_with(path, &LocalIo));
        match result {
            Ok(destination) => Self {
                path: display_path(&destination.root), source, available: true,
                free_bytes: Some(destination.free_bytes), error: None,
                warning: (destination.free_bytes < 64 * 1024 * 1024).then_some("Less than 64 MiB is available. Free space before downloading. Media size estimates can be incomplete."),
            },
            Err(error) => Self { path: path.and_then(display_path), source, available: false,
                free_bytes: None, warning: None, error: Some(error) },
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preference {
    version: u8,
    path: Option<PathBuf>,
}

struct DestinationPaths {
    downloads: Option<PathBuf>,
    preference: PathBuf,
}
impl DestinationPaths {
    fn for_app<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<Self, DestinationError> {
        Ok(Self {
            downloads: app.path().download_dir().ok(),
            preference: app
                .path()
                .app_config_dir()
                .map_err(|_| DestinationError::new(ErrorCode::PreferenceError))?
                .join("destination.json"),
        })
    }
    fn load(&self) -> Result<Option<PathBuf>, DestinationError> {
        let file = match File::open(&self.preference) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(DestinationError::new(ErrorCode::PreferenceError)),
        };
        let mut bytes = Vec::new();
        file.take(65537)
            .read_to_end(&mut bytes)
            .map_err(|_| DestinationError::new(ErrorCode::PreferenceError))?;
        if bytes.len() > 65536 {
            return Err(DestinationError::new(ErrorCode::PreferenceError));
        }
        let preference: Preference = serde_json::from_slice(&bytes)
            .map_err(|_| DestinationError::new(ErrorCode::PreferenceError))?;
        if preference.version != 1
            || preference
                .path
                .as_ref()
                .is_some_and(|path| !path.is_absolute())
        {
            return Err(DestinationError::new(ErrorCode::PreferenceError));
        }
        Ok(preference.path)
    }
    fn save(&self, path: Option<PathBuf>) -> Result<(), DestinationError> {
        let save = || -> io::Result<()> {
            let directory = self
                .preference
                .parent()
                .ok_or_else(|| io::Error::other("Missing config directory"))?;
            fs::create_dir_all(directory)?;
            let (temporary, mut file) = temporary_file(directory, "preference")?;
            let result = (|| {
                serde_json::to_writer(&mut file, &Preference { version: 1, path })?;
                file.sync_all()?;
                drop(file);
                fs::rename(&temporary, &self.preference)
            })();
            if result.is_err() {
                let _ = fs::remove_file(temporary);
            }
            result
        };
        save().map_err(|_| DestinationError::new(ErrorCode::PreferenceError))
    }
    fn status(&self) -> Result<DestinationStatus, DestinationError> {
        match self.load()? {
            Some(path) => Ok(DestinationStatus::inspect(
                Some(&path),
                DestinationSource::Selected,
            )),
            None => Ok(DestinationStatus::inspect(
                self.downloads.as_deref(),
                DestinationSource::Default,
            )),
        }
    }
    fn select(&self, path: &Path) -> Result<DestinationStatus, DestinationError> {
        let destination = validate_with(path, &LocalIo)?;
        self.save(Some(destination.root.clone()))?;
        Ok(DestinationStatus::inspect(
            Some(&destination.root),
            DestinationSource::Selected,
        ))
    }
}

#[derive(Default)]
pub(crate) struct DestinationManager {
    operation: Mutex<()>,
    choosing: AtomicBool,
}
impl DestinationManager {
    /// Snapshot the persisted native selection, never a webview path. Missing
    /// selected folders remain errors; they do not fall back to Downloads.
    pub(crate) async fn for_download<R: tauri::Runtime>(
        self: &Arc<Self>,
        app: &tauri::AppHandle<R>,
    ) -> Result<ValidatedDestination, DestinationError> {
        let _guard = SelectionGuard::acquire(self.clone())?;
        let paths = DestinationPaths::for_app(app)?;
        run_blocking(self.clone(), move || {
            let root = paths
                .load()?
                .or(paths.downloads)
                .ok_or_else(|| DestinationError::new(ErrorCode::Missing))?;
            validate_destination(&root)
        })
        .await
    }
}
struct SelectionGuard(Arc<DestinationManager>);
impl SelectionGuard {
    fn acquire(manager: Arc<DestinationManager>) -> Result<Self, DestinationError> {
        manager
            .choosing
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| DestinationError::new(ErrorCode::Busy))?;
        Ok(Self(manager))
    }
}
impl Drop for SelectionGuard {
    fn drop(&mut self) {
        self.0.choosing.store(false, Ordering::Release);
    }
}

async fn run_blocking<T: Send + 'static>(
    manager: Arc<DestinationManager>,
    operation: impl FnOnce() -> Result<T, DestinationError> + Send + 'static,
) -> Result<T, DestinationError> {
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = manager
            .operation
            .lock()
            .map_err(|_| DestinationError::new(ErrorCode::IoError))?;
        operation()
    })
    .await
    .map_err(|_| DestinationError::new(ErrorCode::IoError))?
}

#[tauri::command]
pub(crate) async fn get_destination<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: tauri::State<'_, Arc<DestinationManager>>,
) -> Result<DestinationStatus, DestinationError> {
    let paths = DestinationPaths::for_app(&app)?;
    run_blocking(state.inner().clone(), move || paths.status()).await
}

#[cfg(test)]
pub(crate) fn select_test_destination<R: tauri::Runtime>(app: &tauri::AppHandle<R>, path: &Path) {
    DestinationPaths::for_app(app)
        .unwrap()
        .select(path)
        .unwrap();
}

#[tauri::command]
pub(crate) async fn use_default_destination<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: tauri::State<'_, Arc<DestinationManager>>,
) -> Result<DestinationStatus, DestinationError> {
    let _guard = SelectionGuard::acquire(state.inner().clone())?;
    let paths = DestinationPaths::for_app(&app)?;
    run_blocking(state.inner().clone(), move || {
        paths.save(None)?;
        paths.status()
    })
    .await
}

#[tauri::command]
pub(crate) async fn choose_destination<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    state: tauri::State<'_, Arc<DestinationManager>>,
) -> Result<Option<DestinationStatus>, DestinationError> {
    use tauri_plugin_dialog::DialogExt;
    let _guard = SelectionGuard::acquire(state.inner().clone())?;
    let paths = DestinationPaths::for_app(&app)?;
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_parent(&window)
        .set_title("Choose download destination")
        .pick_folder(move |selection| {
            let _ = sender.send(selection);
        });
    let Some(selection) = receiver
        .await
        .map_err(|_| DestinationError::new(ErrorCode::IoError))?
    else {
        return Ok(None);
    };
    let path = selection
        .into_path()
        .map_err(|_| DestinationError::new(ErrorCode::InvalidPath))?;
    run_blocking(state.inner().clone(), move || paths.select(&path).map(Some)).await
}
