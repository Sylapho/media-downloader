use super::*;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "media-downloader-destination-tests-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        // CI temp dirs can use 8.3 short names (RUNNER~1); the app reports
        // canonical long paths, so tests must start from the same form.
        let path = display_path(&fs::canonicalize(&path).unwrap())
            .map(PathBuf::from)
            .unwrap();
        Self(path)
    }
    fn paths(&self) -> DestinationPaths {
        let downloads = self.0.join("Downloads");
        fs::create_dir_all(&downloads).unwrap();
        DestinationPaths {
            downloads: Some(downloads),
            preference: self.0.join("config/destination.json"),
        }
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

struct FakeIo {
    probe_error: Option<io::ErrorKind>,
    space: io::Result<u64>,
}
impl DestinationIo for FakeIo {
    fn probe(&self, _: &Path) -> io::Result<()> {
        self.probe_error
            .map_or(Ok(()), |kind| Err(io::Error::from(kind)))
    }
    fn available_space(&self, _: &Path) -> io::Result<u64> {
        self.space
            .as_ref()
            .copied()
            .map_err(|error| io::Error::from(error.kind()))
    }
}

#[test]
fn permission_and_space_failures_are_offline_and_actionable() {
    let temp = Temp::new();
    for (probe_error, space, expected) in [
        (
            Some(io::ErrorKind::PermissionDenied),
            Ok(1000),
            ErrorCode::PermissionDenied,
        ),
        (
            Some(io::ErrorKind::StorageFull),
            Ok(1000),
            ErrorCode::NoSpace,
        ),
        (None, Ok(0), ErrorCode::NoSpace),
        (
            None,
            Err(io::Error::other("network drive failed")),
            ErrorCode::SpaceCheckFailed,
        ),
        (
            None,
            Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            ErrorCode::PermissionDenied,
        ),
    ] {
        let error = validate_with(&temp.0, &FakeIo { probe_error, space }).unwrap_err();
        assert_eq!(error.code, expected);
        assert!(!error.message.contains("network drive failed"));
    }
    assert!(
        validate_with(
            &temp.0,
            &FakeIo {
                probe_error: None,
                space: Ok(1)
            }
        )
        .is_ok(),
        "Unknown remote size must not impose an arbitrary minimum"
    );
}

#[test]
fn missing_relative_and_file_destinations_are_rejected_without_creation() {
    let temp = Temp::new();
    let file = temp.0.join("file");
    fs::write(&file, "existing").unwrap();
    for (path, code) in [
        (temp.0.join("missing"), ErrorCode::Missing),
        (PathBuf::from("relative"), ErrorCode::InvalidPath),
        (file, ErrorCode::NotDirectory),
    ] {
        assert_eq!(validate_destination(&path).unwrap_err().code, code);
    }
    assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 1);
}

