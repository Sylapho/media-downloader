<script lang="ts">
  import Button from "$lib/components/ui/button/Button.svelte";
  import { backendMessage, t } from "$lib/i18n.svelte";
  import { phaseLabel, type DownloadStatus } from "$lib/download.svelte";
  let {
    status,
    error,
    oncheck,
    onsettings,
  }: {
    status: DownloadStatus;
    error: string;
    oncheck: () => void;
    onsettings: () => void;
  } = $props();
</script>

<section
  aria-labelledby="download-status-heading"
  class="mt-5 min-w-0 rounded-xl border bg-card p-5"
>
  <h2 id="download-status-heading" class="font-medium">
    {t("download.heading")}
  </h2>
  <div aria-live="polite" class="mt-3">
    <p role="status" class="font-medium">{phaseLabel(status.phase)}</p>
    {#if status.phase === "preparing"}<p
        class="mt-2 text-sm text-muted-foreground"
      >
        {t("download.preparing")}
      </p>{/if}
    {#if status.phase === "post_processing"}<p
        class="mt-2 text-sm text-muted-foreground"
      >
        {t("download.postProcessing")}
      </p>{/if}
    {#if status.phase === "completed" && status.outputPath}<p
        class="mt-2 break-all text-sm"
      >
        {status.outputPath}
      </p>{/if}
    {#if status.phase === "failed"}<p role="alert" class="mt-2 text-sm">
        {status.error
          ? backendMessage("download", status.error)
          : t("download.failed")}
      </p>{/if}
    {#if error}<p role="alert" class="mt-2 text-sm">{error}</p>{/if}
  </div>
  <p class="mt-3 text-xs text-muted-foreground">
    {t("download.note")}
  </p>
  <div class="mt-3 flex flex-wrap gap-2">
    <Button variant="secondary" onclick={oncheck}>{t("download.check")}</Button>
    {#if status.phase === "failed"}<Button variant="ghost" onclick={onsettings}
        >{t("download.openSettings")}</Button
      >{/if}
  </div>
</section>
