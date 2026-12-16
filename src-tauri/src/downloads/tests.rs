use super::*;
use crate::{
    extractor::normalize_metadata,
    process::{ProcessRequest, ProcessRunner},
};
use std::sync::OnceLock;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "media-downloader-download-{}",
            identifier().unwrap()
        ));
        fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }
    fn destination(&self) -> ValidatedDestination {
        destinations::validate_destination(&self.0).unwrap()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture_media() -> MediaInfo {
    normalize_metadata(r#"{"id":"id/unsafe","title":"CON/日本語 %() : name","formats":[{"format_id":"mp4","ext":"mp4","acodec":"aac","vcodec":"h264"}]}"#.as_bytes()).unwrap()
}
fn intent(media: &MediaInfo) -> DownloadIntent {
    execution_intent(
        media,
        DownloadProfile::BestVideo,
        &ProcessingSupport::default(),
    )
    .unwrap()
}
/// A cancellation receiver that never fires.
fn idle() -> watch::Receiver<bool> {
    let (sender, receiver) = watch::channel(false);
    std::mem::forget(sender);
    receiver
}
fn tool() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("test-results/download-tool");
        fs::create_dir_all(&root).unwrap();
        let executable = root.join(format!("download-tool{}", std::env::consts::EXE_SUFFIX));
        let result = std::process::Command::new("rustc")
            .arg("--edition=2021")
            .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/download_tool.rs"))
            .arg("-o")
            .arg(&executable)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        executable
    })
}

#[test]
fn task_ids_are_opaque_stable_and_only_one_download_can_run() {
    let manager = DownloadManager::default();
    let first = manager.begin(DownloadProfile::BestVideo).unwrap();
    assert_eq!(first.id.len(), 32);
    assert!(first.id.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(manager.query(&first.id).unwrap().phase, Phase::Preparing);
    assert_eq!(
        manager
            .begin(DownloadProfile::SourceAudio)
            .unwrap_err()
            .code,
        ErrorCode::Busy
    );
    assert_eq!(
        manager.query("unknown").unwrap_err().code,
        ErrorCode::NotFound
    );
    update(&manager.status, &first.id, Phase::Downloading, None);
    update(
        &manager.status,
        "wrong-id",
        Phase::Completed,
        Some(Ok("wrong".into())),
    );
    assert_eq!(manager.query(&first.id).unwrap().phase, Phase::Downloading);
    update(
        &manager.status,
        &first.id,
        Phase::Failed,
        Some(Err(DownloadError::new(ErrorCode::ProcessFailed))),
    );
    update(
        &manager.status,
        &first.id,
        Phase::Completed,
        Some(Ok("wrong".into())),
    );
    assert_eq!(manager.query(&first.id).unwrap().phase, Phase::Failed);
    assert!(manager.query(&first.id).unwrap().output_path.is_none());
    let next = manager.begin(DownloadProfile::SourceAudio).unwrap();
    assert_ne!(next.id, first.id);
}

#[test]
fn requests_and_arguments_cannot_supply_paths_selectors_shells_or_secrets() {
    for extra in ["path", "flags", "formatSelector", "output", "cookies"] {
        let mut request =
            serde_json::json!({"url":"https://example.org/media","profile":"best_video"});
        request[extra] = "untrusted".into();
        assert!(serde_json::from_value::<CreateRequest>(request).is_err());
    }
    let media = fixture_media();
    let args = arguments(
        &intent(&media),
        "mp4",
        "https://example.org/media?a=1&b=$(calc)".into(),
        None,
        None,
    )
    .unwrap();
    assert_eq!(args[args.len() - 2], "--");
    assert_eq!(
        args.last().unwrap(),
        "https://example.org/media?a=1&b=$(calc)"
    );
    assert!(args
        .windows(2)
        .any(|pair| pair == ["--output", "payload.%(ext)s"]));
    assert!(args
        .iter()
        .any(|arg| arg.contains("[format_id='mp4']") && arg.contains("[ext='mp4']")));
    assert!(!args
        .iter()
        .any(|arg| arg == "--exec" || arg.contains(&media.id)));
    // The progress template and its parser agree on field order.
    let template = args
        .iter()
        .find_map(|arg| arg.strip_prefix("download:__MD_DOWNLOAD__"))
        .unwrap();
    assert!(template.starts_with("%(progress.downloaded_bytes)s|"));
    assert!(template.ends_with("|%(info.format_id)s"));
    assert!(!template.contains("url") && !template.contains("title"));
    assert!(arguments(
        &intent(&media),
        "../evil",
        "https://example.org".into(),
        None,
        None
    )
    .is_err());
}

#[tokio::test]
async fn streaming_success_preserves_existing_files_and_cleans_staging() {
    let temp = Temp::new();
    let media = fixture_media();
    let existing = temp.0.join(
        destinations::output_name(media.title.as_deref().unwrap(), &media.id, "mp4", 0).unwrap(),
    );
    fs::write(&existing, b"existing file").unwrap();
    let phases = Mutex::new(Vec::new());
    let path = execute(
        temp.destination(),
        media,
        intent(&fixture_media()),
        "ok".into(),
        tool().to_owned(),
        None,
        None,
        idle(),
        |event| {
            if let Event::Phase(phase) = event {
                phases.lock().unwrap().push(phase)
            }
        },
        || true,
    )
    .await
    .unwrap();
    assert_eq!(fs::read(&existing).unwrap(), b"existing file");
    assert_eq!(fs::read(&path).unwrap(), b"complete fixture bytes");
    assert!(path.ends_with(" (1).mp4"));
    assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 2);
    let phases = phases.lock().unwrap();
    assert!(phases.contains(&Phase::Downloading) && phases.contains(&Phase::PostProcessing));
    assert!(!phases.contains(&Phase::Completed)); // only the owning task may complete
}