#[test]
fn defaults_selection_persistence_and_disappearing_folder_never_silently_fallback() {
    let temp = Temp::new();
    let paths = temp.paths();
    let default = paths.status().unwrap();
    assert_eq!(default.source, DestinationSource::Default);
    assert!(default.available);
    assert!(
        !paths.preference.exists(),
        "Reading defaults does not save a preference"
    );
    let chosen = temp.0.join("Vidéos 日本語 avec espaces");
    fs::create_dir(&chosen).unwrap();
    let selected = paths.select(&chosen).unwrap();
    assert!(selected.available);
    assert_eq!(selected.path, display_path(&chosen));
    // A new paths object simulates restart: the selected canonical path is on disk.
    let reopened = temp.paths();
    assert_eq!(
        reopened.status().unwrap().source,
        DestinationSource::Selected
    );
    assert_eq!(
        reopened.load().unwrap(),
        Some(fs::canonicalize(&chosen).unwrap())
    );
    fs::remove_dir(&chosen).unwrap();
    let vanished = reopened.status().unwrap();
    assert!(!vanished.available);
    assert_eq!(vanished.source, DestinationSource::Selected);
    assert_eq!(vanished.path, selected.path);
    assert_eq!(vanished.error.unwrap().code, ErrorCode::Missing);
    reopened.save(None).unwrap();
    assert!(reopened.status().unwrap().available);
    assert_eq!(
        reopened.status().unwrap().source,
        DestinationSource::Default
    );
    assert_eq!(
        fs::read_dir(paths.preference.parent().unwrap())
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn invalid_preferences_fail_closed_and_can_be_reset() {
    let temp = Temp::new();
    let paths = temp.paths();
    paths.save(None).unwrap();
    for content in [
        "{bad".to_owned(),
        "x".repeat(65537),
        r#"{"version":2,"path":null}"#.into(),
        r#"{"version":1,"path":"../escape"}"#.into(),
        r#"{"version":1,"path":null,"unknown":true}"#.into(),
    ] {
        fs::write(&paths.preference, content).unwrap();
        assert_eq!(paths.status().unwrap_err().code, ErrorCode::PreferenceError);
    }
    paths.save(None).unwrap();
    assert!(paths.status().unwrap().available);
}

#[test]
fn invalid_selection_or_save_failure_preserves_previous_preference() {
    let temp = Temp::new();
    let paths = temp.paths();
    paths.select(paths.downloads.as_deref().unwrap()).unwrap();
    let before = fs::read(&paths.preference).unwrap();
    assert!(paths.select(&temp.0.join("missing")).is_err());
    assert_eq!(fs::read(&paths.preference).unwrap(), before);
    let blocker = temp.0.join("not-a-config-directory");
    fs::write(&blocker, "existing").unwrap();
    let blocked = DestinationPaths {
        preference: blocker.join("destination.json"),
        downloads: None,
    };
    assert_eq!(
        blocked.select(&temp.0).unwrap_err().code,
        ErrorCode::PreferenceError
    );
    assert_eq!(fs::read_to_string(blocker).unwrap(), "existing");
}

#[test]
fn probes_leave_no_files_and_output_reservation_revalidates_after_folder_loss() {
    let temp = Temp::new();
    let folder = temp.0.join("chosen");
    fs::create_dir(&folder).unwrap();
    let validated = validate_destination(&folder).unwrap();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    fs::remove_dir(&folder).unwrap();
    assert_eq!(
        validated
            .reserve_output("title", "id", "mp4")
            .err()
            .unwrap()
            .code,
        ErrorCode::Missing
    );
    assert!(!folder.exists());
}

#[test]
fn malicious_metadata_stays_one_component_and_extensions_cannot_traverse() {
    let temp = Temp::new();
    let destination = validate_destination(&temp.0).unwrap();
    for title in [
        "../../escape",
        r"..\..\escape",
        "/absolute",
        r"C:\Windows\file",
        r"\\server\share",
        "a:stream",
        "<>\"|?*\0\n",
        ".",
        "..",
        "   ",
        "%2e%2e%2foutside",
        "🧑‍💻 日本語",
    ] {
        let reserved = destination
            .reserve_output(title, "../../id", "mp4")
            .unwrap();
        assert_eq!(reserved.path.parent(), Some(destination.root()));
        assert_eq!(
            reserved
                .path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .matches(['/', '\\', ':'])
                .count(),
            0
        );
        assert!(reserved.path.is_file());
    }
    for extension in [
        "",
        "../mp4",
        "mp4/escape",
        "mp4:stream",
        ".mp4",
        "мp4",
        "longlonglonglong",
    ] {
        assert_eq!(
            output_name("title", "id", extension, 0).unwrap_err().code,
            ErrorCode::InvalidExtension
        );
    }
}

#[test]
fn windows_reserved_names_trailing_dots_spaces_and_unicode_are_safe() {
    for title in [
        "CON",
        "prn",
        "Aux",
        "NUL.tar.gz",
        "COM1",
        "COM9",
        "LPT1",
        "LPT9",
        "COM¹",
        "COM²",
        "LPT³",
        "NUL .txt",
        "CONIN$",
        "CONOUT$",
    ] {
        assert!(
            output_name(title, "id", "mp4", 0).unwrap().starts_with('_'),
            "{title}"
        );
    }
    assert_eq!(
        output_name("  Vidéo 日本語 . ", " id .", "MP4", 0).unwrap(),
        "Vidéo 日本語 [id].mp4"
    );
    assert_eq!(
        output_name("...", "..", "mp4", 0).unwrap(),
        "media [media].mp4"
    );
    for title in [
        "a".repeat(10000),
        "🦀".repeat(10000),
        "日本語".repeat(10000),
    ] {
        let name = output_name(&title, &title, "webm", 9999).unwrap();
        assert!(name.len() <= 240);
        assert!(name.encode_utf16().count() <= 180);
        assert!(name.ends_with(" (9999).webm"));
    }
}

#[test]
fn existing_files_directories_and_parallel_reservations_are_never_clobbered() {
    let temp = Temp::new();
    let destination = Arc::new(validate_destination(&temp.0).unwrap());
    let existing = temp.0.join(output_name("same", "id", "mp4", 0).unwrap());
    fs::write(&existing, "keep me").unwrap();
    let directory = temp.0.join(output_name("same", "id", "mp4", 1).unwrap());
    fs::create_dir(&directory).unwrap();
    let threads: Vec<_> = (0..8)
        .map(|number| {
            let destination = Arc::clone(&destination);
            std::thread::spawn(move || {
                let mut output = destination.reserve_output("same", "id", "mp4").unwrap();
                write!(output.file, "{number}").unwrap();
                output.path
            })
        })
        .collect();
    let paths: std::collections::HashSet<_> = threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect();
    assert_eq!(paths.len(), 8);
    for path in paths {
        assert_eq!(fs::read(path).unwrap().len(), 1);
    }
    assert_eq!(fs::read_to_string(existing).unwrap(), "keep me");
    assert!(directory.is_dir());
}

#[test]
fn hard_link_collision_preserves_its_target_and_case_collisions_on_windows() {
    let temp = Temp::new();
    let source = temp.0.join("original");
    fs::write(&source, "original contents").unwrap();
    let first = temp.0.join(output_name("title", "id", "mp4", 0).unwrap());
    fs::hard_link(&source, first).unwrap();
    let destination = validate_destination(&temp.0).unwrap();
    let mut output = destination.reserve_output("title", "id", "mp4").unwrap();
    output.file.write_all(b"new contents").unwrap();
    drop(output);
    assert_eq!(fs::read_to_string(source).unwrap(), "original contents");
    #[cfg(windows)]
    {
        let output = destination.reserve_output("TITLE", "ID", "mp4").unwrap();
        assert!(output.path.ends_with("TITLE [ID] (2).mp4"));
    }
}

#[test]
fn unicode_spaces_and_long_titles_work_with_real_filesystem_io() {
    let temp = Temp::new();
    let path = temp.0.join("Téléchargements 日本語 avec espaces");
    fs::create_dir(&path).unwrap();
    let destination = validate_destination(&path).unwrap();
    let mut output = destination
        .reserve_output(&"🦀 vidéo".repeat(1000), "日本語 ID", "mp4")
        .unwrap();
    output.file.write_all(b"works").unwrap();
    let output_path = output.path.clone();
    drop(output);
    assert_eq!(fs::read(output_path).unwrap(), b"works");
}

#[test]
fn dialog_mutation_guard_is_exclusive_and_released_on_cancellation() {
    let manager = Arc::new(DestinationManager::default());
    let guard = SelectionGuard::acquire(manager.clone()).unwrap();
    assert_eq!(
        SelectionGuard::acquire(manager.clone()).err().unwrap().code,
        ErrorCode::Busy
    );
    drop(guard);
    assert!(SelectionGuard::acquire(manager).is_ok());
}

fn ipc_app(config: &Path) -> tauri::App<tauri::test::MockRuntime> {
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.config_mut().app.app_directories_override =
        Some(serde_json::from_value(serde_json::json!(config)).unwrap());
    crate::configure_builder(tauri::test::mock_builder())
        .build(context)
        .unwrap()
}

fn destination_ipc(
    window: &tauri::WebviewWindow<tauri::test::MockRuntime>,
    command: &str,
    body: serde_json::Value,
) -> Result<serde_json::Value, serde_json::Value> {
    tauri::test::get_ipc_response(
        window,
        tauri::webview::InvokeRequest {
            cmd: command.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: if cfg!(windows) {
                "http://tauri.localhost"
            } else {
                "tauri://localhost"
            }
            .parse()
            .unwrap(),
            body: tauri::ipc::InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: tauri::test::INVOKE_KEY.into(),
        },
    )
    .map(|response| response.deserialize().unwrap())
}

#[test]
fn registered_destination_ipc_restores_preferences_and_revalidates_without_web_paths() {
    let temp = Temp::new();
    let config = temp.0.join("app config");
    let chosen = temp.0.join("Téléchargements 日本語 avec espaces");
    fs::create_dir(&chosen).unwrap();
    {
        let app = ipc_app(&config);
        let paths = DestinationPaths::for_app(app.handle()).unwrap();
        assert_eq!(paths.preference, config.join("destination.json"));
        // Use the real OS-path resolver with a temporary app-config override;
        // no user Downloads/config directory is read or probed by this test.
        paths.select(&chosen).unwrap();
    }
    let app = ipc_app(&config);
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let response = destination_ipc(
        &window,
        "get_destination",
        serde_json::json!({
            "path": temp.0.join("untrusted web path"), "recursive": true
        }),
    )
    .unwrap();
    assert_eq!(response["path"], display_path(&chosen).unwrap());
    assert_eq!(response["source"], "selected");
    assert_eq!(response["available"], true);
    assert!(response["freeBytes"].as_u64().unwrap() > 0);
    assert!(response["error"].is_null());
    assert!(!temp.0.join("untrusted web path").exists());
    assert_eq!(fs::read_dir(&chosen).unwrap().count(), 0);

    let preference_before = fs::read(config.join("destination.json")).unwrap();
    let manager = app.state::<Arc<DestinationManager>>().inner().clone();
    let guard = SelectionGuard::acquire(manager).unwrap();
    for command in ["choose_destination", "use_default_destination"] {
        let error = destination_ipc(&window, command, serde_json::json!({})).unwrap_err();
        assert_eq!(error["code"], "busy");
    }
    drop(guard);
    assert_eq!(
        fs::read(config.join("destination.json")).unwrap(),
        preference_before
    );

    fs::remove_dir(&chosen).unwrap();
    let response = destination_ipc(&window, "get_destination", serde_json::json!({})).unwrap();
    assert_eq!(response["path"], display_path(&chosen).unwrap());
    assert_eq!(response["source"], "selected");
    assert_eq!(response["available"], false);
    assert_eq!(response["error"]["code"], "missing");
    assert_eq!(
        fs::read(config.join("destination.json")).unwrap(),
        preference_before
    );

    fs::write(config.join("destination.json"), "corrupted preference").unwrap();
    let error = destination_ipc(&window, "get_destination", serde_json::json!({})).unwrap_err();
    assert_eq!(error["code"], "preference_error");
}
