use super::*;
#[cfg(feature = "custom-protocol")]
use tauri::Manager;

#[test]
fn navigation_is_confined_to_the_exact_app_origin_and_entry_page() {
    for origin in [
        "http://tauri.localhost",
        "https://tauri.localhost",
        "tauri://localhost",
        "http://localhost:1420",
    ] {
        let origin = Url::parse(origin).unwrap();
        for path in ["/", "/index.html", "/#workspace"] {
            assert!(navigation_allowed(&origin.join(path).unwrap(), &origin));
        }
        for destination in [
            "https://evil.example/",
            "file:///C:/secret",
            "javascript:alert(1)",
            "data:text/html,evil",
            "http://127.0.0.1/",
            "http://tauri.localhost.evil.example/",
            "http://tauri.localhost:1234/",
            "http://user:secret@tauri.localhost/",
            "http://localhost:1421/",
        ] {
            assert!(!navigation_allowed(
                &Url::parse(destination).unwrap(),
                &origin
            ));
        }
        assert!(!navigation_allowed(
            &origin.join("/evil.html").unwrap(),
            &origin
        ));
        assert!(!navigation_allowed(
            &origin.join("/?redirect=https://evil.example").unwrap(),
            &origin
        ));
    }
}

#[test]
fn help_topics_cannot_accept_untrusted_urls_paths_or_commands() {
    assert_eq!(
        serde_json::from_str::<HelpTopic>("\"yt_dlp\"")
            .unwrap()
            .url(),
        "https://github.com/yt-dlp/yt-dlp#installation"
    );
    assert_eq!(
        serde_json::from_str::<HelpTopic>("\"ffmpeg\"")
            .unwrap()
            .url(),
        "https://ffmpeg.org/download.html"
    );
    for value in [
        "https://evil.example",
        "file:///C:/secret",
        "javascript:alert(1)",
        "cmd.exe",
        "--exec=calc",
    ] {
        assert!(serde_json::from_value::<HelpTopic>(serde_json::json!(value)).is_err());
    }
}