#[tokio::test]
async fn failures_empty_missing_wrong_outputs_and_late_failure_never_publish() {
    for case in [
        "failed",
        "empty",
        "missing",
        "wrong-container",
        "outside",
        "duplicate",
        "late-failure",
        "flood",
    ] {
        let temp = Temp::new();
        let media = fixture_media();
        let error = execute(
            temp.destination(),
            media,
            intent(&fixture_media()),
            case.into(),
            tool().to_owned(),
            None,
            None,
            idle(),
            |_| {},
            || true,
        )
        .await
        .unwrap_err();
        let serialized = serde_json::to_string(&error).unwrap();
        assert!(!serialized.contains("secret") && !serialized.contains("https://"));
        assert!(serialized.len() < 512);
        assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 0, "{case}");
    }
}

#[tokio::test]
async fn timeout_kills_yt_dlp_and_its_descendant() {
    let temp = Temp::new();
    let error = stream::run(
        stream::Request {
            program: tool().to_owned(),
            args: vec!["descendant".into()],
            directory: temp.0.clone(),
            deadline: Duration::from_millis(700),
            format_ids: Vec::new(),
            cancel: idle(),
        },
        |_| {},
    )
    .await
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::Timeout);
    assert!(
        temp.0.join("started").exists(),
        "descendant started before timeout"
    );
    tokio::time::sleep(Duration::from_millis(3200)).await;
    assert!(
        !temp.0.join("survived").exists(),
        "descendant must be terminated"
    );
}

#[test]
fn output_validation_rejects_outside_paths_and_publication_errors_preserve_other_files() {
    let temp = Temp::new();
    let stage = Staging::new(&temp.destination()).unwrap();
    let outside = temp.0.join("outside.mp4");
    fs::write(&outside, b"existing").unwrap();
    assert_eq!(
        stream::output_path(&stage.0, &outside).unwrap_err().code,
        ErrorCode::InvalidOutput
    );
    fs::write(stage.0.join("payload.mp4"), b"valid").unwrap();
    // A directory at the output name is a collision, never a file to truncate.
    let media = fixture_media();
    let collision = temp.0.join(
        destinations::output_name(media.title.as_deref().unwrap(), &media.id, "mp4", 0).unwrap(),
    );
    fs::create_dir(&collision).unwrap();
    let path = publish(
        temp.destination(),
        media,
        intent(&fixture_media()),
        stage,
        "payload.mp4".into(),
    )
    .unwrap();
    assert!(collision.is_dir());
    assert!(Path::new(&path).is_file());
    assert_eq!(fs::read(outside).unwrap(), b"existing");
}

