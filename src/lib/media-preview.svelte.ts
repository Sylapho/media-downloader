import {
  getMediaInfo,
  type ExtractionErrorCode,
  type MediaInfo,
} from "./media-info";
import type { DownloadProfile, DownloadRequest } from "./download-profiles";
import { t } from "./i18n.svelte";

export interface PreviewError {
  code: ExtractionErrorCode | "ipc_unavailable";
  readonly title: string;
  readonly message: string;
}

const errorCodes = [
  "invalid_url",
  "missing_yt_dlp",
  "invalid_configuration",
  "permission_denied",
  "timeout",
  "output_limit",
  "unsupported_content",
  "authentication_required",
  "runtime_required",
  "runtime_unsupported",
  "runtime_invalid_configuration",
  "ejs_required",
  "network_error",
  "extraction_failed",
  "invalid_metadata",
  "ipc_unavailable",
] as const satisfies readonly PreviewError["code"][];

/** Title and message are read on access so they follow the current language. */
function previewError(code: PreviewError["code"]): PreviewError {
  return {
    code,
    get title() {
      return t(`previewError.${code}.title`);
    },
    get message() {
      return t(`previewError.${code}.message`);
    },
  };
}

function presentError(value: unknown): PreviewError {
  const code =
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    typeof value.code === "string" &&
    (errorCodes as readonly string[]).includes(value.code)
      ? (value.code as PreviewError["code"])
      : "ipc_unavailable";
  // Only known codes cross into the view. Never render raw IPC/process messages.
  return previewError(code);
}

function validateInput(input: string): string | null {
  if (
    new TextEncoder().encode(input).length > 4096 ||
    [...input].some(
      (character) =>
        character.charCodeAt(0) < 32 || character.charCodeAt(0) === 127,
    )
  )
    return null;
  const trimmed = input.trim();
  if (
    !/^https?:\/\/[^/]/i.test(trimmed) ||
    /\s/.test(trimmed) ||
    trimmed.includes("\\")
  )
    return null;
  try {
    const url = new URL(trimmed);
    return url.hostname && !url.username && !url.password && url.port !== "0"
      ? trimmed
      : null;
  } catch {
    return null;
  }
}

/** Owns validation, IPC and request identity; visual components only render state. */
export function createMediaPreview() {
  let url = $state("");
  let media = $state<MediaInfo | null>(null);
  let error = $state<PreviewError | null>(null);
  let pending = $state(false);
  let revision = $state(0);
  let activeRevision = $state(0);
  let selectedProfile = $state<DownloadProfile | null>(null);

  return {
    get url() {
      return url;
    },
    set url(value: string) {
      if (value === url) return;
      url = value;
      revision += 1;
      media = null;
      selectedProfile = null;
      error = null;
    },
    get media() {
      return media;
    },
    get error() {
      return error;
    },
    get selectedProfile() {
      return selectedProfile;
    },
    selectProfile(profile: DownloadProfile) {
      if (
        media?.downloadChoices?.some(
          (choice) => choice.profile === profile && choice.intent,
        )
      )
        selectedProfile = profile;
    },
    get downloadRequest(): DownloadRequest | null {
      return selectedProfile ? { profile: selectedProfile } : null;
    },
    get pending() {
      return pending;
    },
    get changedWhilePending() {
      return pending && revision !== activeRevision;
    },
    async analyze() {
      if (pending) return;
      media = null;
      selectedProfile = null;
      error = null;
      const validated = validateInput(url);
      if (!validated) {
        error = previewError("invalid_url");
        return;
      }
      const requestRevision = ++revision;
      activeRevision = requestRevision;
      pending = true;
      try {
        const result = await getMediaInfo(validated);
        if (revision === requestRevision) {
          media = result;
          selectedProfile =
            result.downloadChoices?.find((choice) => choice.intent)?.profile ??
            null;
        }
      } catch (failure: unknown) {
        if (revision === requestRevision) error = presentError(failure);
      } finally {
        pending = false;
      }
    },
  };
}
