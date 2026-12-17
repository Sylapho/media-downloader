import type { MediaFormat } from "./media-info";
import type { DownloadProgress } from "./download.svelte";
import policy from "../../security-policy.json";
import { numberLocale, t } from "./i18n.svelte";

export function durationLabel(seconds: number | null): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds < 0)
    return t("media.durationUnknown");
  const whole = Math.floor(seconds);
  const hours = Math.floor(whole / 3600);
  const minutes = Math.floor((whole % 3600) / 60);
  const remainder = String(whole % 60).padStart(2, "0");
  return hours
    ? `${hours}:${String(minutes).padStart(2, "0")}:${remainder}`
    : `${minutes}:${remainder}`;
}

export function streamLabel(format: MediaFormat): string {
  if (format.hasAudio === true && format.hasVideo === true)
    return t("stream.audioVideo");
  if (format.hasAudio === true && format.hasVideo === false)
    return t("stream.audioOnly");
  if (format.hasAudio === false && format.hasVideo === true)
    return t("stream.videoOnly");
  if (format.hasAudio === true) return t("stream.audioVideoUnknown");
  if (format.hasVideo === true) return t("stream.videoAudioUnknown");
  if (format.hasAudio === false && format.hasVideo === false)
    return t("stream.none");
  if (format.hasAudio === false) return t("stream.videoUnknownNoAudio");
  if (format.hasVideo === false) return t("stream.audioUnknownNoVideo");
  return t("stream.unknown");
}

export function formatDetails(format: MediaFormat): string {
  const details: string[] = [];
  if (format.width != null && format.height != null)
    details.push(`${format.width} × ${format.height}`);
  else if (format.height != null) details.push(`${format.height}p`);
  if (format.fps != null) details.push(`${format.fps} fps`);
  if (format.sampleRate != null) details.push(`${format.sampleRate} Hz`);
  if (format.totalBitrate != null) details.push(`${format.totalBitrate} kbps`);
  else if (format.audioBitrate != null)
    details.push(t("format.audioBitrate", { value: format.audioBitrate }));
  else if (format.videoBitrate != null)
    details.push(t("format.videoBitrate", { value: format.videoBitrate }));
  return details.join(" · ") || t("format.qualityUnknown");
}

/** Binary units, localized: 1.5 MiB / 1,5 Mio. */
export function bytesLabel(bytes: number): string {
  const unit =
    bytes >= 1024 ** 3 ? 3 : bytes >= 1024 ** 2 ? 2 : bytes >= 1024 ? 1 : 0;
  const amount = new Intl.NumberFormat(numberLocale(), {
    maximumFractionDigits: 1,
  }).format(bytes / 1024 ** unit);
  return `${amount} ${t("format.units").split("|")[unit]}`;
}

export function sizeLabel(format: MediaFormat): string {
  const bytes = format.fileSize ?? format.fileSizeApprox;
  if (bytes == null) return t("format.sizeUnknown");
  return `${format.fileSize == null ? "~" : ""}${bytesLabel(bytes)}`;
}

export function thumbnailUrl(value: string | null): string | null {
  if (
    !value ||
    new TextEncoder().encode(value).length > 4096 ||
    [...value].some(
      (character) =>
        character.charCodeAt(0) < 32 || character.charCodeAt(0) === 127,
    ) ||
    !/^https:\/\/[^/]/i.test(value) ||
    /\s/.test(value) ||
    value.includes("\\")
  )
    return null;
  try {
    const url = new URL(value);
    return policy.thumbnailOrigins.includes(url.origin) &&
      !url.username &&
      !url.password
      ? url.href
      : null;
  } catch {
    return null;
  }
}

/**
 * Human-readable transfer details. A percentage is only shown for an exact
 * total reported by yt-dlp; estimates and unknown totals say so explicitly.
 */
export function transferLabels(progress: DownloadProgress): string[] {
  const done = bytesLabel(progress.downloadedBytes);
  const labels: string[] = [];
  if (progress.streams > 1 && progress.stream != null)
    labels.push(
      t("download.progress.stream", {
        current: progress.stream,
        total: progress.streams,
      }),
    );
  if (progress.totalBytes == null)
    labels.push(t("download.progress.unknownTotal", { done }));
  else if (progress.totalIsEstimate)
    labels.push(
      t("download.progress.ofEstimate", {
        done,
        total: bytesLabel(progress.totalBytes),
      }),
    );
  else
    labels.push(
      t("download.progress.ofTotal", {
        done,
        total: bytesLabel(progress.totalBytes),
        // Floor, so an unfinished transfer never reads as 100 %.
        percent: new Intl.NumberFormat(numberLocale(), {
          style: "percent",
        }).format(
          Math.floor(
            (Math.min(progress.downloadedBytes, progress.totalBytes) * 100) /
              progress.totalBytes,
          ) / 100,
        ),
      }),
    );
  if (progress.speedBytesPerSecond != null && progress.speedBytesPerSecond > 0)
    labels.push(
      t("download.progress.speed", {
        value: bytesLabel(progress.speedBytesPerSecond),
      }),
    );
  if (progress.etaSeconds != null && progress.totalBytes != null)
    labels.push(
      t("download.progress.eta", { value: durationLabel(progress.etaSeconds) }),
    );
  return labels;
}
