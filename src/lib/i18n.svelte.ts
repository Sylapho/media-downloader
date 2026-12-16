import { en, type MessageKey } from "./i18n/en";
import { fr, frBackend } from "./i18n/fr";

export type Locale = "en" | "fr";
export type { MessageKey };

export const locales: readonly { code: Locale; label: string }[] = [
  { code: "fr", label: "Français" },
  { code: "en", label: "English" },
];

const STORAGE_KEY = "media-downloader.locale";
const dictionaries: Record<Locale, Record<MessageKey, string>> = { en, fr };

const isLocale = (value: unknown): value is Locale =>
  value === "en" || value === "fr";

/** Saved choice first, then the system language (French or English). */
function initialLocale(): Locale {
  try {
    const saved = globalThis.localStorage?.getItem(STORAGE_KEY);
    if (isLocale(saved)) return saved;
  } catch {
    // Storage can be unavailable; fall back to the system language.
  }
  const system = globalThis.navigator?.language?.toLowerCase() ?? "";
  return system.startsWith("fr") ? "fr" : "en";
}

let current = $state<Locale>(initialLocale());

function applyDocumentLanguage(locale: Locale) {
  if (typeof document !== "undefined") document.documentElement.lang = locale;
}
applyDocumentLanguage(current);

export const i18n = {
  get locale(): Locale {
    return current;
  },
  set locale(next: Locale) {
    if (!isLocale(next) || next === current) return;
    current = next;
    applyDocumentLanguage(next);
    try {
      globalThis.localStorage?.setItem(STORAGE_KEY, next);
    } catch {
      // The choice still applies for this session.
    }
  },
};

/** Translate a key. Reading the current locale keeps Svelte views reactive. */
export function t(
  key: MessageKey,
  params?: Record<string, string | number>,
): string {
  const template = dictionaries[current][key] ?? en[key];
  return params
    ? template.replace(/\{(\w+)\}/g, (match, name: string) =>
        name in params ? String(params[name]) : match,
      )
    : template;
}

/**
 * Localize a fixed message produced by Rust from its error code. English
 * keeps Rust's original message; unknown codes always fall back to it.
 */
export function backendMessage(
  domain: "plan" | "download" | "destination",
  error: { code: string; message: string },
): string {
  if (current === "en") return error.message;
  return frBackend[`${domain}.${error.code}`] ?? error.message;
}

const knownNotices: Record<string, string> = {
  "Separate streams cannot be merged with the current tools/codecs. Using a combined source; its quality may be lower.":
    "plan.notice.combined_fallback",
  "Less than 64 MiB is available. Free space before downloading. Media size estimates can be incomplete.":
    "destination.warning.low_space",
};

/** Rust notices/warnings have no code; translate the known fixed texts. */
export function backendNotice(message: string): string {
  if (current === "en") return message;
  const key = knownNotices[message];
  return (key && frBackend[key]) ?? message;
}

const toolSetup: Record<string, { requirement: string; env: string }> = {
  "yt-dlp": {
    requirement: "yt-dlp ≥ 2024.01.01",
    env: "MEDIA_DOWNLOADER_YT_DLP_PATH",
  },
  ffmpeg: {
    requirement: "FFmpeg/ffprobe ≥ 6.0 (version numérotée)",
    env: "MEDIA_DOWNLOADER_FFMPEG_PATH",
  },
  ffprobe: {
    requirement: "FFmpeg/ffprobe ≥ 6.0 (version numérotée)",
    env: "MEDIA_DOWNLOADER_FFPROBE_PATH",
  },
  deno: {
    requirement: "Deno ≥ 2.3.0 (runtime JavaScript recommandé)",
    env: "MEDIA_DOWNLOADER_DENO_PATH",
  },
  node: {
    requirement: "Node ≥ 22.0.0 (runtime JavaScript alternatif)",
    env: "MEDIA_DOWNLOADER_NODE_PATH",
  },
};

/** Dependency messages are composed in Rust; rebuild the French equivalent. */
export function dependencyMessage(
  tool: string,
  error: { code: string; message: string },
): string {
  if (current === "en") return error.message;
  const detail = frBackend[`dependency.${error.code}`];
  const setup = toolSetup[tool];
  if (!detail || !setup) return error.message;
  const suffix = frBackend["dependency.suffix"]
    .replace("{requirement}", setup.requirement)
    .replace("{env}", setup.env);
  return `${detail} ${suffix}`;
}

/** Locale used for number formatting. */
export const numberLocale = () => (current === "fr" ? "fr-FR" : "en");
