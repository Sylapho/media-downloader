//! Pure output planning: no paths, process execution or frontend-provided flags.
use crate::{
    dependencies::{check_tool, ExecutableResolver, Tool},
    extractor::{MediaFormat, MediaInfo},
    process::{ProcessRequest, ProcessRunner},
};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::HashSet, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DownloadProfile {
    BestVideo,
    SourceAudio,
    Mp3Audio,
    WavAudio,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DownloadRequest {
    pub profile: DownloadProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Processing {
    Direct,
    Merge,
    ExtractAudio,
    ConvertAudio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AudioOutput {
    Source,
    Mp3,
    Wav,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FormatSelection {
    pub format_ids: Vec<String>,
    pub processing: Processing,
    pub container: Option<String>,
    pub has_audio: bool,
    pub has_video: bool,
    pub audio_codec: Option<String>,
    pub video_codec: Option<String>,
    pub height: Option<u32>,
    /// Exact/estimated SOURCE bytes, never a promise of converted output size.
    pub source_bytes: Option<f64>,
    pub size_is_estimate: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DownloadIntent {
    pub profile: DownloadProfile,
    pub format_selector: String,
    pub alternatives: Vec<FormatSelection>,
    pub audio_output: Option<AudioOutput>,
    pub requires_ffmpeg: bool,
    pub requires_ffprobe: bool,
    pub notice: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PlanErrorCode {
    NoFormats,
    LiveUnsupported,
    DrmUnsupported,
    InvalidFormats,
    UnknownStreams,
    NoVideo,
    NoAudio,
    ProcessingRequired,
    UnsupportedCodecs,
    EncoderUnavailable,
}

#[derive(Debug, Serialize)]
pub(crate) struct PlanError {
    pub code: PlanErrorCode,
    pub message: String,
}

fn error(code: PlanErrorCode) -> PlanError {
    use PlanErrorCode::*;
    let message = match code {
        NoFormats => "No source formats are available for this media.",
        LiveUnsupported => "Live, upcoming and still-processing broadcasts are not supported. Retry when a recording is available.",
        DrmUnsupported => "DRM-protected media is not supported.",
        InvalidFormats => "Source identifiers are unsafe or ambiguous. Analyze the media again or choose another source.",
        UnknownStreams => "Stream information is incomplete. Audio or video cannot be confirmed for a safe output choice.",
        NoVideo => "No confirmed video stream is available. Choose an audio output instead.",
        NoAudio => "No confirmed audio stream is available. Video-only media cannot produce audio.",
        ProcessingRequired => "This output needs supported FFmpeg and ffprobe. Check both tools in Settings and analyze again. Direct source outputs remain usable.",
        UnsupportedCodecs => "The source container or codec is unknown or unsupported for this processing profile. Choose a direct source output instead.",
        EncoderUnavailable => "The required audio encoder could not be verified in FFmpeg. Install a suitable FFmpeg build and analyze again.",
    };
    PlanError {
        code,
        message: message.into(),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DownloadChoice {
    pub profile: DownloadProfile,
    pub label: &'static str,
    pub intent: Option<DownloadIntent>,
    pub error: Option<PlanError>,
}

#[derive(Default)]
pub(crate) struct ProcessingSupport {
    pub ffmpeg: bool,
    pub ffprobe: bool,
    pub mp3: bool,
    pub wav: bool,
}

impl ProcessingSupport {
    fn ready(&self) -> bool {
        self.ffmpeg && self.ffprobe
    }

    pub async fn detect(runner: &impl ProcessRunner, resolver: &impl ExecutableResolver) -> Self {
        // Only fixed inspection commands. Encoders and version probes share a
        // five-second budget and never consume media input or write files.
        let result = tokio::time::timeout(Duration::from_secs(5), async {
            let encoders = async {
                let program = resolver.resolve(Tool::Ffmpeg).ok()?;
                let output = runner
                    .run(ProcessRequest {
                        program,
                        args: vec!["-hide_banner".into(), "-encoders".into()],
                        timeout: Duration::from_secs(5),
                        stdout_limit: 64 * 1024,
                        stderr_limit: 16 * 1024,
                    })
                    .await
                    .ok()?;
                output.success.then_some(output.stdout)
            };
            let (ffmpeg, ffprobe, encoders) = tokio::join!(
                check_tool(Tool::Ffmpeg, runner, resolver),
                check_tool(Tool::Ffprobe, runner, resolver),
                encoders
            );
            let encoders = encoders
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .unwrap_or_default();
            Self {
                ffmpeg: ffmpeg.available,
                ffprobe: ffprobe.available,
                mp3: has_encoder(&encoders, "libmp3lame"),
                wav: has_encoder(&encoders, "pcm_s16le"),
            }
        })
        .await;
        result.unwrap_or_default()
    }
}

fn has_encoder(output: &str, encoder: &str) -> bool {
    output.lines().any(|line| {
        let mut words = line.split_whitespace();
        words
            .next()
            .is_some_and(|flags| flags.len() == 6 && flags.starts_with('A'))
            && words.next() == Some(encoder)
    })
}

pub(crate) fn choices(media: &MediaInfo, support: &ProcessingSupport) -> Vec<DownloadChoice> {
    use DownloadProfile::*;
    [
        (BestVideo, "Original video — best available"),
        (SourceAudio, "Source audio — original codec"),
        (Mp3Audio, "MP3 audio"),
        (WavAudio, "WAV audio"),
    ]
    .into_iter()
    .map(
        |(profile, label)| match prepare(media, &DownloadRequest { profile }, support) {
            Ok(intent) => DownloadChoice {
                profile,
                label,
                intent: Some(intent),
                error: None,
            },
            Err(error) => DownloadChoice {
                profile,
                label,
                intent: None,
                error: Some(error),
            },
        },
    )
    .collect()
}

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn source_container(format: &MediaFormat) -> Option<String> {
    format
        .extension
        .as_ref()
        .filter(|ext| {
            !ext.is_empty() && ext.len() <= 12 && ext.bytes().all(|b| b.is_ascii_alphanumeric())
        })
        .map(|ext| ext.to_ascii_lowercase())
}

fn audio_container(codec: Option<&str>) -> Option<&'static str> {
    let codec = codec?.to_ascii_lowercase();
    if codec == "aac" || codec.starts_with("mp4a.40.") || codec == "alac" {
        Some("m4a")
    } else if codec == "opus" {
        Some("opus")
    } else if codec == "vorbis" {
        Some("ogg")
    } else if codec == "mp3" || codec.starts_with("mp3.") {
        Some("mp3")
    } else if codec == "flac" {
        Some("flac")
    } else {
        None
    }
}

fn mergeable_video(format: &MediaFormat) -> bool {
    format.video_codec.as_ref().is_some_and(|codec| {
        let codec = codec.to_ascii_lowercase();
        matches!(
            codec.as_str(),
            "h264" | "h265" | "hevc" | "vp8" | "vp9" | "av1"
        ) || ["avc1.", "avc3.", "hev1.", "hvc1.", "vp09.", "av01."]
            .iter()
            .any(|prefix| codec.starts_with(prefix))
    })
}

fn extractable_video_container(format: &MediaFormat) -> bool {
    matches!(
        source_container(format).as_deref(),
        Some(
            "mp4" | "webm" | "mkv" | "mov" | "avi" | "flv" | "ts" | "m2ts" | "mpeg" | "mpg" | "3gp"
        )
    )
}

fn metric(value: Option<f64>) -> f64 {
    value.filter(|n| n.is_finite() && *n >= 0.0).unwrap_or(0.0)
}
fn video_quality(a: &MediaFormat, b: &MediaFormat) -> Ordering {
    a.height
        .unwrap_or(0)
        .cmp(&b.height.unwrap_or(0))
        .then_with(|| metric(a.fps).total_cmp(&metric(b.fps)))
        .then_with(|| {
            metric(a.video_bitrate.or(a.total_bitrate))
                .total_cmp(&metric(b.video_bitrate.or(b.total_bitrate)))
        })
}
fn compare_video(a: &MediaFormat, b: &MediaFormat) -> Ordering {
    video_quality(a, b).then_with(|| a.format_id.cmp(&b.format_id))
}
fn compare_audio(a: &MediaFormat, b: &MediaFormat) -> Ordering {
    let bitrate = |f: &MediaFormat| {
        f.audio_bitrate.or_else(|| {
            if f.has_video == Some(false) {
                f.total_bitrate
            } else {
                None
            }
        })
    };
    metric(bitrate(a))
        .total_cmp(&metric(bitrate(b)))
        .then(a.sample_rate.unwrap_or(0).cmp(&b.sample_rate.unwrap_or(0)))
        .then_with(|| a.format_id.cmp(&b.format_id))
}

fn selection(
    video: Option<&MediaFormat>,
    audio: Option<&MediaFormat>,
    processing: Processing,
    container: Option<String>,
) -> FormatSelection {
    let sources: Vec<_> = video.into_iter().chain(audio).collect();
    let known_sizes: Option<Vec<_>> = sources
        .iter()
        .map(|f| {
            f.file_size
                .or(f.file_size_approx)
                .filter(|n| n.is_finite() && *n >= 0.0)
        })
        .collect();
    let source_bytes = known_sizes
        .map(|sizes| sizes.iter().sum::<f64>())
        .filter(|n| *n <= 9_007_199_254_740_991.0);
    let audio_source = audio.or_else(|| video.filter(|v| v.has_audio == Some(true)));
    FormatSelection {
        format_ids: sources.iter().map(|f| f.format_id.clone()).collect(),
        processing,
        container,
        has_audio: audio_source.is_some(),
        has_video: video.is_some() && matches!(processing, Processing::Direct | Processing::Merge),
        audio_codec: audio_source.and_then(|f| f.audio_codec.clone()),
        video_codec: video
            .and_then(|f| f.video_codec.clone())
            .filter(|_| matches!(processing, Processing::Direct | Processing::Merge)),
        height: video
            .and_then(|f| f.height)
            .filter(|_| matches!(processing, Processing::Direct | Processing::Merge)),
        source_bytes,
        size_is_estimate: source_bytes.is_some() && sources.iter().any(|f| f.file_size.is_none()),
    }
}

impl DownloadIntent {
    /// Fixed profile arguments for the Rust executor. Never spawn from a web plan.
    /// The executor must re-extract/re-plan and resolve verified tool paths;
    /// these options do not constitute a complete or authorized download command.
    pub fn format_arguments(&self) -> Vec<String> {
        let mut args = vec![
            "--format".into(),
            self.format_selector.clone(),
            "--no-audio-multistreams".into(),
            "--no-video-multistreams".into(),
        ];
        if self
            .alternatives
            .iter()
            .any(|s| s.processing == Processing::Merge)
        {
            args.extend(["--merge-output-format".into(), "mkv".into()]);
        }
        if self.alternatives.iter().any(|s| {
            matches!(
                s.processing,
                Processing::ExtractAudio | Processing::ConvertAudio
            )
        }) {
            args.push("--extract-audio".into());
            args.extend([
                "--audio-format".into(),
                match self.audio_output {
                    Some(AudioOutput::Mp3) => "mp3",
                    Some(AudioOutput::Wav) => "wav",
                    _ => "best",
                }
                .into(),
            ]);
        }
        args
    }
}

pub(crate) fn prepare(
    media: &MediaInfo,
    request: &DownloadRequest,
    support: &ProcessingSupport,
) -> Result<DownloadIntent, PlanError> {
    use DownloadProfile::*;
    use PlanErrorCode::*;
    if media.is_live {
        return Err(error(LiveUnsupported));
    }
    if media.has_drm {
        return Err(error(DrmUnsupported));
    }
    if media.formats.is_empty() {
        return Err(error(NoFormats));
    }
    if media.formats.len() > 2048 {
        return Err(error(InvalidFormats));
    }
    let mut seen = HashSet::new();
    let mut duplicates = media.ambiguous_format_ids.clone();
    for format in &media.formats {
        if !seen.insert(&format.format_id) {
            duplicates.insert(format.format_id.clone());
        }
    }
    let formats: Vec<_> = media
        .formats
        .iter()
        .filter(|f| safe_id(&f.format_id) && !duplicates.contains(&f.format_id))
        .collect();
    if formats.is_empty() {
        return Err(error(InvalidFormats));
    }
    let mut videos: Vec<_> = formats
        .iter()
        .copied()
        .filter(|f| f.has_video == Some(true) && f.has_audio == Some(false))
        .collect();
    let mut audio: Vec<_> = formats
        .iter()
        .copied()
        .filter(|f| f.has_audio == Some(true) && f.has_video == Some(false))
        .collect();
    let mut combined: Vec<_> = formats
        .iter()
        .copied()
        .filter(|f| f.has_audio == Some(true) && f.has_video == Some(true))
        .collect();
    videos.sort_by(|a, b| compare_video(b, a));
    audio.sort_by(|a, b| compare_audio(b, a));
    combined.sort_by(|a, b| compare_video(b, a));
    let unknown = formats
        .iter()
        .any(|f| f.has_audio.is_none() || f.has_video.is_none());
    let mut alternatives = Vec::new();
    let mut notice = None;
    match request.profile {
        BestVideo => {
            let mut candidates: Vec<_> = combined
                .iter()
                .take(3)
                .map(|f| {
                    (
                        *f,
                        selection(Some(f), None, Processing::Direct, source_container(f)),
                    )
                })
                .collect();
            if support.ready() {
                for video in videos.iter().filter(|f| mergeable_video(f)).take(3) {
                    for audio in audio
                        .iter()
                        .filter(|f| audio_container(f.audio_codec.as_deref()).is_some())
                        .take(2)
                    {
                        candidates.push((
                            *video,
                            selection(
                                Some(video),
                                Some(audio),
                                Processing::Merge,
                                Some("mkv".into()),
                            ),
                        ));
                    }
                }
            }
            // Never silently throw away available audio to work around missing tools.
            if audio.is_empty() && combined.is_empty() {
                candidates.extend(videos.iter().take(3).map(|f| {
                    (
                        *f,
                        selection(Some(f), None, Processing::Direct, source_container(f)),
                    )
                }));
            }
            candidates.sort_by(|(a, sa), (b, sb)| {
                video_quality(b, a)
                    .then_with(|| {
                        (sa.processing != Processing::Direct)
                            .cmp(&(sb.processing != Processing::Direct))
                    })
                    .then_with(|| a.format_id.cmp(&b.format_id))
            });
            alternatives = candidates.into_iter().map(|(_, s)| s).collect();
            if alternatives.is_empty() {
                return Err(error(if videos.is_empty() && combined.is_empty() {
                    if unknown {
                        UnknownStreams
                    } else {
                        NoVideo
                    }
                } else if !support.ready() {
                    ProcessingRequired
                } else {
                    UnsupportedCodecs
                }));
            }
            if !videos.is_empty()
                && !audio.is_empty()
                && !alternatives
                    .iter()
                    .any(|s| s.processing == Processing::Merge)
            {
                notice = Some("Separate streams cannot be merged with the current tools/codecs. Using a combined source; its quality may be lower.".into());
            }
        }
        SourceAudio | Mp3Audio | WavAudio => {
            if audio.is_empty() && combined.is_empty() {
                return Err(error(if unknown { UnknownStreams } else { NoAudio }));
            }
            let converting = request.profile != SourceAudio;
            if converting && !support.ready() {
                return Err(error(ProcessingRequired));
            }
            if converting
                && !(if request.profile == Mp3Audio {
                    support.mp3
                } else {
                    support.wav
                })
            {
                return Err(error(EncoderUnavailable));
            }
            for source in audio.iter().take(3) {
                if converting && audio_container(source.audio_codec.as_deref()).is_none() {
                    continue;
                }
                let container = if converting {
                    Some(
                        if request.profile == Mp3Audio {
                            "mp3"
                        } else {
                            "wav"
                        }
                        .into(),
                    )
                } else {
                    source_container(source)
                };
                alternatives.push(selection(
                    None,
                    Some(source),
                    if converting {
                        Processing::ConvertAudio
                    } else {
                        Processing::Direct
                    },
                    container,
                ));
            }
            // Extraction flags apply to the whole selector. Keep direct source
            // audio free of -x, even when combined fallback streams exist.
            if support.ready() && (converting || alternatives.is_empty()) {
                let mut combined_audio = combined.clone();
                combined_audio.sort_by(|a, b| compare_audio(b, a));
                for source in combined_audio
                    .into_iter()
                    .filter(|f| {
                        audio_container(f.audio_codec.as_deref()).is_some()
                            && extractable_video_container(f)
                    })
                    .take(3)
                {
                    let container = if converting {
                        if request.profile == Mp3Audio {
                            "mp3"
                        } else {
                            "wav"
                        }
                    } else {
                        audio_container(source.audio_codec.as_deref()).unwrap()
                    };
                    let mut candidate = selection(
                        Some(source),
                        None,
                        if converting {
                            Processing::ConvertAudio
                        } else {
                            Processing::ExtractAudio
                        },
                        Some(container.into()),
                    );
                    // The source has video; the selected audio output does not.
                    candidate.video_codec = None;
                    candidate.height = None;
                    alternatives.push(candidate);
                }
            }
            if alternatives.is_empty() {
                return Err(error(if !support.ready() {
                    ProcessingRequired
                } else {
                    UnsupportedCodecs
                }));
            }
        }
    }
    for alternative in &mut alternatives {
        if alternative.processing == Processing::ConvertAudio {
            alternative.audio_codec = Some(
                if request.profile == Mp3Audio {
                    "mp3"
                } else {
                    "pcm"
                }
                .into(),
            );
        }
    }
    let format_selector = alternatives
        .iter()
        .map(|s| {
            s.format_ids
                .iter()
                .enumerate()
                .map(|(index, id)| {
                    // Filter by identity AND verified stream kind. A format ID such as
                    // "best" or "mp4" is never interpreted as a selector keyword.
                    let (audio, video) = if s.processing == Processing::Merge {
                        if index == 0 {
                            (false, true)
                        } else {
                            (true, false)
                        }
                    } else if matches!(
                        s.processing,
                        Processing::ConvertAudio | Processing::ExtractAudio
                    ) {
                        let f = formats.iter().find(|f| f.format_id == *id).unwrap();
                        (true, f.has_video == Some(true))
                    } else {
                        (s.has_audio, s.has_video)
                    };
                    format!(
                        "best*[format_id='{id}'][acodec{}none][vcodec{}none]",
                        if audio { "!=" } else { "=" },
                        if video { "!=" } else { "=" }
                    )
                })
                .collect::<Vec<_>>()
                .join("+")
        })
        .collect::<Vec<_>>()
        .join("/");
    let processing = alternatives
        .iter()
        .any(|s| s.processing != Processing::Direct);
    Ok(DownloadIntent {
        profile: request.profile,
        format_selector,
        alternatives,
        audio_output: match request.profile {
            BestVideo => None,
            SourceAudio => Some(AudioOutput::Source),
            Mp3Audio => Some(AudioOutput::Mp3),
            WavAudio => Some(AudioOutput::Wav),
        },
        requires_ffmpeg: processing,
        requires_ffprobe: processing,
        notice,
    })
}

#[cfg(test)]
mod tests;
