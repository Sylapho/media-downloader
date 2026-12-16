use serde::Deserialize;
use url::Url;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HelpTopic {
    YtDlp,
    Ffmpeg,
}

impl HelpTopic {
    pub fn url(&self) -> &'static str {
        match self {
            Self::YtDlp => "https://github.com/yt-dlp/yt-dlp#installation",
            Self::Ffmpeg => "https://ffmpeg.org/download.html",
        }
    }
}

pub(crate) fn navigation_allowed(url: &Url, origin: &Url) -> bool {
    url.scheme() == origin.scheme()
        && url.host_str() == origin.host_str()
        && url.port_or_known_default() == origin.port_or_known_default()
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(url.path(), "" | "/" | "/index.html")
        && url.query().is_none()
}

pub(crate) fn create_main_window<R: tauri::Runtime>(app: &tauri::App<R>) -> tauri::Result<()> {
    // Test contexts without configured windows still use the same command registry.
    let Some(window) = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
    else {
        return Ok(());
    };
    let origin = if tauri::is_dev() {
        app.config()
            .build
            .dev_url
            .clone()
            .expect("configured dev URL")
    } else if cfg!(any(windows, target_os = "android")) {
        Url::parse(if window.use_https_scheme {
            "https://tauri.localhost"
        } else {
            "http://tauri.localhost"
        })
        .unwrap()
    } else {
        Url::parse("tauri://localhost").unwrap()
    };
    tauri::WebviewWindowBuilder::from_config(app.handle(), window)?
        .on_navigation(move |url| navigation_allowed(url, &origin))
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

#[cfg(test)]
mod tests;
