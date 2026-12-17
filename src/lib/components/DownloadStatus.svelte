<script lang="ts">
  import Button from "$lib/components/ui/button/Button.svelte";
  import { backendMessage, t } from "$lib/i18n.svelte";
  import {
    phaseLabel,
    terminal,
    type DownloadStatus,
  } from "$lib/download.svelte";
  import { transferLabels } from "$lib/media-display";
  let {
    status,
    error,
    cancelling,
    oncheck,
    oncancel,
    onsettings,
  }: {
    status: DownloadStatus;
    error: string;
    cancelling: boolean;
    oncheck: () => void;
    oncancel: () => void;
    onsettings: () => void;
  } = $props();
  const progress = $derived(
    status.phase === "downloading" ? status.progress : null,
  );
</script>

<section
  aria-labelledby="download-status-heading"
  class="mt-5 min-w-0 rounded-xl border bg-card p-5"
>
  <h2 id="download-status-heading" class="font-medium">
    {t("download.heading")}
  </h2>
  <!-- Only the phase is announced: byte counts update several times a second. -->
  <p role="status" aria-live="polite" class="mt-3 font-medium">
    {phaseLabel(status.phase)}
  </p>
  {#if status.phase === "downloading" || status.phase === "post_processing"}
    {#if progress?.totalBytes != null}
      <progress
        class="download-progress mt-3"
        aria-label={t("download.progress.label")}
        max={progress.totalBytes}
        value={Math.min(progress.downloadedBytes, progress.totalBytes)}
      ></progress>
    {:else}
      <!-- Indeterminate: unknown total or FFmpeg processing. -->
      <progress
        class="download-progress mt-3"
        aria-label={t("download.progress.label")}
      ></progress>
    {/if}
  {/if}
  {#if progress}
    <p class="mt-2 text-sm text-muted-foreground tabular-nums">
      {transferLabels(progress).join(" · ")}
    </p>
  {:else if status.phase === "downloading"}
    <p class="mt-2 text-sm text-muted-foreground">
      {t("download.progress.waiting")}
    </p>
  {/if}
  <div aria-live="polite">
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
    {#if status.phase === "cancelled"}<p class="mt-2 text-sm">
        {t("download.cancelled")}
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
    {#if !terminal(status)}<Button
        variant="secondary"
        disabled={cancelling}
        onclick={oncancel}
        >{cancelling ? t("download.cancelling") : t("download.cancel")}</Button
      >{/if}
    <Button variant="ghost" onclick={oncheck}>{t("download.check")}</Button>
    {#if status.phase === "failed"}<Button variant="ghost" onclick={onsettings}
        >{t("download.openSettings")}</Button
      >{/if}
  </div>
</section>
