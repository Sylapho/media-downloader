fn main() {
    let mut attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "get_media_info",
            "check_dependencies",
            "open_help",
            "get_destination",
            "choose_destination",
            "use_default_destination",
            "create_download",
            "cancel_download",
            "get_download_status",
            "retry_download",
            "watch_downloads",
            "list_downloads",
        ]));
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // tauri-build embeds this manifest only in the app binary. The IPC test
        // harness also needs Common Controls v6 to load Tauri on Windows.
        // Use the same manifest through the linker for all MSVC targets, avoiding
        // a duplicate manifest in the application's generated resource file.
        attributes = attributes
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
        let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("windows-app-manifest.xml");
        println!("cargo:rerun-if-changed={}", manifest.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }
    tauri_build::try_build(attributes).expect("failed to build Tauri resources");
}
