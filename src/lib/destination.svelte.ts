import { invoke } from "@tauri-apps/api/core";
import { backendMessage, numberLocale, t } from "./i18n.svelte";

export interface DestinationStatus {
  path: string | null;
  source: "default" | "selected";
  available: boolean;
  freeBytes: number | null;
  warning: string | null;
  error: { code: string; message: string } | null;
}

type ErrorBody = { code: string; message: string };
function errorBody(error: unknown): ErrorBody | null {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    typeof error.code === "string" &&
    "message" in error &&
    typeof error.message === "string"
  )
    return { code: error.code, message: error.message };
  return null;
}

/** No path arguments, filesystem API or polling. The native picker owns selection. */
export function createDestination() {
  let status = $state<DestinationStatus | null>(null);
  let busy = $state(false);
  let error = $state<ErrorBody | null>(null);
  let failed = $state(false);
  async function run(
    command:
      "get_destination" | "choose_destination" | "use_default_destination",
  ) {
    if (busy) return;
    busy = true;
    error = null;
    failed = false;
    try {
      const result = await invoke<DestinationStatus | null>(command);
      // Cancellation retains the current destination and persisted preference.
      if (result !== null) status = result;
    } catch (failure) {
      error = errorBody(failure);
      failed = true;
      // Never advertise stale successful validation after a failed recheck.
      if (command === "get_destination") status = null;
    } finally {
      busy = false;
    }
  }
  return {
    get status() {
      return status;
    },
    get busy() {
      return busy;
    },
    get error() {
      if (!failed) return "";
      return error
        ? backendMessage("destination", error)
        : t("destination.error.fallback");
    },
    check: () => run("get_destination"),
    choose: () => run("choose_destination"),
    reset: () => run("use_default_destination"),
  };
}

export function freeSpace(bytes: number): string {
  return t("destination.free", {
    amount: (bytes / 1024 ** 3).toLocaleString(numberLocale(), {
      maximumFractionDigits: 2,
    }),
  });
}