#[test]
fn production_csp_and_capabilities_match_the_thumbnail_and_command_policy() {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    let security = &config["app"]["security"];
    assert!(security["csp"].is_object());
    let csp = &security["csp"];
    for directive in [
        "default-src",
        "script-src-attr",
        "style-src-attr",
        "object-src",
        "frame-src",
        "worker-src",
        "base-uri",
        "form-action",
    ] {
        assert_eq!(csp[directive], "'none'", "{directive}");
    }
    assert_eq!(csp["script-src"], "'self'");
    assert_eq!(csp["style-src"], "'self'");
    assert_eq!(csp["connect-src"], "ipc: http://ipc.localhost");
    let policy: serde_json::Value =
        serde_json::from_str(include_str!("../../../security-policy.json")).unwrap();
    let allowed: Vec<_> = csp["img-src"]
        .as_str()
        .unwrap()
        .split_whitespace()
        .filter(|value| *value != "'self'")
        .collect();
    assert_eq!(
        allowed,
        policy["thumbnailOrigins"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect::<Vec<_>>()
    );
    assert_eq!(security["capabilities"], serde_json::json!(["default"]));
    assert_eq!(security["freezePrototype"], true);
    assert!(security
        .get("dangerousDisableAssetCspModification")
        .is_none());
    assert_eq!(config["app"]["windows"][0]["create"], false);
    let capability: serde_json::Value =
        serde_json::from_str(include_str!("../../capabilities/default.json")).unwrap();
    assert_eq!(capability["local"], true);
    assert!(capability.get("remote").is_none());
    assert_eq!(capability["windows"], serde_json::json!(["main"]));
    assert_eq!(
        capability["permissions"],
        serde_json::json!([
            "allow-get-media-info",
            "allow-check-dependencies",
            "allow-open-help",
            "allow-get-destination",
            "allow-choose-destination",
            "allow-use-default-destination",
            "allow-create-download",
            "allow-cancel-download",
            "allow-get-download-status",
            "allow-retry-download",
            "allow-watch-downloads",
            "allow-list-downloads"
        ])
    );
}

#[test]
#[cfg(feature = "custom-protocol")]
fn production_security_assets() {
    // Real Tauri-generated assets, nonces, script hashes and ACL, not a hand-built CSP.
    let context = tauri::generate_context!();
    let keys: Vec<_> = context
        .assets()
        .iter()
        .map(|(key, _)| key.to_string())
        .collect();
    let app = crate::configure_builder(tauri::test::mock_builder())
        .build(context)
        .unwrap();
    let index = app
        .asset_resolver()
        .get_for_scheme("index.html".into(), false)
        .unwrap();
    let csp = index.csp_header.as_ref().expect("production CSP header");
    assert!(csp.contains("sha256-"));
    assert!(!csp.contains("unsafe-inline") && !csp.contains("unsafe-eval"));
    assert!(csp.contains("form-action 'none'") && csp.contains("https://i.ytimg.com"));
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("test-results/tauri-assets");
    std::fs::create_dir_all(&root).unwrap();
    for key in keys {
        let target = root.join(key.trim_start_matches('/'));
        assert!(target.starts_with(&root));
        let asset = app.asset_resolver().get_for_scheme(key, false).unwrap();
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, asset.bytes).unwrap();
    }
    std::fs::write(
        root.join("csp.json"),
        serde_json::to_vec(&serde_json::json!({"csp": csp})).unwrap(),
    )
    .unwrap();

    // Building a mock app does not run the native event loop or its setup hook.
    create_main_window(&app).unwrap();
    let webview = app.get_webview_window("main").unwrap();
    for (command, source, allowed) in [
        ("get_media_info", "http://tauri.localhost", cfg!(windows)),
        ("get_media_info", "tauri://localhost", !cfg!(windows)),
        ("get_media_info", "https://evil.example", false),
        ("plugin:opener|open_url", "http://tauri.localhost", false),
        ("plugin:shell|execute", "http://tauri.localhost", false),
        ("plugin:dialog|open", "http://tauri.localhost", false),
        ("plugin:fs|write_file", "http://tauri.localhost", false),
        ("plugin:fs|read_file", "http://tauri.localhost", false),
        ("get_destination", "https://evil.example", false),
        ("choose_destination", "https://evil.example", false),
        ("use_default_destination", "https://evil.example", false),
        ("create_download", "https://evil.example", false),
        ("get_download_status", "https://evil.example", false),
        ("cancel_download", "https://evil.example", false),
        ("retry_download", "https://evil.example", false),
        ("watch_downloads", "https://evil.example", false),
        ("list_downloads", "https://evil.example", false),
        (
            "plugin:webview|create_webview_window",
            "http://tauri.localhost",
            false,
        ),
        ("greet", "http://tauri.localhost", false),
    ] {
        let error = tauri::test::get_ipc_response(
            &webview,
            tauri::webview::InvokeRequest {
                cmd: command.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: source.parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(serde_json::json!({"url":"file:///private"})),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
        .unwrap_err();
        if allowed {
            assert_eq!(error["code"], "invalid_url");
        } else {
            assert!(
                error.is_string(),
                "forbidden IPC should be denied: {command} {source}: {error}"
            );
        }
    }
    let other = tauri::WebviewWindowBuilder::new(&app, "unprivileged", Default::default())
        .build()
        .unwrap();
    for command in [
        "get_media_info",
        "get_destination",
        "choose_destination",
        "use_default_destination",
        "create_download",
        "cancel_download",
        "get_download_status",
        "retry_download",
        "watch_downloads",
        "list_downloads",
    ] {
        let error = tauri::test::get_ipc_response(
            &other,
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
                body: tauri::ipc::InvokeBody::Json(serde_json::json!({"url":"file:///private"})),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        )
        .unwrap_err();
        assert!(
            error.is_string(),
            "a different window must not inherit app permissions: {error}"
        );
    }
}
