import { invoke } from "@tauri-apps/api/core";

export interface DestinationStatus {
  path: string | null;
  source: "default" | "selected";
  available: boolean;
  freeBytes: number | null;
  warning: string | null;
  error: { code: string; message: string } | null;
}

const fallback =
  "Could not check the destination. Open the desktop app and try again.";
function message(error: unknown): string {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    typeof error.code === "string" &&
    "message" in error &&
    typeof error.message === "string"
  )
    return error.message;
  return fallback;
}

/** No path arguments, filesystem API or polling. The native picker owns selection. */
export function createDestination() {
  let status = $state<DestinationStatus | null>(null);
  let busy = $state(false);
  let error = $state("");
  async function run(
    command:
      "get_destination" | "choose_destination" | "use_default_destination",
  ) {
    if (busy) return;
    busy = true;
    error = "";
    try {
      const result = await invoke<DestinationStatus | null>(command);
      // Cancellation retains the current destination and persisted preference.
      if (result !== null) status = result;
    } catch (failure) {
      error = message(failure);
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
      return error;
    },
    check: () => run("get_destination"),
    choose: () => run("choose_destination"),
    reset: () => run("use_default_destination"),
  };
}

export function freeSpace(bytes: number): string {
  return `${(bytes / 1024 ** 3).toLocaleString(undefined, { maximumFractionDigits: 2 })} GiB available`;
}
