import { afterEach, describe, expect, it } from "vitest";
import { en } from "./i18n/en";
import { fr, frBackend } from "./i18n/fr";
import {
  backendMessage,
  backendNotice,
  dependencyMessage,
  i18n,
  t,
} from "./i18n.svelte";

afterEach(() => {
  i18n.locale = "en";
  localStorage.clear();
});

describe("i18n", () => {
  it("provides a non-empty French string for every English key", () => {
    expect(Object.keys(fr).sort()).toEqual(Object.keys(en).sort());
    for (const [key, value] of Object.entries(fr))
      expect(value.trim(), key).not.toBe("");
  });

  it("keeps the same placeholders in both languages", () => {
    const placeholders = (value: string) =>
      [...value.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();
    for (const key of Object.keys(en) as (keyof typeof en)[])
      expect(placeholders(fr[key]), key).toEqual(placeholders(en[key]));
  });

  it("interpolates parameters and follows the selected language", () => {
    expect(t("output.selected", { summary: "MKV" })).toBe(
      "Selected output: MKV",
    );
    i18n.locale = "fr";
    expect(t("output.selected", { summary: "MKV" })).toBe(
      "Sortie choisie : MKV",
    );
    expect(document.documentElement.lang).toBe("fr");
    expect(localStorage.getItem("media-downloader.locale")).toBe("fr");
  });

  it("keeps Rust messages in English and translates known codes in French", () => {
    const error = { code: "busy", message: "Rust message" };
    expect(backendMessage("download", error)).toBe("Rust message");
    i18n.locale = "fr";
    expect(backendMessage("download", error)).toBe(frBackend["download.busy"]);
    expect(backendMessage("download", { code: "new_code", message: "X" })).toBe(
      "X",
    );
    expect(backendNotice("Unknown notice")).toBe("Unknown notice");
  });

  it("rebuilds dependency guidance in French with the tool's variable", () => {
    const error = { code: "not_found", message: "Rust detail" };
    expect(dependencyMessage("ffmpeg", error)).toBe("Rust detail");
    i18n.locale = "fr";
    const message = dependencyMessage("ffmpeg", error);
    expect(message).toContain("MEDIA_DOWNLOADER_FFMPEG_PATH");
    expect(message.startsWith(frBackend["dependency.not_found"])).toBe(true);
    expect(dependencyMessage("unknown", error)).toBe("Rust detail");
  });

  it("ignores invalid locale values", () => {
    i18n.locale = "de" as never;
    expect(i18n.locale).toBe("en");
  });
});
