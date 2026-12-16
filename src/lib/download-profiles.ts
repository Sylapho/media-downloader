export type DownloadProfile =
  "best_video" | "source_audio" | "mp3_audio" | "wav_audio";
/** An output choice supplies a profile, never flags, selectors or paths. */
export interface DownloadRequest {
  profile: DownloadProfile;
}
export type Processing = "direct" | "merge" | "extract_audio" | "convert_audio";
export interface FormatSelection {
  formatIds: string[];
  processing: Processing;
  container: string | null;
  hasAudio: boolean;
  hasVideo: boolean;
  audioCodec: string | null;
  videoCodec: string | null;
  height: number | null;
  sourceBytes: number | null;
  sizeIsEstimate: boolean;
}
export interface DownloadIntent {
  profile: DownloadProfile;
  formatSelector: string;
  alternatives: FormatSelection[];
  audioOutput: "source" | "mp3" | "wav" | null;
  requiresFfmpeg: boolean;
  requiresFfprobe: boolean;
  notice: string | null;
}
export type PlanErrorCode =
  | "no_formats"
  | "live_unsupported"
  | "drm_unsupported"
  | "invalid_formats"
  | "unknown_streams"
  | "no_video"
  | "no_audio"
  | "processing_required"
  | "unsupported_codecs"
  | "encoder_unavailable";
export interface DownloadChoice {
  profile: DownloadProfile;
  label: string;
  intent: DownloadIntent | null;
  error: { code: PlanErrorCode; message: string } | null;
}

export function outputSummary(output: FormatSelection): string {
  const streams = output.hasVideo
    ? output.hasAudio
      ? "Video + audio"
      : "Video only — no sound"
    : "Audio only";
  return `${output.container?.toUpperCase() ?? "Source container unknown"} · ${streams}${output.height ? ` · ${output.height}p` : ""}`;
}

export function processingDescription(output: FormatSelection): string {
  switch (output.processing) {
    case "direct":
      return "Direct source: original container and codecs. No conversion.";
    case "merge":
      return "FFmpeg merge into MKV: original video and audio codecs, without re-encoding.";
    case "extract_audio":
      return "FFmpeg audio extraction: video removed, original audio codec retained.";
    case "convert_audio":
      return output.container === "mp3"
        ? "FFmpeg MP3 output. Re-encoding is lossy; an existing MP3 source may be reused."
        : "FFmpeg WAV output. Decoding lossy audio does not restore lost detail; the file can be much larger.";
  }
}