struct HttpFixture {
    base: String,
    task: tokio::task::JoinHandle<()>,
}
impl HttpFixture {
    async fn start() -> Self {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut byte = [0; 1];
                    while request.len() < 8192 && !request.ends_with(b"\r\n\r\n") {
                        if socket.read(&mut byte).await.unwrap_or(0) == 0 {
                            return;
                        }
                        request.push(byte[0]);
                    }
                    let text = String::from_utf8_lossy(&request);
                    let mut words = text.split_whitespace();
                    let method = words.next().unwrap_or("");
                    let path = words.next().unwrap_or("");
                    let bytes: &[u8] = match path {
                        "/sample.mp4" => include_bytes!("../../tests/fixtures/download/sample.mp4"),
                        "/sample.mpd" => include_bytes!("../../tests/fixtures/download/sample.mpd"),
                        "/init-stream0.m4s" => {
                            include_bytes!("../../tests/fixtures/download/init-stream0.m4s")
                        }
                        "/init-stream1.m4s" => {
                            include_bytes!("../../tests/fixtures/download/init-stream1.m4s")
                        }
                        "/chunk-stream0-00001.m4s" => {
                            include_bytes!("../../tests/fixtures/download/chunk-stream0-00001.m4s")
                        }
                        "/chunk-stream1-00001.m4s" => {
                            include_bytes!("../../tests/fixtures/download/chunk-stream1-00001.m4s")
                        }
                        _ => {
                            let _ = socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                            return;
                        }
                    };
                    let content_type = if path.ends_with("mpd") {
                        "application/dash+xml"
                    } else {
                        "video/mp4"
                    };
                    let header = format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
                    let _ = socket.write_all(header.as_bytes()).await;
                    if method != "HEAD" {
                        let _ = socket.write_all(bytes).await;
                    }
                });
            }
        });
        Self { base, task }
    }
}
impl Drop for HttpFixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn ipc_app(config: &Path) -> tauri::App<tauri::test::MockRuntime> {
    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.config_mut().app.app_directories_override =
        Some(serde_json::from_value(serde_json::json!(config)).unwrap());
    crate::configure_builder(tauri::test::mock_builder())
        .build(context)
        .unwrap()
}
fn ipc(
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
fn await_status(
    window: &tauri::WebviewWindow<tauri::test::MockRuntime>,
    id: &str,
    seconds: u64,
) -> serde_json::Value {
    let start = std::time::Instant::now();
    loop {
        let status = ipc(
            window,
            "get_download_status",
            serde_json::json!({"downloadId":id}),
        )
        .unwrap();
        assert_eq!(status["id"], id);
        if matches!(
            status["phase"].as_str(),
            Some("completed" | "failed" | "cancelled")
        ) {
            return status;
        }
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "task did not finish before test deadline"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn registered_download_commands_validate_requests_and_report_a_failed_rust_task() {
    let temp = Temp::new();
    let chosen = temp.0.join("chosen");
    fs::create_dir(&chosen).unwrap();
    let app = ipc_app(&temp.0.join("config"));
    destinations::select_test_destination(app.handle(), &chosen);
    fs::remove_dir(&chosen).unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let error = ipc(
        &window,
        "create_download",
        serde_json::json!({"request":{"url":"file:///private", "profile":"best_video"},"onEvent":"__CHANNEL__:1"}),
    )
    .unwrap_err();
    assert_eq!(error["code"], "invalid_url");
    let error = ipc(&window, "create_download", serde_json::json!({"request":{"url":"https://example.org/media", "profile":"best_video", "flags":["--exec=calc"], "path":temp.0},"onEvent":"__CHANNEL__:1"})).unwrap_err();
    assert!(
        error.is_string(),
        "unknown request properties are rejected by typed deserialization"
    );
    let created = ipc(
        &window,
        "create_download",
        serde_json::json!({"request":{"url":"https://example.org/media", "profile":"best_video"},"onEvent":"__CHANNEL__:1"}),
    )
    .unwrap();
    assert_eq!(created["phase"], "preparing");
    assert!(created["outputPath"].is_null());
    let id = created["id"].as_str().unwrap();
    assert_eq!(id.len(), 32);
    let status = await_status(&window, id, 5);
    assert_eq!(status["phase"], "failed");
    assert_eq!(status["error"]["code"], "destination_unavailable");
    assert!(status["outputPath"].is_null());
    let error = ipc(
        &window,
        "get_download_status",
        serde_json::json!({"downloadId":"unknown"}),
    )
    .unwrap_err();
    assert_eq!(error["code"], "not_found");
    // Cancelling an already-terminal task reports it unchanged, repeatedly.
    for _ in 0..2 {
        let status = ipc(
            &window,
            "cancel_download",
            serde_json::json!({"downloadId":id}),
        )
        .unwrap();
        assert_eq!(status["phase"], "failed");
    }
    let error = ipc(
        &window,
        "cancel_download",
        serde_json::json!({"downloadId":"unknown"}),
    )
    .unwrap_err();
    assert_eq!(error["code"], "not_found");
}

#[test]
#[ignore = "explicit authorized public download URL required; performs a real source-audio download through Tauri IPC"]
fn authorized_public_download_ipc_integration() {
    let url = std::env::var("MEDIA_DOWNLOADER_DOWNLOAD_TEST_URL")
        .expect("set an authorized public URL specifically for an actual download");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("test-results")
        .join(format!("public-download-{}", identifier().unwrap()));
    let chosen = root.join("Téléchargements 日本語 avec espaces");
    fs::create_dir_all(&chosen).unwrap();
    let app = ipc_app(&root.join("config"));
    destinations::select_test_destination(app.handle(), &chosen);
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let preview = ipc(&window, "get_media_info", serde_json::json!({"url":url}))
        .expect("preview via registered IPC");
    assert!(preview["downloadChoices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|choice| choice["profile"] == "source_audio" && choice["intent"].is_object()));
    let created = ipc(
        &window,
        "create_download",
        serde_json::json!({"request":{"url":url,"profile":"source_audio"},"onEvent":"__CHANNEL__:1"}),
    )
    .unwrap();
    let id = created["id"].as_str().unwrap();
    assert_eq!(id.len(), 32);
    let status = await_status(&window, id, 180);
    assert_eq!(status["phase"], "completed", "{}", status["error"]);
    assert!(status["error"].is_null());
    let output = Path::new(status["outputPath"].as_str().unwrap());
    assert_eq!(
        output.parent().unwrap().canonicalize().unwrap(),
        chosen.canonicalize().unwrap()
    );
    assert!(fs::metadata(output).unwrap().len() > 0);
    assert_eq!(
        fs::read_dir(&chosen).unwrap().count(),
        1,
        "one completed file and no partials"
    );
    use std::io::Write;
    let mut evidence = fs::File::create(root.join("status.json")).unwrap();
    evidence
        .write_all(serde_json::to_string_pretty(&status).unwrap().as_bytes())
        .unwrap();
    println!(
        "Public download completed: {} ({} bytes), stable ID={id}",
        output.display(),
        fs::metadata(output).unwrap().len()
    );
}

#[tokio::test]
#[ignore = "installed yt-dlp, FFmpeg and ffprobe required; real download from an offline local HTTP fixture"]
async fn real_offline_http_download_and_ffmpeg_merge() {
    let fixture = HttpFixture::start().await;
    let temp = Temp::new();
    let chosen = temp.0.join("Téléchargements 日本語 avec espaces");
    fs::create_dir(&chosen).unwrap();
    let resolver = LocalExecutables::from_environment();
    let runner = TokioProcessRunner;
    let support = ProcessingSupport::detect(&runner, &resolver).await;
    assert!(
        support.ffmpeg && support.ffprobe && support.mp3 && support.wav,
        "install supported processing tools"
    );
    let url = format!("{}/sample.mpd", fixture.base);
    let info = YtDlpExtractor::new(&runner, &resolver)
        .extract_fixture(&url)
        .await
        .unwrap();
    for profile in [
        DownloadProfile::BestVideo,
        DownloadProfile::SourceAudio,
        DownloadProfile::Mp3Audio,
        DownloadProfile::WavAudio,
    ] {
        let media = YtDlpExtractor::new(&runner, &resolver)
            .extract_fixture(&url)
            .await
            .unwrap();
        let intent = execution_intent(&media, profile, &support).unwrap();
        let expected = intent.alternatives[0].container.clone().unwrap();
        let processing = intent.requires_ffmpeg;
        if profile == DownloadProfile::BestVideo {
            assert_eq!(
                intent.alternatives[0].processing,
                download_profiles::Processing::Merge
            );
        }
        let ffmpeg = processing_path(&intent, &resolver).unwrap();
        let phases = Mutex::new(Vec::new());
        let progress = Mutex::new(Vec::new());
        let path = execute(
            destinations::validate_destination(&chosen).unwrap(),
            media,
            intent,
            url.clone(),
            resolver.resolve(Tool::YtDlp).unwrap(),
            None,
            ffmpeg,
            idle(),
            |event| match event {
                Event::Phase(phase) => phases.lock().unwrap().push(phase),
                Event::Progress(value) => progress.lock().unwrap().push(value),
            },
            || true,
        )
        .await
        .unwrap();
        // The real yt-dlp progress template is parsed into byte counts.
        assert!(
            progress
                .lock()
                .unwrap()
                .iter()
                .any(|value| value.downloaded_bytes > 0 && value.stream.is_some()),
            "{:?}",
            progress.lock().unwrap()
        );
        assert_eq!(Path::new(&path).extension().unwrap(), expected.as_str());
        assert_eq!(
            Path::new(&path).parent().unwrap().canonicalize().unwrap(),
            chosen.canonicalize().unwrap()
        );
        assert!(fs::metadata(&path).unwrap().len() > 0);
        let output = runner
            .run(ProcessRequest {
                program: resolver.resolve(Tool::Ffprobe).unwrap(),
                args: vec![
                    "-v".into(),
                    "error".into(),
                    "-show_streams".into(),
                    "-of".into(),
                    "json".into(),
                    path,
                ],
                timeout: Duration::from_secs(5),
                stdout_limit: 65536,
                stderr_limit: 8192,
            })
            .await
            .unwrap();
        assert!(output.success);
        let streams: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let types: Vec<_> = streams["streams"]
            .as_array()
            .unwrap()
            .iter()
            .map(|stream| stream["codec_type"].as_str().unwrap())
            .collect();
        assert!(types.contains(&"audio"));
        assert_eq!(
            types.contains(&"video"),
            profile == DownloadProfile::BestVideo
        );
        if processing {
            assert!(
                phases
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|phase| **phase == Phase::PostProcessing)
                    .count()
                    >= 2,
                "a real processing marker must arrive before Rust's publication phase"
            );
        }
        let audio = streams["streams"]
            .as_array()
            .unwrap()
            .iter()
            .find(|stream| stream["codec_type"] == "audio")
            .unwrap();
        assert_eq!(
            audio["codec_name"],
            match profile {
                DownloadProfile::Mp3Audio => "mp3",
                DownloadProfile::WavAudio => "pcm_s16le",
                _ => "aac",
            }
        );
    }
    assert!(!info.formats.is_empty());
    assert_eq!(
        fs::read_dir(&chosen).unwrap().count(),
        4,
        "no partial or staging files survive"
    );
    // A genuinely failing HTTP request through the real executable cannot publish.
    let media = YtDlpExtractor::new(&runner, &resolver)
        .extract_fixture(&url)
        .await
        .unwrap();
    let intent = execution_intent(&media, DownloadProfile::SourceAudio, &support).unwrap();
    let error = execute(
        destinations::validate_destination(&chosen).unwrap(),
        media,
        intent,
        format!("{}/missing.mpd", fixture.base),
        resolver.resolve(Tool::YtDlp).unwrap(),
        None,
        None,
        idle(),
        |_| {},
        || true,
    )
    .await
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::ProcessFailed);
    assert_eq!(fs::read_dir(chosen).unwrap().count(), 4);
}

#[test]
fn progress_parsing_never_invents_totals_and_tolerates_malformed_fields() {
    let ids = vec!["137".to_owned(), "140".to_owned()];
    let full = stream::progress(b"512|1024|NA|256.4|2.6|140", &ids).unwrap();
    assert_eq!(
        full,
        Progress {
            downloaded_bytes: 512,
            total_bytes: Some(1024),
            total_is_estimate: false,
            speed_bytes_per_second: Some(256),
            eta_seconds: Some(3),
            stream: Some(2),
            streams: 2,
        }
    );
    // Unknown total: no total, so the UI cannot derive a percentage.
    let unknown = stream::progress(b"512|NA|NA|NA|NA|137", &ids).unwrap();
    assert_eq!(unknown.total_bytes, None);
    assert!(!unknown.total_is_estimate);
    assert_eq!(unknown.stream, Some(1));
    // Estimates are flagged; the exact total wins when both are present.
    let estimate = stream::progress(b"10|NA|2000.7|NA|NA|137", &ids).unwrap();
    assert_eq!(
        (estimate.total_bytes, estimate.total_is_estimate),
        (Some(2001), true)
    );
    let both = stream::progress(b"10|100|2000|NA|NA|137", &ids).unwrap();
    assert_eq!(
        (both.total_bytes, both.total_is_estimate),
        (Some(100), false)
    );
    // Reordered/inconsistent: a total below received bytes is dropped.
    let inconsistent = stream::progress(b"5000|100|NA|NA|NA|137", &ids).unwrap();
    assert_eq!(inconsistent.total_bytes, None);
    // Missing trailing fields and unknown or hostile format IDs.
    let short = stream::progress(b"42", &ids).unwrap();
    assert_eq!(
        (short.downloaded_bytes, short.total_bytes, short.stream),
        (42, None, None)
    );
    let piped = stream::progress(b"1|NA|NA|NA|NA|137|140", &ids).unwrap();
    assert_eq!(piped.stream, None);
    // Malformed: no downloaded count means no progress at all.
    for line in [
        &b""[..],
        b"NA|100",
        b"-1|100",
        b"nan|100",
        b"inf|100",
        b"1e300|NA",
        b"abc|def",
        b"\xff\xfe",
    ] {
        assert_eq!(stream::progress(line, &ids), None, "{line:?}");
    }
    // Hostile numbers in optional fields become unknown, not zero or huge.
    let hostile = stream::progress(b"1|-5|NaN|inf|-3|137", &ids).unwrap();
    assert_eq!(
        (
            hostile.total_bytes,
            hostile.speed_bytes_per_second,
            hostile.eta_seconds
        ),
        (None, None, None)
    );
}

#[tokio::test]
async fn streamed_progress_reaches_the_owning_task_only_while_downloading() {
    let temp = Temp::new();
    let events = Mutex::new(Vec::new());
    execute(
        temp.destination(),
        fixture_media(),
        intent(&fixture_media()),
        "progress".into(),
        tool().to_owned(),
        None,
        None,
        idle(),
        |event| events.lock().unwrap().push(event),
        || true,
    )
    .await
    .unwrap();
    let events = events.into_inner().unwrap();
    let progress: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Progress(value) => Some(value.downloaded_bytes),
            Event::Phase(_) => None,
        })
        .collect();
    assert_eq!(progress, [0, 50, 100], "malformed line skipped, order kept");
    assert_eq!(
        events.last(),
        Some(&Event::Phase(Phase::PostProcessing)),
        "publication follows the transfer"
    );

    let manager = DownloadManager::default();
    let task = manager.begin(DownloadProfile::BestVideo).unwrap();
    let sample = stream::progress(b"1|2|NA|NA|NA|mp4", &[]).unwrap();
    // Progress before the transfer starts, or for another task, is ignored.
    record(&manager.status, &task.id, Event::Progress(sample.clone()));
    assert!(manager.query(&task.id).unwrap().progress.is_none());
    record(&manager.status, &task.id, Event::Phase(Phase::Downloading));
    record(&manager.status, "old-task", Event::Progress(sample.clone()));
    assert!(manager.query(&task.id).unwrap().progress.is_none());
    record(&manager.status, &task.id, Event::Progress(sample.clone()));
    assert_eq!(
        manager.query(&task.id).unwrap().progress,
        Some(sample.clone())
    );
    // FFmpeg processing is indeterminate: progress is cleared, and late
    // download progress can neither regress the phase nor reappear.
    record(
        &manager.status,
        &task.id,
        Event::Phase(Phase::PostProcessing),
    );
    record(&manager.status, &task.id, Event::Phase(Phase::Downloading));
    record(&manager.status, &task.id, Event::Progress(sample));
    let status = manager.query(&task.id).unwrap();
    assert_eq!(status.phase, Phase::PostProcessing);
    assert!(status.progress.is_none());
}

#[test]
fn notifications_are_throttled_but_phase_changes_and_terminal_states_are_sent() {
    let manager = DownloadManager::default();
    let task = manager.begin(DownloadProfile::BestVideo).unwrap();
    let sent = Mutex::new(Vec::new());
    let notifier = Notifier {
        state: manager.status.clone(),
        id: task.id.clone(),
        send: |status: DownloadStatus| sent.lock().unwrap().push(status),
        last: Mutex::new(None),
    };
    notifier.event(Event::Phase(Phase::Downloading));
    for downloaded in 0..1000 {
        let line = format!("{downloaded}|1000|NA|NA|NA|mp4");
        notifier.event(Event::Progress(
            stream::progress(line.as_bytes(), &[]).unwrap(),
        ));
    }
    // A burst of 1000 progress lines yields one snapshot, not 1000.
    assert_eq!(sent.lock().unwrap().len(), 1);
    std::thread::sleep(PROGRESS_INTERVAL);
    notifier.event(Event::Progress(
        stream::progress(b"999|1000|NA|NA|NA|mp4", &[]).unwrap(),
    ));
    assert_eq!(sent.lock().unwrap().len(), 2);
    assert_eq!(
        sent.lock().unwrap()[1]
            .progress
            .as_ref()
            .unwrap()
            .downloaded_bytes,
        999
    );
    notifier.event(Event::Phase(Phase::PostProcessing));
    update(
        &manager.status,
        &task.id,
        Phase::Completed,
        Some(Ok("done".into())),
    );
    notifier.emit(true);
    let phases: Vec<_> = sent.lock().unwrap().iter().map(|s| s.phase).collect();
    assert_eq!(
        phases,
        [
            Phase::Downloading,
            Phase::Downloading,
            Phase::PostProcessing,
            Phase::Completed
        ]
    );
    // A newer task makes the old notifier silent.
    manager.begin(DownloadProfile::SourceAudio).unwrap();
    notifier.emit(true);
    assert_eq!(sent.lock().unwrap().len(), 4);
}

#[test]
fn cancellation_is_idempotent_and_never_overrides_terminal_or_publishing_tasks() {
    let manager = std::sync::Arc::new(DownloadManager::default());
    assert_eq!(
        manager.cancel("unknown").unwrap_err().code,
        ErrorCode::NotFound
    );
    let task = manager.begin(DownloadProfile::BestVideo).unwrap();
    let (sender, mut receiver) = watch::channel(false);
    *manager.cancel.lock().unwrap() = Some((task.id.clone(), sender));
    record(&manager.status, &task.id, Event::Phase(Phase::Downloading));
    // Many rapid, concurrent cancellations: one consistent terminal state.
    let threads: Vec<_> = (0..16)
        .map(|_| {
            let manager = manager.clone();
            let id = task.id.clone();
            std::thread::spawn(move || manager.cancel(&id).unwrap().phase)
        })
        .collect();
    for thread in threads {
        assert_eq!(thread.join().unwrap(), Phase::Cancelled);
    }
    assert!(*receiver.borrow_and_update(), "the worker was signalled");
    // The worker's late outcome cannot overwrite the cancellation.
    assert!(!commit(&manager.status, &task.id));
    update(
        &manager.status,
        &task.id,
        Phase::Completed,
        Some(Ok("late".into())),
    );
    let status = manager.query(&task.id).unwrap();
    assert_eq!(status.phase, Phase::Cancelled);
    assert!(status.output_path.is_none() && status.progress.is_none());
    // Cancelled is terminal: a new download may start.
    let next = manager.begin(DownloadProfile::SourceAudio).unwrap();
    assert_eq!(
        manager.cancel(&task.id).unwrap_err().code,
        ErrorCode::NotFound
    );
    // Once publication is claimed, cancel reports the task unchanged.
    record(&manager.status, &next.id, Event::Phase(Phase::Downloading));
    assert!(commit(&manager.status, &next.id));
    assert_eq!(manager.cancel(&next.id).unwrap().phase, Phase::Downloading);
    update(
        &manager.status,
        &next.id,
        Phase::Completed,
        Some(Ok("done".into())),
    );
    let done = manager.cancel(&next.id).unwrap();
    assert_eq!(
        (done.phase, done.output_path.as_deref()),
        (Phase::Completed, Some("done"))
    );
}

#[tokio::test]
async fn cancelling_a_transfer_kills_the_process_tree_and_keeps_existing_files() {
    let temp = Temp::new();
    let media = fixture_media();
    let existing = temp.0.join(
        destinations::output_name(media.title.as_deref().unwrap(), &media.id, "mp4", 0).unwrap(),
    );
    fs::write(&existing, b"existing file").unwrap();
    let (sender, receiver) = watch::channel(false);
    let started = std::time::Instant::now();
    let committed = std::sync::atomic::AtomicBool::new(false);
    let (error, ()) = tokio::join!(
        async {
            execute(
                temp.destination(),
                media,
                intent(&fixture_media()),
                "slow".into(),
                tool().to_owned(),
                None,
                None,
                receiver,
                |_| {},
                || {
                    committed.store(true, std::sync::atomic::Ordering::SeqCst);
                    true
                },
            )
            .await
            .unwrap_err()
        },
        async {
            // Wait until the descendant has started, then cancel repeatedly.
            while !temp.0.join("started").exists() {
                assert!(started.elapsed() < Duration::from_secs(5));
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            for _ in 0..3 {
                let _ = sender.send(true);
            }
        }
    );
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "cancel is prompt"
    );
    assert!(!committed.load(std::sync::atomic::Ordering::SeqCst));
    tokio::time::sleep(Duration::from_millis(3500)).await;
    assert!(!temp.0.join("survived").exists(), "descendant terminated");
    assert!(
        !temp.0.join("survived-parent").exists(),
        "yt-dlp terminated"
    );
    assert_eq!(fs::read(&existing).unwrap(), b"existing file");
    // Only the pre-existing file and the fixture's marker remain: the staging
    // directory and its partial file are gone.
    let mut names: Vec<_> = fs::read_dir(&temp.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.contains(&"started".to_owned()));
}

#[tokio::test]
async fn cancellation_before_the_transfer_or_before_publication_creates_nothing() {
    let temp = Temp::new();
    let (sender, receiver) = watch::channel(false);
    sender.send(true).unwrap();
    let error = execute(
        temp.destination(),
        fixture_media(),
        intent(&fixture_media()),
        "ok".into(),
        tool().to_owned(),
        None,
        None,
        receiver,
        |_| {},
        || true,
    )
    .await
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 0);
    // A transfer that finished just as the task was cancelled is not published.
    let error = execute(
        temp.destination(),
        fixture_media(),
        intent(&fixture_media()),
        "ok".into(),
        tool().to_owned(),
        None,
        None,
        idle(),
        |_| {},
        || false,
    )
    .await
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 0);
}
