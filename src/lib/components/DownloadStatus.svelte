<script lang="ts">
  import Button from "$lib/components/ui/button/Button.svelte";
  import { phaseLabels, type DownloadStatus } from "$lib/download.svelte";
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
  <h2 id="download-status-heading" class="font-medium">Current download</h2>
  <div aria-live="polite" class="mt-3">
    <p role="status" class="font-medium">{phaseLabels[status.phase]}</p>
    {#if status.phase === "preparing"}<p
        class="mt-2 text-sm text-muted-foreground"
      >
        Rechecking the media, output choice and saved destination.
      </p>{/if}
    {#if status.phase === "post_processing"}<p
        class="mt-2 text-sm text-muted-foreground"
      >
        Waiting for processing and safe file publication to finish.
      </p>{/if}
    {#if status.phase === "completed" && status.outputPath}<p
        class="mt-2 break-all text-sm"
      >
        {status.outputPath}
      </p>{/if}
    {#if status.phase === "failed"}<p role="alert" class="mt-2 text-sm">
        {status.error?.message ??
          "The download failed. Check your destination and tools, then try again."}
      </p>{/if}
    {#if error}<p role="alert" class="mt-2 text-sm">{error}</p>{/if}
  </div>
  <p class="mt-3 text-xs text-muted-foreground">
    One download at a time. This session keeps the latest task; closing the app
    stops unfinished work.
  </p>
  <div class="mt-3 flex flex-wrap gap-2">
    <Button variant="secondary" onclick={oncheck}>Check status</Button>
    {#if status.phase === "failed"}<Button variant="ghost" onclick={onsettings}
        >Open settings</Button
      >{/if}
  </div>
</section>
