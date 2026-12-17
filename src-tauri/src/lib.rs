mod dependencies;
pub mod destinations;
mod download_profiles;
mod downloads;
mod extractor;
mod js_runtime;
mod process;
mod security;
mod url_policy;

#[tauri::command]
async fn get_media_info(url: String) -> Result<MediaPreviewInfo, extractor::ExtractionError> {
    let analysis = async {
        let runner = process::TokioProcessRunner;
        let resolver = dependencies::LocalExecutables::from_environment();
        let info = extractor::YtDlpExtractor::new(&runner, &resolver)
            .extract(&url)
            .await?;
        let support = if info.formats.is_empty() || info.is_live || info.has_drm {
            download_profiles::ProcessingSupport::default()
        } else {
            download_profiles::ProcessingSupport::detect(&runner, &resolver).await
        };
        Ok(MediaPreviewInfo::new(info, &support))
    };
    tokio::time::timeout(std::time::Duration::from_secs(30), analysis)
        .await
        .map_err(|_| {
            extractor::ExtractionError::new(
                extractor::ExtractionErrorCode::Timeout,
                "Media analysis and output checks exceeded 30 seconds. Check your tools and network, then retry.",
            )
        })?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaPreviewInfo {
    #[serde(flatten)]
    media: extractor::MediaInfo,
    download_choices: Vec<download_profiles::DownloadChoice>,
}

impl MediaPreviewInfo {
    fn new(media: extractor::MediaInfo, support: &download_profiles::ProcessingSupport) -> Self {
        Self {
            download_choices: download_profiles::choices(&media, support),
            media,
        }
    }
}

#[tauri::command]
async fn check_dependencies() -> Vec<dependencies::DependencyStatus> {
    dependencies::check_dependencies(
        &process::TokioProcessRunner,
        &dependencies::LocalExecutables::from_environment(),
    )
    .await
}

#[tauri::command]
fn open_help<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    topic: security::HelpTopic,
) -> Result<(), &'static str> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(topic.url(), None::<&str>)
        .map_err(|_| "Could not open the setup guide in your browser.")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    configure_builder(tauri::Builder::default())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn configure_builder<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(downloads::DownloadManager::default())
        .manage(std::sync::Arc::new(
            destinations::DestinationManager::default(),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .setup(|app| {
            security::create_main_window(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_help,
            check_dependencies,
            get_media_info,
            destinations::get_destination,
            destinations::choose_destination,
            destinations::use_default_destination,
            downloads::create_download,
            downloads::cancel_download,
            downloads::get_download_status,
            downloads::retry_download,
            downloads::watch_downloads,
            downloads::list_downloads
        ])
}

#[cfg(test)]
mod tests {
    #[test]
    fn dependency_command_is_registered_and_returns_typed_ipc_statuses() {
        let app = super::configure_builder(tauri::test::mock_builder())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let response = tauri::test::get_ipc_response(
            &webview,
            tauri::webview::InvokeRequest {
                cmd: "check_dependencies".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: if cfg!(windows) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .unwrap(),
                body: tauri::ipc::InvokeBody::default(),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
        let statuses = response.as_array().unwrap();
        assert_eq!(statuses.len(), 5);
        for (status, tool) in statuses
            .iter()
            .zip(["yt-dlp", "ffmpeg", "ffprobe", "deno", "node"])
        {
            assert_eq!(status["tool"], tool);
            if status["available"].as_bool().unwrap() {
                assert!(status["version"].is_string());
                assert!(status["error"].is_null());
            } else {
                assert!(status["error"]["code"].is_string());
                assert!(status["error"]["message"].is_string());
            }
        }
    }

    #[test]
    #[ignore = "manual metadata-only IPC check: installed yt-dlp and an authorized public URL required"]
    fn authorized_public_url_ipc_integration() {
        let url = std::env::var("MEDIA_DOWNLOADER_TEST_URL")
            .expect("set MEDIA_DOWNLOADER_TEST_URL to an authorized public single-media URL");
        let app = super::configure_builder(tauri::test::mock_builder())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let response = tauri::test::get_ipc_response(
            &webview,
            tauri::webview::InvokeRequest {
                cmd: "get_media_info".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: if cfg!(windows) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .unwrap(),
                body: tauri::ipc::InvokeBody::Json(serde_json::json!({"url": url})),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
        .expect("metadata IPC failed")
        .deserialize::<serde_json::Value>()
        .unwrap();
        for key in [
            "id",
            "title",
            "duration",
            "thumbnail",
            "uploader",
            "formats",
        ] {
            assert!(
                response.get(key).is_some(),
                "missing MediaInfo field: {key}"
            );
        }
        assert!(!response["id"].as_str().unwrap().is_empty());
        let formats = response["formats"].as_array().unwrap();
        assert!(!formats.is_empty());
        for format in formats {
            assert!(format["formatId"].is_string());
            assert!(format.get("format_id").is_none());
        }
        let choices = response["downloadChoices"]
            .as_array()
            .expect("typed output choices");
        assert_eq!(choices.len(), 4);
        assert!(
            choices.iter().any(|choice| choice["intent"].is_object()),
            "expected a selectable source output"
        );
        for choice in choices {
            assert!(choice["profile"].is_string());
            assert!(choice["intent"].is_object() || choice["error"]["message"].is_string());
        }
        println!(
            "IPC metadata: title={}, duration={} seconds, formats={}",
            response["title"],
            response["duration"],
            formats.len()
        );
    }

    #[test]
    fn media_command_is_registered_and_serializes_invalid_url_errors() {
        let app = super::configure_builder(tauri::test::mock_builder())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let error = tauri::test::get_ipc_response(
            &webview,
            tauri::webview::InvokeRequest {
                cmd: "get_media_info".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: if cfg!(windows) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .unwrap(),
                body: tauri::ipc::InvokeBody::Json(serde_json::json!({"url":"file:///private"})),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
        .unwrap_err();
        assert_eq!(error["code"], "invalid_url");
        assert!(error["message"].as_str().unwrap().contains("HTTP"));
    }
}
