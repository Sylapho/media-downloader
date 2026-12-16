<script lang="ts">
  import { onMount } from "svelte";
  import Button from "$lib/components/ui/button/Button.svelte";
  import { createDestination, freeSpace } from "$lib/destination.svelte";
  const model = createDestination();
  onMount(() => {
    void model.check();
  });
</script>

<section
  aria-labelledby="destination-heading"
  aria-busy={model.busy}
  class="mb-5 min-w-0 rounded-xl border bg-card p-5"
>
  <h2 id="destination-heading" class="font-medium">Download destination</h2>
  <p class="mt-2 text-xs leading-relaxed text-muted-foreground">
    Downloads is the default folder. Choose another folder to remember it for
    future downloads.
  </p>
  <div aria-live="polite" class="mt-3 text-sm [overflow-wrap:anywhere]">
    {#if model.status}
      <p class="font-mono text-xs">
        {model.status.path ?? "No destination folder found"}
      </p>
      <p class="mt-2 text-muted-foreground">
        {model.status.source === "default"
          ? "Default Downloads folder"
          : "Saved destination"}
      </p>
      {#if model.status.available}
        <p class="mt-2 text-primary">
          Ready to use{model.status.freeBytes !== null
            ? ` · ${freeSpace(model.status.freeBytes)}`
            : ""}
        </p>
      {:else if model.status.error}
        <p role="alert" class="mt-2 text-destructive">
          {model.status.error.message}
        </p>
      {/if}
      {#if model.status.warning}<p class="mt-2 text-muted-foreground">
          {model.status.warning}
        </p>{/if}
    {:else if model.busy}<p role="status">Checking destination…</p>{/if}
    {#if model.error}<p role="alert" class="mt-2 text-destructive">
        {model.error}
      </p>{/if}
  </div>
  <div class="mt-4 flex flex-wrap gap-2">
    <Button variant="secondary" disabled={model.busy} onclick={model.choose}
      >Choose folder</Button
    >
    <Button variant="ghost" disabled={model.busy} onclick={model.check}
      >Check destination</Button
    >
    <Button variant="ghost" disabled={model.busy} onclick={model.reset}
      >Use Downloads</Button
    >
  </div>
  <p class="mt-3 text-xs leading-relaxed text-muted-foreground">
    Free space is checked again before writing. Media size estimates can be
    incomplete. A missing saved folder must be restored or changed. Choosing a
    folder does not start a download.
  </p>
</section>
