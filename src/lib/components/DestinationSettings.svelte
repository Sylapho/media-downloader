<script lang="ts">
  import { onMount } from "svelte";
  import Button from "$lib/components/ui/button/Button.svelte";
  import { createDestination, freeSpace } from "$lib/destination.svelte";
  import { backendMessage, backendNotice, t } from "$lib/i18n.svelte";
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
  <h2 id="destination-heading" class="font-medium">
    {t("destination.heading")}
  </h2>
  <p class="mt-2 text-xs leading-relaxed text-muted-foreground">
    {t("destination.help")}
  </p>
  <div aria-live="polite" class="mt-3 text-sm [overflow-wrap:anywhere]">
    {#if model.status}
      <p class="font-mono text-xs">
        {model.status.path ?? t("destination.none")}
      </p>
      <p class="mt-2 text-muted-foreground">
        {model.status.source === "default"
          ? t("destination.default")
          : t("destination.saved")}
      </p>
      {#if model.status.available}
        <p class="mt-2 text-primary">
          {t("destination.ready")}{model.status.freeBytes !== null
            ? ` · ${freeSpace(model.status.freeBytes)}`
            : ""}
        </p>
      {:else if model.status.error}
        <p role="alert" class="mt-2 text-destructive">
          {backendMessage("destination", model.status.error)}
        </p>
      {/if}
      {#if model.status.warning}<p class="mt-2 text-muted-foreground">
          {backendNotice(model.status.warning)}
        </p>{/if}
    {:else if model.busy}<p role="status">
        {t("destination.checking")}
      </p>{/if}
    {#if model.error}<p role="alert" class="mt-2 text-destructive">
        {model.error}
      </p>{/if}
  </div>
  <div class="mt-4 flex flex-wrap gap-2">
    <Button variant="secondary" disabled={model.busy} onclick={model.choose}
      >{t("destination.choose")}</Button
    >
    <Button variant="ghost" disabled={model.busy} onclick={model.check}
      >{t("destination.check")}</Button
    >
    <Button variant="ghost" disabled={model.busy} onclick={model.reset}
      >{t("destination.reset")}</Button
    >
  </div>
  <p class="mt-3 text-xs leading-relaxed text-muted-foreground">
    {t("destination.note")}
  </p>
</section>
