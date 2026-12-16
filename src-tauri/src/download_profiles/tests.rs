use super::*;
use crate::{
    dependencies::DependencyError,
    extractor::normalize_metadata,
    process::{ProcessError, ProcessOutput},
};
use std::{path::PathBuf, sync::Mutex};

fn all() -> ProcessingSupport {
    ProcessingSupport {
        ffmpeg: true,
        ffprobe: true,
        mp3: true,
        wav: true,
    }
}
fn fixture() -> MediaInfo {
    normalize_metadata(include_bytes!("../../tests/fixtures/selection.json")).unwrap()
}
fn plan(
    media: &MediaInfo,
    profile: DownloadProfile,
    support: &ProcessingSupport,
) -> Result<DownloadIntent, PlanError> {
    prepare(media, &DownloadRequest { profile }, support)
}
fn one(format: serde_json::Value) -> MediaInfo {
    normalize_metadata(
        serde_json::json!({"id":"one", "formats":[format]})
            .to_string()
            .as_bytes(),
    )
    .unwrap()
}

#[test]
fn separate_streams_merge_in_mkv_and_progressive_fallback_keeps_its_container() {
    let media = fixture();
    let intent = plan(&media, DownloadProfile::BestVideo, &all()).unwrap();
    assert_eq!(
        intent.alternatives[0].format_ids,
        ["video-best", "audio-best"]
    );
    assert_eq!(intent.alternatives[0].processing, Processing::Merge);
    assert_eq!(intent.alternatives[0].container.as_deref(), Some("mkv"));
    assert_eq!(intent.alternatives[0].audio_codec.as_deref(), Some("opus"));
    assert_eq!(intent.alternatives[0].video_codec.as_deref(), Some("vp9"));
    assert_eq!(intent.alternatives[0].source_bytes, Some(12000.0));
    assert!(intent.alternatives[0].size_is_estimate);
    let fallback = intent.alternatives.last().unwrap();
    assert_eq!(fallback.format_ids, ["progressive"]);
    assert_eq!(fallback.container.as_deref(), Some("mp4"));
    assert_eq!(fallback.processing, Processing::Direct);
    assert!(intent
        .format_selector
        .ends_with("/best*[format_id='progressive'][acodec!=none][vcodec!=none]"));
    assert!(intent
        .format_arguments()
        .windows(2)
        .any(|pair| pair == ["--merge-output-format", "mkv"]));
    assert!(
        !intent.format_selector.contains("storyboard") && !intent.format_selector.contains("drm")
    );
}

#[test]
fn missing_processing_tools_use_a_progressive_stream_without_silently_dropping_sound() {
    for support in [
        ProcessingSupport::default(),
        ProcessingSupport {
            ffmpeg: true,
            ..Default::default()
        },
        ProcessingSupport {
            ffprobe: true,
            ..Default::default()
        },
    ] {
        let intent = plan(&fixture(), DownloadProfile::BestVideo, &support).unwrap();
        assert_eq!(intent.alternatives[0].format_ids, ["progressive"]);
        assert!(intent.alternatives[0].has_audio && intent.alternatives[0].has_video);
        assert!(!intent.requires_ffmpeg && !intent.requires_ffprobe);
        assert!(intent.notice.is_some());
        let mut separate = fixture();
        separate.formats.retain(|f| f.format_id != "progressive");
        assert_eq!(
            plan(&separate, DownloadProfile::BestVideo, &support)
                .unwrap_err()
                .code,
            PlanErrorCode::ProcessingRequired
        );
    }
}

#[test]
fn video_only_sources_are_explicitly_silent_and_cannot_become_audio() {
    let media = one(
        serde_json::json!({"format_id":"silent", "ext":"mp4", "vcodec":"h264", "acodec":"none"}),
    );
    let intent = plan(
        &media,
        DownloadProfile::BestVideo,
        &ProcessingSupport::default(),
    )
    .unwrap();
    assert!(intent.alternatives[0].has_video);
    assert!(!intent.alternatives[0].has_audio);
    assert!(intent.alternatives[0].audio_codec.is_none());
    for profile in [
        DownloadProfile::SourceAudio,
        DownloadProfile::Mp3Audio,
        DownloadProfile::WavAudio,
    ] {
        assert_eq!(
            plan(&media, profile, &all()).unwrap_err().code,
            PlanErrorCode::NoAudio
        );
    }
}

