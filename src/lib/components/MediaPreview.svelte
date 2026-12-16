<script lang="ts">
  import type { MediaInfo } from "$lib/media-info";
  import type { PreviewError } from "$lib/media-preview.svelte";
  import Button from "./ui/button/Button.svelte";
  import Icon from "./Icon.svelte";
  import MediaDetails from "./MediaDetails.svelte";
  import type { DownloadProfile } from "$lib/download-profiles";
  import { t } from "$lib/i18n.svelte";

  let {
    media,
    pending,
    error,
    changedWhilePending,
    onsettings,
    selectedProfile,
    onselect,
  }: {
    media: MediaInfo | null;
    pending: boolean;
    error: PreviewError | null;
    changedWhilePending: boolean;
    onsettings: () => void;
    selectedProfile: DownloadProfile | null;
    onselect: (profile: DownloadProfile) => void;
  } = $props();
</script>

<section
  aria-labelledby="preview-heading"
  class="mt-5 min-w-0 rounded-xl border bg-card"
>
  <div
    class="flex flex-wrap items-center justify-between gap-2 border-b px-5 py-3"
  >
    <h2 id="preview-heading" class="font-medium">{t("preview.heading")}</h2>
    <span class="text-xs text-muted-foreground"
      >{pending
        ? t("preview.state.analyzing")
        : media
          ? t("preview.state.ready")
          : error
            ? t("preview.state.error")
            : t("preview.state.waiting")}</span
    >
  </div>
  <div aria-live="polite">
    {#if pending}
      <div role="status" class="px-5 py-8 text-center">
        <Icon name="link" class="mx-auto mb-3 size-6 text-primary" />
        <p class="font-medium">
          {changedWhilePending
            ? t("preview.pending.changed")
            : t("preview.pending.title")}
        </p>
        <p
          class="mx-auto mt-2 max-w-sm text-sm leading-relaxed text-muted-foreground"
        >
          {changedWhilePending
            ? t("preview.pending.changedBody")
            : t("preview.pending.body")}
        </p>
      </div>
    {:else if error}
      <div class="p-5">
        <div
          id="preview-error"
          role="alert"
          class="rounded-lg border border-destructive/40 bg-destructive/5 p-4"
        >
          <h3 class="flex items-center gap-2 font-medium text-destructive">
            <Icon name="alert" class="size-4 shrink-0" />{error.title}
          </h3>
          <p class="mt-2 text-sm leading-relaxed">{error.message}</p>
        </div>
        {#if ["missing_yt_dlp", "invalid_configuration", "permission_denied", "runtime_required", "runtime_unsupported", "runtime_invalid_configuration", "ejs_required"].includes(error.code)}
          <Button variant="secondary" class="mt-4" onclick={onsettings}
            >{t("preview.openSettings")}</Button
          >
        {/if}
      </div>
    {:else if media}
      {#key media}<MediaDetails {media} {selectedProfile} {onselect} />{/key}
    {:else}
      <div class="flex flex-col items-center px-5 py-5 text-center">
        <span
          class="mb-3 flex size-11 items-center justify-center rounded-xl border bg-secondary text-muted-foreground"
          ><Icon name="play" class="size-6" /></span
        >
        <h3 class="font-medium">{t("preview.empty.title")}</h3>
        <p class="mt-2 max-w-sm text-sm leading-relaxed text-muted-foreground">
          {t("preview.empty.body")}
        </p>
      </div>
    {/if}
  </div>
</section>
