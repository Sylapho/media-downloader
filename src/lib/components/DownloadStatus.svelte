<script lang="ts">
  import Button from "$lib/components/ui/button/Button.svelte";
  import { backendMessage, t } from "$lib/i18n.svelte";
  import {
    phaseLabel,
    terminal,
    type DownloadStatus,
    type TaskAction,
  } from "$lib/download.svelte";
  import { transferLabels } from "$lib/media-display";
  let {
    status,
    error,
    action,
    oncancel,
    onretry,
    onsettings,
  }: {
    status: DownloadStatus;
    error: string;
    action: TaskAction | null;
    oncancel: () => void;
    onretry: () => void;
    onsettings: () => void;
  } = $props();
  const progress = $derived(
    status.phase === "downloading" ? status.progress : null,
  );
  const headingId = $derived(`download-${status.id}`);
</script>

<article
  aria-labelledby={headingId}
  class="min-w-0 rounded-xl border bg-card p-5"
>
  <h3 id={headingId} class="font-medium break-words">
    {status.title ?? status.url}
  </h3>
  <p class="mt-1 text-xs text-muted-foreground">
    {status.title
      ? `${t(`profile.${status.profile}`)} · `
      : t(`profile.${status.profile}`)}{#if status.title}<span class="break-all"
        >{status.url}</span
      >{/if}
  </p>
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
    {#if status.phase === "queued"}<p
        class="mt-2 text-sm text-muted-foreground"
      >
        {t("download.queued")}
      </p>{/if}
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
  {#if status.phase !== "completed"}
    <div class="mt-3 flex flex-wrap gap-2">
      {#if !terminal(status)}<Button
          variant="secondary"
          disabled={action !== null}
          onclick={oncancel}
          >{action === "cancel"
            ? t("download.cancelling")
            : t("download.cancel")}</Button
        >{:else}<Button
          variant="secondary"
          disabled={action !== null}
          onclick={onretry}
          >{action === "retry"
            ? t("download.retrying")
            : t("download.retry")}</Button
        >{/if}
      {#if status.phase === "failed"}<Button
          variant="ghost"
          onclick={onsettings}>{t("download.openSettings")}</Button
        >{/if}
    </div>
  {/if}
</article>