#[test]
fn source_audio_prefers_an_audio_only_original_and_extraction_requires_tools() {
    let with_tools = plan(&fixture(), DownloadProfile::SourceAudio, &all()).unwrap();
    assert!(with_tools
        .alternatives
        .iter()
        .all(|s| s.processing == Processing::Direct));
    assert!(!with_tools
        .format_arguments()
        .contains(&"--extract-audio".to_string()));
    let intent = plan(
        &fixture(),
        DownloadProfile::SourceAudio,
        &ProcessingSupport::default(),
    )
    .unwrap();
    assert_eq!(intent.alternatives[0].format_ids, ["audio-best"]);
    assert_eq!(intent.alternatives[0].container.as_deref(), Some("webm"));
    assert_eq!(intent.alternatives[0].processing, Processing::Direct);
    assert!(!intent.requires_ffmpeg);
    let media = one(
        serde_json::json!({"format_id":"av", "ext":"mp4", "acodec":"mp4a.40.2", "vcodec":"h264"}),
    );
    assert_eq!(
        plan(
            &media,
            DownloadProfile::SourceAudio,
            &ProcessingSupport::default()
        )
        .unwrap_err()
        .code,
        PlanErrorCode::ProcessingRequired
    );
    let intent = plan(&media, DownloadProfile::SourceAudio, &all()).unwrap();
    assert_eq!(intent.alternatives[0].processing, Processing::ExtractAudio);
    assert_eq!(intent.alternatives[0].container.as_deref(), Some("m4a"));
    assert!(intent.alternatives[0].has_audio && !intent.alternatives[0].has_video);
    assert!(intent.alternatives[0].video_codec.is_none());
    assert!(intent
        .format_arguments()
        .windows(2)
        .any(|pair| pair == ["--audio-format", "best"]));
}

#[test]
fn conversions_validate_both_tools_and_the_required_encoder() {
    for (profile, format) in [
        (DownloadProfile::Mp3Audio, "mp3"),
        (DownloadProfile::WavAudio, "wav"),
    ] {
        assert_eq!(
            plan(&fixture(), profile, &ProcessingSupport::default())
                .unwrap_err()
                .code,
            PlanErrorCode::ProcessingRequired
        );
        assert_eq!(
            plan(
                &fixture(),
                profile,
                &ProcessingSupport {
                    ffmpeg: true,
                    ffprobe: true,
                    ..Default::default()
                }
            )
            .unwrap_err()
            .code,
            PlanErrorCode::EncoderUnavailable
        );
        let intent = plan(&fixture(), profile, &all()).unwrap();
        assert_eq!(intent.alternatives[0].container.as_deref(), Some(format));
        assert_eq!(intent.alternatives[0].processing, Processing::ConvertAudio);
        assert!(intent
            .alternatives
            .iter()
            .all(|s| s.has_audio && !s.has_video));
        assert!(intent
            .format_arguments()
            .windows(2)
            .any(|pair| pair == ["--audio-format", format]));
    }
}

#[test]
fn unknown_codecs_and_sizes_are_preserved_only_for_direct_outputs() {
    let media = one(
        serde_json::json!({"format_id":"unknown", "ext":"strange", "acodec":"custom-audio", "vcodec":"none"}),
    );
    let direct = plan(&media, DownloadProfile::SourceAudio, &all()).unwrap();
    assert!(direct.alternatives[0].source_bytes.is_none());
    assert_eq!(direct.alternatives[0].container.as_deref(), Some("strange"));
    assert_eq!(
        plan(&media, DownloadProfile::Mp3Audio, &all())
            .unwrap_err()
            .code,
        PlanErrorCode::UnsupportedCodecs
    );
    let media = one(serde_json::json!({"format_id":"unknown"}));
    assert!(choices(&media, &all())
        .iter()
        .all(|choice| choice.error.as_ref().unwrap().code == PlanErrorCode::UnknownStreams));
}

