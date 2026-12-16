use crate::{
    dependencies::{ErrorCode as DependencyErrorCode, ExecutableResolver, Tool},
    process::{ProcessError, ProcessRequest, ProcessRunner},
    url_policy::{DnsResolver, SystemDns},
};
use serde::Serialize;
use serde_json::Value;
use std::{collections::HashSet, time::Duration};
use url::Host;

#[cfg(test)]
mod tests;

const EXTRACTION_TIMEOUT: Duration = Duration::from_secs(30);
const JSON_LIMIT: u64 = 4 * 1024 * 1024;
const DIAGNOSTIC_LIMIT: u64 = 64 * 1024;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExtractionErrorCode {
    InvalidUrl,
    MissingYtDlp,
    InvalidConfiguration,
    PermissionDenied,
    Timeout,
    OutputLimit,
    UnsupportedContent,
    AuthenticationRequired,
    RuntimeRequired,
    RuntimeUnsupported,
    RuntimeInvalidConfiguration,
    EjsRequired,
    NetworkError,
    ExtractionFailed,
    InvalidMetadata,
}

#[derive(Debug, Serialize)]
pub(crate) struct ExtractionError {
    pub code: ExtractionErrorCode,
    pub message: String,
}

impl ExtractionError {
    pub(crate) fn new(code: ExtractionErrorCode, message: &str) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MediaInfo {
    pub id: String,
    pub title: Option<String>,
    /// Seconds; unknown/live durations remain null.
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub uploader: Option<String>,
    pub is_live: bool,
    pub has_drm: bool,
    #[serde(skip)]
    pub ambiguous_format_ids: HashSet<String>,
    pub formats: Vec<MediaFormat>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MediaFormat {
    pub format_id: String,
    pub extension: Option<String>,
    pub format_note: Option<String>,
    pub audio_codec: Option<String>,
    pub video_codec: Option<String>,
    pub has_audio: Option<bool>,
    pub has_video: Option<bool>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    /// Bitrates in kilobits per second, sample rate in Hz, sizes in bytes.
    pub audio_bitrate: Option<f64>,
    pub video_bitrate: Option<f64>,
    pub total_bitrate: Option<f64>,
    pub sample_rate: Option<u32>,
    pub file_size: Option<f64>,
    pub file_size_approx: Option<f64>,
}

/// The yt-dlp adapter owns command policy and normalization; execution and
/// executable resolution remain replaceable for offline tests/future sidecars.
pub(crate) struct YtDlpExtractor<'a, R, E, D = SystemDns> {
    runner: &'a R,
    resolver: &'a E,
    dns: &'a D,
}

impl<'a, R: ProcessRunner, E: ExecutableResolver> YtDlpExtractor<'a, R, E> {
    pub fn new(runner: &'a R, resolver: &'a E) -> Self {
        Self {
            runner,
            resolver,
            dns: &SystemDns,
        }
    }
}

impl<'a, R: ProcessRunner, E: ExecutableResolver, D: DnsResolver> YtDlpExtractor<'a, R, E, D> {
    #[cfg(test)]
    pub fn with_dns<N: DnsResolver>(self, dns: &'a N) -> YtDlpExtractor<'a, R, E, N> {
        YtDlpExtractor {
            runner: self.runner,
            resolver: self.resolver,
            dns,
        }
    }

    pub async fn extract(&self, input: &str) -> Result<MediaInfo, ExtractionError> {
        let url = validate_url(input)?;
        // Include runtime probing in the existing 30-second deadline.
        tokio::time::timeout(EXTRACTION_TIMEOUT, self.extract_validated(url))
            .await
            .map_err(|_| process_error(ProcessError::Timeout))?
    }

    async fn extract_validated(&self, url: String) -> Result<MediaInfo, ExtractionError> {
        let destination = crate::url_policy::media_url(&url).expect("already validated URL");
        if let Some(Host::Domain(host)) = destination.host() {
            let addresses = tokio::time::timeout(Duration::from_secs(3), self.dns.lookup(host, destination.port_or_known_default().unwrap()))
                .await
                .map_err(|_| ExtractionError::new(ExtractionErrorCode::NetworkError, "The initial media hostname lookup timed out. Check your network and retry."))?
                .map_err(|_| ExtractionError::new(ExtractionErrorCode::NetworkError, "Could not resolve the initial media hostname. Check the public URL and your network."))?;
            if addresses.is_empty() {
                return Err(ExtractionError::new(ExtractionErrorCode::NetworkError, "The initial media hostname has no usable addresses. Check the public URL and your network."));
            }
            if addresses
                .iter()
                .any(|address| !crate::url_policy::public_ip(*address))
            {
                return Err(invalid_url());
            }
        }
        self.run_metadata(url).await
    }

    // Localhost is permitted only by a Rust test entry point, never by IPC or
    // production URL policy. It otherwise uses the real extraction adapter.
    #[cfg(test)]
    pub(crate) async fn extract_fixture(&self, input: &str) -> Result<MediaInfo, ExtractionError> {
        let url = url::Url::parse(input).expect("HTTP fixture URL");
        assert_eq!(url.scheme(), "http");
        assert_eq!(url.host_str(), Some("127.0.0.1"));
        self.run_metadata(input.to_owned()).await
    }

    async fn run_metadata(&self, url: String) -> Result<MediaInfo, ExtractionError> {
        let program = self.resolver.resolve(Tool::YtDlp).map_err(|error| match error.code {
            DependencyErrorCode::NotFound => missing_tool(),
            _ => ExtractionError::new(ExtractionErrorCode::InvalidConfiguration, "Fix MEDIA_DOWNLOADER_YT_DLP_PATH: use an absolute native executable path, without surrounding quotes or shell scripts."),
        })?;
        let runtime = crate::js_runtime::select_runtime(self.runner, self.resolver).await?;
        let mut args = [
            "--ignore-config",
            "--no-playlist",
            "--dump-single-json",
            "--simulate",
            "--skip-download",
            "--no-cache-dir",
            "--no-plugin-dirs",
            "--no-js-runtimes",
            "--no-remote-components",
            "--no-progress",
            "--no-color",
            "--socket-timeout",
            "15",
            "--retries",
            "0",
            "--extractor-retries",
            "0",
            "--playlist-items",
            "1",
        ]
        .map(str::to_owned)
        .to_vec();
        if let Some(argument) = runtime.argument {
            args.extend(["--js-runtimes".into(), argument]);
        }
        args.push("--".into());
        args.push(url);
        let output = self
            .runner
            .run(ProcessRequest {
                program,
                args,
                timeout: EXTRACTION_TIMEOUT,
                stdout_limit: JSON_LIMIT,
                stderr_limit: DIAGNOSTIC_LIMIT,
            })
            .await
            .map_err(process_error)?;
        // yt-dlp can exit successfully with missing challenge components and
        // an incomplete format list. Do not silently present that as success.
        if let Some(mut error) = javascript_error(&output.stderr) {
            if error.code == ExtractionErrorCode::RuntimeRequired
                && runtime.unavailable_code == ExtractionErrorCode::RuntimeUnsupported
            {
                error = unsupported_runtime();
            }
            return Err(error);
        }
        if !output.success {
            return Err(command_error(&output.stderr));
        }
        normalize_metadata(&output.stdout)
    }
}

fn missing_tool() -> ExtractionError {
    ExtractionError::new(ExtractionErrorCode::MissingYtDlp, "yt-dlp was not found. Install a current yt-dlp release and add it to PATH, or set MEDIA_DOWNLOADER_YT_DLP_PATH to its absolute executable path.")
}

fn process_error(error: ProcessError) -> ExtractionError {
    use ExtractionErrorCode as Code;
    match error {
        ProcessError::NotFound => missing_tool(),
        ProcessError::PermissionDenied => ExtractionError::new(Code::PermissionDenied, "Cannot execute yt-dlp. Check its file permissions and configured path."),
        ProcessError::Timeout => ExtractionError::new(Code::Timeout, "Metadata extraction exceeded 30 seconds. Check your connection and try again."),
        ProcessError::OutputLimit => ExtractionError::new(Code::OutputLimit, "yt-dlp returned too much output (4 MiB metadata or 64 KiB diagnostics). Use a single media URL and update yt-dlp."),
        ProcessError::Failed(_) => ExtractionError::new(Code::ExtractionFailed, "Could not run yt-dlp. Check or replace the executable and try again."),
    }
}

fn command_error(stderr: &[u8]) -> ExtractionError {
    use ExtractionErrorCode as Code;
    let text = String::from_utf8_lossy(stderr).to_lowercase();
    let contains = |patterns: &[&str]| patterns.iter().any(|pattern| text.contains(pattern));
    // Do not expose raw tool diagnostics (which may contain signed URLs/tokens).
    if contains(&[
        "sign in",
        "sign-in",
        "login",
        "log in",
        "private video",
        "cookies",
        "age-restricted",
        "age restricted",
        "members-only",
        "premium",
    ]) {
        ExtractionError::new(Code::AuthenticationRequired, "This media requires authentication or access permissions. Choose a public media URL; cookies and login are not supported.")
    } else if contains(&[
        "unsupported url",
        "no suitable extractor",
        "not supported",
        "unavailable",
        "not available",
        "has been removed",
        "copyright",
        "geo-restricted",
        "geo restricted",
    ]) {
        ExtractionError::new(Code::UnsupportedContent, "This URL or media is unsupported or unavailable. Check the URL, choose a public single media item and update yt-dlp.")
    } else if contains(&["timed out", "timeout"]) {
        ExtractionError::new(
            Code::Timeout,
            "The media site did not respond in time. Check your connection and try again.",
        )
    } else if contains(&[
        "unable to download",
        "unable to connect",
        "connection",
        "http error",
        "dns",
        "name resolution",
        "network",
    ]) {
        ExtractionError::new(
            Code::NetworkError,
            "Could not reach the media site. Check your connection or try again later.",
        )
    } else {
        ExtractionError::new(Code::ExtractionFailed, "yt-dlp could not extract this media. Update yt-dlp, verify it is a supported public URL and try again.")
    }
}

fn unsupported_runtime() -> ExtractionError {
    ExtractionError::new(ExtractionErrorCode::RuntimeUnsupported,
        "No usable supported JavaScript runtime was found. Install a stable Deno >= 2.3 (recommended) or Node >= 22, check executable permissions/PATH, and restart the app. pnpm is not required.")
}

fn javascript_error(stderr: &[u8]) -> Option<ExtractionError> {
    let text = String::from_utf8_lossy(stderr).to_lowercase();
    let contains = |patterns: &[&str]| patterns.iter().any(|pattern| text.contains(pattern));
    // Specific component failures take priority over generic runtime guidance
    // appended by yt-dlp. Never echo diagnostics, paths, URLs or tokens.
    let ejs_failure = text.lines().any(|line| {
        let contains = |patterns: &[&str]| patterns.iter().any(|pattern| line.contains(pattern));
        contains(&[
            "no usable challenge solver",
            "yt-dlp-ejs is not installed",
            "yt-dlp-ejs not installed",
            "no ejs",
            "missing ejs",
            "challenge solver script distribution is missing",
            "remote component challenge solver script",
            "remote components npm package",
        ]) || (contains(&["challenge solver", "yt-dlp-ejs"])
            && contains(&[
                "not supported",
                "hash mismatch",
                "failed to load",
                "failed to read builtin",
            ]))
    });
    if ejs_failure {
        Some(ExtractionError::new(ExtractionErrorCode::EjsRequired,
            "yt-dlp's EJS challenge solver is missing, outdated or unreadable. Install/update an official yt-dlp executable (EJS included), or update the matching yt-dlp[default] Python package. The app never downloads remote components."))
    } else if contains(&[
        "no supported javascript runtime",
        "javascript runtime could not be found",
        "no javascript runtime",
        "no js runtime",
    ]) {
        Some(ExtractionError::new(ExtractionErrorCode::RuntimeRequired,
            "Install Deno >= 2.3 (recommended) or Node >= 22 and add its native executable directory to PATH, or configure MEDIA_DOWNLOADER_DENO_PATH / MEDIA_DOWNLOADER_NODE_PATH. Restart the app; pnpm is not required."))
    } else if contains(&[
        "unsupported javascript runtime",
        "javascript runtime version is not supported",
    ]) {
        Some(unsupported_runtime())
    } else if contains(&["challenge solving failed", "signature solving failed"]) {
        Some(ExtractionError::new(ExtractionErrorCode::ExtractionFailed,
            "JavaScript challenge solving failed. Update yt-dlp and its matching EJS components, check Deno >= 2.3 or Node >= 22, and retry. Remote component downloads are disabled."))
    } else {
        None
    }
}

fn invalid_url() -> ExtractionError {
    ExtractionError::new(ExtractionErrorCode::InvalidUrl, "Enter one public HTTP or HTTPS media URL, without credentials or local/private destinations.")
}

fn validate_url(input: &str) -> Result<String, ExtractionError> {
    crate::url_policy::media_url(input)
        .map(|url| url.to_string())
        .ok_or_else(invalid_url)
}
fn text(value: &Value, field: &str) -> Option<String> {
    value
        .get(field)?
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn identifier(value: &Value, field: &str) -> Option<String> {
    text(value, field).or_else(|| value.get(field)?.as_u64().map(|id| id.to_string()))
}

fn number(value: &Value, field: &str) -> Option<f64> {
    value
        .get(field)?
        .as_f64()
        .filter(|number| number.is_finite() && *number >= 0.0 && *number <= 9_007_199_254_740_991.0)
}

fn integer(value: &Value, field: &str) -> Option<u32> {
    number(value, field)
        .filter(|n| n.fract() == 0.0 && *n <= u32::MAX as f64)
        .map(|n| n as u32)
}

fn image_url(value: &Value, field: &str) -> Option<String> {
    let text = text(value, field)?;
    crate::url_policy::thumbnail_url(&text)
}

fn codec(value: &Value, field: &str) -> (Option<String>, Option<bool>) {
    match text(value, field) {
        Some(codec) if codec.eq_ignore_ascii_case("none") => (None, Some(false)),
        Some(codec) => (Some(codec), Some(true)),
        None => (None, None),
    }
}

fn normalize_format(format: &Value) -> Option<MediaFormat> {
    if format
        .get("format_id")
        .and_then(Value::as_str)
        .is_some_and(|id| id.trim() != id || id.chars().any(char::is_control))
    {
        return None;
    }
    let format_id = identifier(format, "format_id")?;
    if format.get("has_drm").and_then(Value::as_bool) == Some(true)
        || format.get("is_live").and_then(Value::as_bool) == Some(true)
        || text(format, "protocol").as_deref() == Some("mhtml")
        || text(format, "vcodec").as_deref() == Some("images")
    {
        return None;
    }
    let (audio_codec, has_audio) = codec(format, "acodec");
    let (video_codec, has_video) = codec(format, "vcodec");
    Some(MediaFormat {
        format_id,
        extension: text(format, "ext"),
        format_note: text(format, "format_note"),
        audio_codec,
        video_codec,
        has_audio,
        has_video,
        width: integer(format, "width"),
        height: integer(format, "height"),
        fps: number(format, "fps"),
        audio_bitrate: number(format, "abr"),
        video_bitrate: number(format, "vbr"),
        total_bitrate: number(format, "tbr"),
        sample_rate: integer(format, "asr"),
        file_size: number(format, "filesize"),
        file_size_approx: number(format, "filesize_approx"),
    })
}

pub(crate) fn normalize_metadata(bytes: &[u8]) -> Result<MediaInfo, ExtractionError> {
    let invalid = || {
        ExtractionError::new(
            ExtractionErrorCode::InvalidMetadata,
            "yt-dlp returned invalid media metadata. Update yt-dlp and try again.",
        )
    };
    let value: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if !value.is_object() {
        return Err(invalid());
    }
    if value.get("entries").is_some_and(|v| !v.is_null())
        || text(&value, "_type").is_some_and(|kind| kind != "video")
    {
        return Err(ExtractionError::new(ExtractionErrorCode::UnsupportedContent, "Playlists, multi-item media and unresolved URLs are not supported. Enter a single public media URL."));
    }
    if text(&value, "availability").is_some_and(|availability| {
        matches!(
            availability.as_str(),
            "private" | "premium_only" | "subscriber_only" | "needs_auth"
        )
    }) {
        return Err(ExtractionError::new(ExtractionErrorCode::AuthenticationRequired, "This media requires authentication. Choose a public media URL; login and cookies are not supported."));
    }
    let id = identifier(&value, "id").ok_or_else(invalid)?;
    let mut formats = Vec::new();
    let mut seen = HashSet::new();
    let mut kept = HashSet::new();
    let mut ambiguous_format_ids = HashSet::new();
    if let Some(raw) = value.get("formats").filter(|value| !value.is_null()) {
        for format in raw.as_array().ok_or_else(invalid)? {
            // Repeated IDs cannot safely identify a unique output stream, even
            // when one duplicate is DRM-protected or otherwise filtered out.
            if let Some(id) = identifier(format, "format_id") {
                if !seen.insert(id.clone()) {
                    ambiguous_format_ids.insert(id);
                }
            }
            if let Some(format) = normalize_format(format) {
                if kept.insert(format.format_id.clone()) {
                    formats.push(format);
                }
            }
        }
    }
    // Generic/direct media extractors may supply one format at the top level.
    if value.get("formats").is_none_or(Value::is_null) {
        if let Some(format) = normalize_format(&value) {
            formats.push(format);
        }
    }
    let thumbnail = image_url(&value, "thumbnail").or_else(|| {
        value
            .get("thumbnails")?
            .as_array()?
            .iter()
            .filter_map(|thumbnail| {
                image_url(thumbnail, "url")
                    .map(|url| (integer(thumbnail, "width").unwrap_or(0), url))
            })
            .max_by_key(|(width, _)| *width)
            .map(|(_, url)| url)
    });
    Ok(MediaInfo {
        id,
        title: text(&value, "title"),
        duration: number(&value, "duration"),
        thumbnail,
        uploader: text(&value, "uploader").or_else(|| text(&value, "channel")),
        is_live: value.get("is_live").and_then(Value::as_bool) == Some(true)
            || value.get("is_upcoming").and_then(Value::as_bool) == Some(true)
            || matches!(
                text(&value, "live_status").as_deref(),
                Some("is_live" | "is_upcoming" | "post_live")
            )
            || (formats.is_empty()
                && value
                    .get("formats")
                    .and_then(Value::as_array)
                    .is_some_and(|raw| {
                        raw.iter().any(|format| {
                            format.get("is_live").and_then(Value::as_bool) == Some(true)
                        })
                    })),
        has_drm: value.get("has_drm").and_then(Value::as_bool) == Some(true)
            || (formats.is_empty()
                && value
                    .get("formats")
                    .and_then(Value::as_array)
                    .is_some_and(|raw| {
                        raw.iter().any(|format| {
                            format.get("has_drm").and_then(Value::as_bool) == Some(true)
                        })
                    })),
        ambiguous_format_ids,
        formats,
    })
}
