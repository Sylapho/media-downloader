import { t } from "./i18n.svelte";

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
      ? t("summary.videoAudio")
      : t("summary.videoOnly")
    : t("summary.audioOnly");
  return `${output.container?.toUpperCase() ?? t("summary.containerUnknown")} · ${streams}${output.height ? ` · ${output.height}p` : ""}`;
}

export function processingDescription(output: FormatSelection): string {
  switch (output.processing) {
    case "direct":
      return t("processing.direct");
    case "merge":
      return t("processing.merge");
    case "extract_audio":
      return t("processing.extract");
    case "convert_audio":
      return output.container === "mp3"
        ? t("processing.mp3")
        : t("processing.wav");
  }
}

/** Profile labels are presentation; Rust's English label is the fallback. */
export function profileLabel(choice: DownloadChoice): string {
  return t(`profile.${choice.profile}`);
}
