/**
 * English interface strings. This dictionary defines the message keys;
 * `fr.ts` must provide every key (enforced by its type).
 * Placeholders use `{name}` and are filled by `t()`.
 */
export const en = {
  "app.title": "Media Downloader",
  "app.description": "Your desktop workspace for media downloads.",
  "app.skip": "Skip to content",
  "app.footer": "Desktop workspace",
  "app.version": "v0.1.0 · Early access",
  "app.badge": "Early access",
  "app.eyebrow": "Your workspace",

  "nav.label": "Main navigation",
  "nav.new": "New media",
  "nav.downloads": "Downloads",
  "nav.settings": "Settings",

  "view.new.title": "Add your next media",
  "view.new.subtitle":
    "A link is the starting point. Keep everything in one place.",
  "view.downloads.title": "Downloads",
  "view.downloads.subtitle": "Your downloads will appear here.",
  "view.settings.title": "Settings",
  "view.settings.subtitle":
    "Choose a download folder and check your local tools.",

  "url.heading": "Media URL",
  "url.label": "Public media URL",
  "url.analyzing": "Analyzing…",
  "url.submit": "Preview media",
  "url.help":
    "Public media only. Analysis fetches metadata; it does not start a download.",

  "home.downloads.heading": "Downloads",
  "home.downloads.none": "Queued and recent downloads",
  "home.downloads.summary": "{active} in progress · {total} in this session",
  "home.downloads.view": "View downloads",
  "home.download.starting": "Starting…",
  "home.download.start": "Download selected output",
  "home.download.destination": "Uses the destination saved in Settings.",

  "queue.heading": "Your queue is clear",
  "queue.body":
    "Preview a public media URL, choose an output and start a download. Queued and recent downloads appear here.",
  "queue.back": "Back to new media",
  "queue.list": "Download list",
  "queue.slots": "{running} of {limit} running · {queued} waiting",

  "settings.language.heading": "Language",
  "settings.language.description":
    "Interface language. Defaults to your system language.",
  "settings.language.label": "Interface language",

  "preview.heading": "Media preview",
  "preview.state.analyzing": "Analyzing…",
  "preview.state.ready": "Metadata ready",
  "preview.state.error": "Needs attention",
  "preview.state.waiting": "Waiting for a link",
  "preview.pending.changed": "URL changed during analysis",
  "preview.pending.title": "Analyzing media…",
  "preview.pending.changedBody":
    "Wait for the current check to finish, then analyze the new URL. The previous result will be ignored.",
  "preview.pending.body":
    "Fetching metadata only. You can keep editing the URL or browse the workspace. This can take up to 30 seconds.",
  "preview.openSettings": "Open settings",
  "preview.empty.title": "Your media starts here",
  "preview.empty.body":
    "Paste a public media URL above and select Preview media to see its metadata and source formats.",

  "media.thumbnailAlt": "Thumbnail for {title}",
  "media.thisMedia": "this media",
  "media.thumbnailUnavailable": "Thumbnail unavailable",
  "media.untitled": "Untitled media",
  "media.uploader": "Uploader",
  "media.uploaderUnknown": "Uploader unknown",
  "media.duration": "Duration",
  "media.durationUnknown": "Duration unknown",
  "media.formats.heading": "Available source formats",
  "media.formats.help":
    "Containers and streams reported by yt-dlp. Sizes describe source streams, not the converted output.",
  "media.formats.none": "No format information is available for this media.",
  "media.formats.colFormat": "Format / container",
  "media.formats.colStreams": "Streams",
  "media.formats.colDetails": "Details",
  "media.formats.containerUnknown": "Container unknown",
  "media.formats.audio": "Audio",
  "media.formats.video": "Video",
  "media.formats.none.codec": "None",
  "media.formats.unknown.codec": "Unknown",

  "stream.audioVideo": "Audio + video",
  "stream.audioOnly": "Audio only",
  "stream.videoOnly": "Video only",
  "stream.audioVideoUnknown": "Audio · video unknown",
  "stream.videoAudioUnknown": "Video · audio unknown",
  "stream.none": "No audio/video streams",
  "stream.videoUnknownNoAudio": "Video unknown · no audio",
  "stream.audioUnknownNoVideo": "Audio unknown · no video",
  "stream.unknown": "Streams unknown",
  "format.audioBitrate": "Audio {value} kbps",
  "format.videoBitrate": "Video {value} kbps",
  "format.qualityUnknown": "Quality unknown",
  "format.sizeUnknown": "Size unknown",
  "format.units": "B|KiB|MiB|GiB",

  "output.legend": "Output choices",
  "output.help":
    "Select a planned output. Nothing is downloaded or converted yet.",
  "output.unavailable": "Output choices unavailable. Analyze the media again.",
  "output.choiceUnavailable": "This output is unavailable.",
  "output.selected": "Selected output: {summary}",
  "output.alternatives":
    "If the first source formats are no longer listed, these alternatives are tried in order:",
  "output.sizeNote":
    "Output size is unknown until processing finishes. Source size estimates are shown in the format table.",
  "profile.best_video": "Original video — best available",
  "profile.source_audio": "Source audio — original codec",
  "profile.mp3_audio": "MP3 audio",
  "profile.wav_audio": "WAV audio",
  "summary.videoAudio": "Video + audio",
  "summary.videoOnly": "Video only — no sound",
  "summary.audioOnly": "Audio only",
  "summary.containerUnknown": "Source container unknown",
  "processing.direct":
    "Direct source: original container and codecs. No conversion.",
  "processing.merge":
    "FFmpeg merge into MKV: original video and audio codecs, without re-encoding.",
  "processing.extract":
    "FFmpeg audio extraction: video removed, original audio codec retained.",
  "processing.mp3":
    "FFmpeg MP3 output. Re-encoding is lossy; an existing MP3 source may be reused.",
  "processing.wav":
    "FFmpeg WAV output. Decoding lossy audio does not restore lost detail; the file can be much larger.",

  "download.heading": "Latest download",
  "download.phase.preparing": "Preparing download",
  "download.phase.queued": "Waiting in queue",
  "download.phase.downloading": "Downloading",
  "download.phase.post_processing": "Processing output",
  "download.phase.completed": "Download completed",
  "download.phase.failed": "Download failed",
  "download.phase.cancelled": "Download cancelled",
  "download.cancelled":
    "The download was stopped. No file was published and existing files were left untouched.",
  "download.cancel": "Cancel download",
  "download.cancelling": "Cancelling…",
  "download.progress.label": "Download progress",
  "download.progress.waiting": "Waiting for transfer data…",
  "download.progress.ofTotal": "{done} of {total} ({percent})",
  "download.progress.ofEstimate": "{done} of about {total}",
  "download.progress.unknownTotal": "{done} received, total size unknown",
  "download.progress.speed": "{value}/s",
  "download.progress.eta": "about {value} left",
  "download.progress.stream": "Stream {current} of {total}",
  "download.preparing":
    "Rechecking the media, output choice and saved destination.",
  "download.queued": "Starts automatically when a download slot is free.",
  "download.postProcessing":
    "Waiting for processing and safe file publication to finish.",
  "download.failed":
    "The download failed. Check your destination and tools, then try again.",
  "download.note":
    "Up to {limit} downloads run at once; the others wait in order. This session keeps recent downloads; closing the app stops unfinished work.",
  "download.openSettings": "Open settings",
  "download.retry": "Retry",
  "download.retrying": "Retrying…",
  "download.error.refresh":
    "Could not refresh the download queue. Check the desktop connection; updates resume automatically.",
  "download.error.cancel":
    "Could not cancel the download. Check its status and try again.",
  "download.error.start":
    "Could not start the download. Check the media selection, destination and tools in Settings, then try again.",
  "download.error.busy":
    "The download queue is full. Wait for a download to finish or cancel one, then try again.",
  "download.error.retry":
    "Could not retry the download. Check that it is still listed, then try again.",
  "download.error.connect":
    "Could not load the download queue. Open Downloads again or restart the app.",

  "destination.heading": "Download destination",
  "destination.help":
    "Downloads is the default folder. Choose another folder to remember it for future downloads.",
  "destination.none": "No destination folder found",
  "destination.default": "Default Downloads folder",
  "destination.saved": "Saved destination",
  "destination.ready": "Ready to use",
  "destination.free": "{amount} GiB available",
  "destination.checking": "Checking destination…",
  "destination.choose": "Choose folder",
  "destination.check": "Check destination",
  "destination.reset": "Use Downloads",
  "destination.note":
    "Free space is checked again before writing. Media size estimates can be incomplete. A missing saved folder must be restored or changed. Choosing a folder does not start a download.",
  "destination.error.fallback":
    "Could not check the destination. Open the desktop app and try again.",

  "deps.heading": "Media dependencies",
  "deps.checking": "Checking dependencies…",
  "deps.checkAgain": "Check again",
  "deps.requirements":
    "Required: yt-dlp ≥ 2024.01.01, FFmpeg and ffprobe ≥ 6.0 (numbered releases). JavaScript platforms such as YouTube also need EJS and one runtime: Deno ≥ 2.3 (preferred) or Node ≥ 22. An unavailable alternative does not block analysis.",
  "deps.checkingTools": "Checking local tools…",
  "deps.caption": "Local tool availability",
  "deps.colTool": "Tool",
  "deps.colStatus": "Status",
  "deps.colVersion": "Version",
  "deps.available": "Available",
  "deps.unavailable": "Unavailable",
  "deps.notDetected": "Not detected",
  "deps.installFallback": "Install the tool and check again.",
  "deps.install.before": "Install",
  "deps.install.and": "and a",
  "deps.install.ffmpeg": "FFmpeg package",
  "deps.install.after":
    "containing both ffmpeg and ffprobe. On Windows, add their executable folders to PATH and restart the app, or configure absolute paths as described in the README. Nothing is downloaded automatically. For JavaScript media, install Deno or Node and the matching EJS solver; official yt-dlp executables include EJS. pnpm is only a development tool.",
  "deps.helpError":
    "Could not open the setup guide. See the README for installation instructions.",
  "deps.empty": "No tool information returned. Select Check again to retry.",
  "deps.error":
    "Could not check dependencies. Open the desktop app and try again.",

  "previewError.invalid_url.title": "Check the media URL",
  "previewError.invalid_url.message":
    "Enter one public HTTP or HTTPS media URL without credentials or local/private addresses.",
  "previewError.missing_yt_dlp.title": "yt-dlp is missing",
  "previewError.missing_yt_dlp.message":
    "Install a current yt-dlp release, then open Settings to check its availability and try again.",
  "previewError.invalid_configuration.title": "Check your yt-dlp setup",
  "previewError.invalid_configuration.message":
    "Open Settings and check the configured executable path. It must point to a native yt-dlp executable.",
  "previewError.permission_denied.title": "yt-dlp cannot run",
  "previewError.permission_denied.message":
    "Check executable permissions and your yt-dlp setup in Settings, then try again.",
  "previewError.timeout.title": "Analysis timed out",
  "previewError.timeout.message":
    "The metadata request took too long. Check your connection and try again, or choose another public media URL.",
  "previewError.output_limit.title": "Too much metadata returned",
  "previewError.output_limit.message":
    "Choose a single media URL and update yt-dlp before trying again.",
  "previewError.unsupported_content.title": "Media unavailable",
  "previewError.unsupported_content.message":
    "This media or URL is unsupported or unavailable. Check the link and choose a public single media item.",
  "previewError.authentication_required.title": "This media requires access",
  "previewError.authentication_required.message":
    "Choose a public media URL. Login, cookies and private media are not supported.",
  "previewError.runtime_required.title": "JavaScript runtime required",
  "previewError.runtime_required.message":
    "Install Deno ≥ 2.3 (recommended) or Node ≥ 22, add its executable directory to PATH, and restart the app. You can also configure an absolute runtime path; see the README. pnpm is not required.",
  "previewError.runtime_unsupported.title":
    "JavaScript runtime unavailable or unsupported",
  "previewError.runtime_unsupported.message":
    "Install a stable Deno ≥ 2.3 or Node ≥ 22. Check executable permissions and PATH in Settings, then restart the app and retry.",
  "previewError.runtime_invalid_configuration.title":
    "Check your JavaScript runtime setup",
  "previewError.runtime_invalid_configuration.message":
    "Fix MEDIA_DOWNLOADER_DENO_PATH or MEDIA_DOWNLOADER_NODE_PATH: use an absolute native executable file path, without quotes or shell scripts. Check file access or remove the override, then restart the app.",
  "previewError.ejs_required.title": "EJS challenge solver required",
  "previewError.ejs_required.message":
    "Install or update the official yt-dlp executable (EJS included), or update the matching yt-dlp[default] Python package. EJS is separate from Deno/Node. No remote components are downloaded; see the README.",
  "previewError.network_error.title": "Could not reach the media",
  "previewError.network_error.message":
    "Check your connection and try again. The media site may be temporarily unavailable.",
  "previewError.extraction_failed.title": "Could not analyze this media",
  "previewError.extraction_failed.message":
    "Check that the link is public and supported, update yt-dlp, and try again.",
  "previewError.invalid_metadata.title": "Unexpected media metadata",
  "previewError.invalid_metadata.message":
    "The tool returned an unreadable response. Update yt-dlp and try again.",
  "previewError.ipc_unavailable.title": "Desktop connection unavailable",
  "previewError.ipc_unavailable.message":
    "Could not contact the desktop backend. Open the Tauri desktop app and try again.",
} as const;

export type MessageKey = keyof typeof en;