#[test]
fn unsafe_and_ambiguous_ids_never_become_selector_grammar_or_output_flags() {
    for id in [
        "--exec=calc",
        "18/evil",
        "137+140",
        "[vcodec=none]",
        "x,18",
        "x;calc",
        "x\n",
        "x'",
        "",
        "../secret",
    ] {
        let media = one(serde_json::json!({"format_id":id, "acodec":"opus", "vcodec":"none"}));
        assert!(
            plan(&media, DownloadProfile::SourceAudio, &all()).is_err(),
            "{id}"
        );
    }
    for id in ["best", "mp4", "video.1", "dash-audio_2"] {
        let media = one(
            serde_json::json!({"format_id":id, "acodec":"opus", "vcodec":"none", "ext":"--exec=calc"}),
        );
        let intent = plan(&media, DownloadProfile::SourceAudio, &all()).unwrap();
        assert_eq!(
            intent.format_selector,
            format!("best*[format_id='{id}'][acodec!=none][vcodec=none]")
        );
        assert!(intent.alternatives[0].container.is_none());
    }
    let media = normalize_metadata(br#"{"id":"dup","formats":[{"format_id":"same","acodec":"opus","vcodec":"none"},{"format_id":"same","has_drm":true}]}"#).unwrap();
    assert_eq!(
        plan(&media, DownloadProfile::SourceAudio, &all())
            .unwrap_err()
            .code,
        PlanErrorCode::InvalidFormats
    );
}

#[test]
fn empty_drm_and_live_sources_explain_why_nothing_is_selectable() {
    for (raw, expected) in [
        (
            serde_json::json!({"id":"empty","formats":[]}),
            PlanErrorCode::NoFormats,
        ),
        (
            serde_json::json!({"id":"drm","formats":[{"format_id":"x","has_drm":true}]}),
            PlanErrorCode::DrmUnsupported,
        ),
        (
            serde_json::json!({"id":"live","is_live":true}),
            PlanErrorCode::LiveUnsupported,
        ),
        (
            serde_json::json!({"id":"upcoming","live_status":"is_upcoming"}),
            PlanErrorCode::LiveUnsupported,
        ),
        (
            serde_json::json!({"id":"processing","live_status":"post_live"}),
            PlanErrorCode::LiveUnsupported,
        ),
    ] {
        let media = normalize_metadata(raw.to_string().as_bytes()).unwrap();
        for choice in choices(&media, &all()) {
            assert!(choice.intent.is_none());
            assert_eq!(choice.error.unwrap().code, expected);
        }
    }
    let mut raw = serde_json::json!({"id":"archive","live_status":"was_live","formats":[{"format_id":"audio","acodec":"opus","vcodec":"none"}]});
    let media = normalize_metadata(raw.to_string().as_bytes()).unwrap();
    assert!(plan(&media, DownloadProfile::SourceAudio, &all()).is_ok());
    raw["has_drm"] = serde_json::json!(true);
    let media = normalize_metadata(raw.to_string().as_bytes()).unwrap();
    assert_eq!(
        plan(&media, DownloadProfile::SourceAudio, &all())
            .unwrap_err()
            .code,
        PlanErrorCode::DrmUnsupported
    );
}

#[test]
fn ordering_is_deterministic_and_fallbacks_are_bounded() {
    let mut media = fixture();
    let original =
        serde_json::to_value(plan(&media, DownloadProfile::BestVideo, &all()).unwrap()).unwrap();
    media.formats.reverse();
    assert_eq!(
        serde_json::to_value(plan(&media, DownloadProfile::BestVideo, &all()).unwrap()).unwrap(),
        original
    );
    assert!(original["alternatives"].as_array().unwrap().len() <= 9);
    let raw = serde_json::json!({"id":"many", "formats":(0..21).map(|index| {
        let (audio,video) = match index % 3 { 0 => ("opus","none"), 1 => ("none","vp9"), _ => ("opus","vp9") };
        serde_json::json!({"format_id":format!("format-{index}"),"acodec":audio,"vcodec":video,"ext":"webm","height":720})
    }).collect::<Vec<_>>()});
    let media = normalize_metadata(raw.to_string().as_bytes()).unwrap();
    assert_eq!(
        plan(&media, DownloadProfile::BestVideo, &all())
            .unwrap()
            .alternatives
            .len(),
        9
    );
    assert_eq!(
        plan(&media, DownloadProfile::Mp3Audio, &all())
            .unwrap()
            .alternatives
            .len(),
        6
    );
    assert_eq!(
        plan(&media, DownloadProfile::SourceAudio, &all())
            .unwrap()
            .alternatives
            .len(),
        3
    );
}

#[test]
fn live_format_entries_and_inconsistent_combined_audio_containers_are_not_planned() {
    let media = normalize_metadata(br#"{"id":"live-formats","formats":[{"format_id":"live","is_live":true,"acodec":"aac","vcodec":"h264"}]}"#).unwrap();
    assert_eq!(
        plan(&media, DownloadProfile::BestVideo, &all())
            .unwrap_err()
            .code,
        PlanErrorCode::LiveUnsupported
    );
    let mut raw: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../tests/fixtures/selection.json")).unwrap();
    raw["formats"][1]["is_live"] = true.into();
    raw["formats"][2]["is_live"] = true.into();
    let media = normalize_metadata(raw.to_string().as_bytes()).unwrap();
    let intent = plan(&media, DownloadProfile::BestVideo, &all()).unwrap();
    assert_eq!(intent.alternatives[0].format_ids, ["progressive"]);
    let intent = plan(&media, DownloadProfile::SourceAudio, &all()).unwrap();
    assert_eq!(intent.alternatives[0].format_ids, ["audio-low"]);
    // yt-dlp skips -x for a container already identified as audio. Do not
    // advertise audio-only output from inconsistent combined stream metadata.
    let media = one(
        serde_json::json!({"format_id":"inconsistent","ext":"m4a","acodec":"aac","vcodec":"h264"}),
    );
    for profile in [
        DownloadProfile::SourceAudio,
        DownloadProfile::Mp3Audio,
        DownloadProfile::WavAudio,
    ] {
        assert_eq!(
            plan(&media, profile, &all()).unwrap_err().code,
            PlanErrorCode::UnsupportedCodecs
        );
    }
}

#[test]
fn audio_quality_does_not_use_video_bitrate_and_direct_video_wins_quality_ties() {
    let mut raw: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../tests/fixtures/selection.json")).unwrap();
    raw["formats"] = serde_json::json!([
        {"format_id":"known-audio","ext":"mp4","acodec":"aac","vcodec":"h264","abr":128,"tbr":500,"height":1080,"fps":60},
        {"format_id":"unknown-audio","ext":"mp4","acodec":"aac","vcodec":"h264","tbr":90000,"height":1080,"fps":60}
    ]);
    let media = normalize_metadata(raw.to_string().as_bytes()).unwrap();
    let audio = plan(&media, DownloadProfile::SourceAudio, &all()).unwrap();
    assert_eq!(audio.alternatives[0].format_ids, ["known-audio"]);
    let mut media = fixture();
    for format in &mut media.formats {
        if format.has_video == Some(true) {
            format.height = Some(1080);
            format.fps = Some(60.0);
            format.total_bitrate = None;
            format.video_bitrate = None;
        }
    }
    let video = plan(&media, DownloadProfile::BestVideo, &all()).unwrap();
    assert_eq!(video.alternatives[0].processing, Processing::Direct);
    assert_eq!(video.alternatives[0].format_ids, ["progressive"]);
}

#[test]
fn requests_accept_only_profile_enums_without_selectors_flags_or_paths() {
    for json in [
        r#"{"profile":"--exec=calc"}"#,
        r#"{"profile":"best_video","formatSelector":"all"}"#,
        r#"{"profile":"source_audio","output":"C:/secret"}"#,
        r#"{"profile":"mp3_audio","flags":["--exec"]}"#,
    ] {
        assert!(serde_json::from_str::<DownloadRequest>(json).is_err());
    }
    assert!(serde_json::from_str::<DownloadRequest>(r#"{"profile":"wav_audio"}"#).is_ok());
}

struct Resolver;
impl ExecutableResolver for Resolver {
    fn resolve(&self, tool: Tool) -> Result<PathBuf, DependencyError> {
        Ok(std::env::temp_dir().join(format!("{}.exe", tool.name())))
    }
}
struct Runner {
    requests: Mutex<Vec<ProcessRequest>>,
    fail_encoders: bool,
    old_ffprobe: bool,
}
impl ProcessRunner for Runner {
    async fn run(&self, request: ProcessRequest) -> Result<ProcessOutput, ProcessError> {
        let encoders = request.args == ["-hide_banner", "-encoders"];
        let stdout = if encoders {
            b" A..... libmp3lame MP3\n A..... pcm_s16le PCM\n".to_vec()
        } else if request.program.file_name().unwrap() == "ffmpeg.exe" {
            b"ffmpeg version 8.0.1\n".to_vec()
        } else if self.old_ffprobe {
            b"ffprobe version 5.0\n".to_vec()
        } else {
            b"ffprobe version 8.0.1\n".to_vec()
        };
        self.requests.lock().unwrap().push(request);
        if encoders && self.fail_encoders {
            return Err(ProcessError::OutputLimit);
        }
        Ok(ProcessOutput {
            success: true,
            stdout,
            stderr: b"private path and secrets".to_vec(),
        })
    }
}

#[tokio::test]
async fn processing_inspection_uses_only_bounded_fixed_non_media_commands() {
    for (fail_encoders, old_ffprobe) in [(false, false), (true, false), (false, true)] {
        let runner = Runner {
            requests: Mutex::new(vec![]),
            fail_encoders,
            old_ffprobe,
        };
        let support = ProcessingSupport::detect(&runner, &Resolver).await;
        assert!(support.ffmpeg);
        assert_eq!(support.ffprobe, !old_ffprobe);
        assert_eq!(support.mp3, !fail_encoders);
        assert_eq!(support.wav, !fail_encoders);
        for request in runner.requests.lock().unwrap().iter() {
            assert!(request.args == ["-version"] || request.args == ["-hide_banner", "-encoders"]);
            assert_eq!(request.timeout, Duration::from_secs(5));
            assert!(request.stdout_limit <= 64 * 1024 && request.stderr_limit <= 16 * 1024);
        }
    }
    assert!(!has_encoder(
        "V..... libmp3lame fake\nlibmp3lame",
        "libmp3lame"
    ));
}

#[test]
fn preview_and_choices_match_the_shared_frontend_fixture() {
    let media = normalize_metadata(include_bytes!("../../tests/fixtures/media.json")).unwrap();
    let actual = serde_json::to_value(crate::MediaPreviewInfo::new(media, &all())).unwrap();
    let expected: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../tests/fixtures/media-preview.json")).unwrap();
    assert_eq!(actual, expected);
}

#[tokio::test]
#[ignore = "manual offline selector parser check requiring installed yt-dlp; simulation only"]
async fn installed_yt_dlp_accepts_generated_selectors_and_progressive_fallback_without_downloading()
{
    let resolver = crate::dependencies::LocalExecutables::from_environment();
    let program = resolver
        .resolve(Tool::YtDlp)
        .expect("install yt-dlp before running the parser check");
    let path = std::env::temp_dir().join(format!(
        "media-downloader-selection-{}.json",
        std::process::id()
    ));
    let mut info: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../tests/fixtures/selection.json")).unwrap();
    info["title"] = "Offline selection fixture".into();
    info["extractor"] = "generic".into();
    info["extractor_key"] = "Generic".into();
    info["webpage_url"] = "https://media.example.org/fixture".into();
    for format in info["formats"].as_array_mut().unwrap() {
        format["url"] = format!(
            "https://media.example.org/{}",
            format["format_id"].as_str().unwrap()
        )
        .into();
    }
    let media = fixture();
    for (profile, fallback) in [
        (DownloadProfile::BestVideo, false),
        (DownloadProfile::SourceAudio, false),
        (DownloadProfile::Mp3Audio, false),
        (DownloadProfile::WavAudio, false),
        (DownloadProfile::BestVideo, true),
    ] {
        let intent = plan(&media, profile, &all()).unwrap();
        let mut input = info.clone();
        if fallback {
            input["formats"]
                .as_array_mut()
                .unwrap()
                .retain(|f| f["format_id"] != "video-best");
        }
        std::fs::write(&path, serde_json::to_vec(&input).unwrap()).unwrap();
        let mut args: Vec<String> = [
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-js-runtimes",
            "--no-remote-components",
            "--simulate",
            "--skip-download",
            "--no-check-formats",
            "--dump-single-json",
            "--load-info-json",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        args.push(path.to_string_lossy().into_owned());
        args.extend(intent.format_arguments());
        let output = crate::process::TokioProcessRunner
            .run(ProcessRequest {
                program: program.clone(),
                args,
                timeout: Duration::from_secs(10),
                stdout_limit: 1024 * 1024,
                stderr_limit: 64 * 1024,
            })
            .await
            .unwrap();
        assert!(
            output.success,
            "yt-dlp rejected a generated selector for {profile:?}"
        );
        let selected: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        if profile == DownloadProfile::BestVideo && !fallback {
            let ids: Vec<_> = selected["requested_formats"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f["format_id"].as_str().unwrap())
                .collect();
            assert_eq!(ids, ["video-best", "audio-best"]);
        } else {
            assert_eq!(
                selected["format_id"],
                if fallback {
                    "progressive"
                } else {
                    "audio-best"
                }
            );
            if fallback {
                assert_eq!(selected["ext"], "mp4");
            }
        }
    }
    std::fs::remove_file(path).unwrap();
}
