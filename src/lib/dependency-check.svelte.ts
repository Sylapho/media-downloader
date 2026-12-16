import { checkDependencies, type DependencyStatus } from "./dependencies";
import { t } from "./i18n.svelte";

/** IPC/state handling stays outside the dependency view. No polling or timers. */
export function createDependencyCheck() {
  let statuses = $state<DependencyStatus[]>([]);
  let checking = $state(false);
  let failed = $state(false);

  return {
    get statuses() {
      return statuses;
    },
    get checking() {
      return checking;
    },
    get error() {
      return failed ? t("deps.error") : "";
    },
    async check() {
      if (checking) return;
      checking = true;
      failed = false;
      try {
        statuses = await checkDependencies();
      } catch {
        statuses = [];
        failed = true;
      } finally {
        checking = false;
      }
    },
  };
}
