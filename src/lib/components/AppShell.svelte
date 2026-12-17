<script lang="ts">
  import { tick, onDestroy } from "svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Button from "$lib/components/ui/button/Button.svelte";
  import Input from "$lib/components/ui/input/Input.svelte";
  import DependencyStatus from "$lib/DependencyStatus.svelte";
  import DestinationSettings from "$lib/components/DestinationSettings.svelte";
  import MediaPreview from "$lib/components/MediaPreview.svelte";
  import { createMediaPreview } from "$lib/media-preview.svelte";
  import {
    createDownloads,
    running,
    type DownloadStatus as DownloadTask,
  } from "$lib/download.svelte";
  import DownloadStatus from "$lib/components/DownloadStatus.svelte";
  import LanguageSettings from "$lib/components/LanguageSettings.svelte";
  import { t } from "$lib/i18n.svelte";

  let view = $state<"new" | "downloads" | "settings">("new");
  const preview = createMediaPreview();
  const downloads = createDownloads();
  onDestroy(downloads.dispose);
  const active = $derived(downloads.tasks.filter(running).length);
  const queued = $derived(
    downloads.tasks.filter((task) => task.phase === "queued").length,
  );
  /** Newest first for reading; Rust still runs them oldest first. */
  const newestFirst = $derived([...downloads.tasks].reverse());
  let heading: HTMLHeadingElement;

  const navigation = [
    { id: "new", label: "nav.new", icon: "plus" },
    { id: "downloads", label: "nav.downloads", icon: "download" },
    { id: "settings", label: "nav.settings", icon: "settings" },
  ] as const;

  async function navigate(next: typeof view) {
    view = next;
    // Rebuilds the queue from Rust state on demand, also after a reload;
    // nothing is requested or watched before downloads are used.
    if (next === "downloads") void downloads.connect();
    await tick();
    heading?.focus();
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void preview.analyze();
  }
</script>

{#snippet card(task: DownloadTask)}
  <DownloadStatus
    status={task}
    error={downloads.failure(task.id)}
    action={downloads.action(task.id)}
    oncancel={() => void downloads.cancel(task.id)}
    onretry={() => void downloads.retry(task.id)}
    onsettings={() => navigate("settings")}
  />
{/snippet}

<svelte:head>
  <title>{t("app.title")}</title>
  <meta name="description" content={t("app.description")} />
</svelte:head>

<a
  href="#workspace"
  class="fixed top-3 left-3 z-50 -translate-y-24 rounded-lg bg-primary px-4 py-3 text-primary-foreground focus:translate-y-0"
  >{t("app.skip")}</a
>

<div class="min-h-dvh md:grid md:grid-cols-[176px_minmax(0,1fr)]">
  <aside class="flex flex-col border-b bg-card/60 md:border-r md:border-b-0">
    <div class="flex items-center gap-3 px-5 py-5 md:py-7">
      <span
        class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-primary text-primary-foreground"
      >
        <Icon name="download" />
      </span>
      <span class="text-sm leading-tight font-semibold tracking-tight"
        >Media<br class="hidden md:block" /> Downloader</span
      >
    </div>
    <nav aria-label={t("nav.label")} class="flex gap-1 px-3 pb-3 md:flex-col">
      {#each navigation as item (item.id)}
        <Button
          variant="ghost"
          class={view === item.id
            ? "min-w-0 flex-1 justify-start bg-secondary text-foreground md:flex-none"
            : "min-w-0 flex-1 justify-start md:flex-none"}
          aria-current={view === item.id ? "page" : undefined}
          onclick={() => navigate(item.id)}
        >
          <Icon
            name={item.icon}
            class="hidden size-4 shrink-0 min-[400px]:block"
          />
          {t(item.label)}
        </Button>
      {/each}
    </nav>
    <div
      class="mt-auto hidden px-5 py-5 text-xs text-muted-foreground md:block"
    >
      <p>{t("app.footer")}</p>
      <p class="mt-1 font-mono">{t("app.version")}</p>
    </div>
  </aside>

  <main
    id="workspace"
    tabindex="-1"
    class="min-w-0 px-5 py-5 sm:px-7 lg:px-10 lg:py-9"
  >
    <div class="mx-auto max-w-4xl">
      <header class="mb-5 flex flex-wrap items-start justify-between gap-3">
        <div>
          <p
            class="mb-1 text-xs font-medium tracking-[0.16em] text-muted-foreground uppercase"
          >
            {t("app.eyebrow")}
          </p>
          <h1
            bind:this={heading}
            tabindex="-1"
            class="w-fit rounded-sm text-2xl font-semibold tracking-tight"
          >
            {t(`view.${view}.title`)}
          </h1>
          <p class="mt-1 text-sm text-muted-foreground">
            {t(`view.${view}.subtitle`)}
          </p>
        </div>
        <span
          class="rounded-full border px-3 py-1 text-xs text-muted-foreground"
          >{t("app.badge")}</span
        >
      </header>

      {#if view === "new"}
        <section
          aria-labelledby="url-heading"
          class="rounded-xl border bg-card p-4"
        >
          <h2 id="url-heading" class="mb-3 font-medium">{t("url.heading")}</h2>
          <form
            novalidate
            onsubmit={submit}
            class="flex flex-col gap-3 min-[600px]:flex-row"
          >
            <div class="relative min-w-0 flex-1">
              <span
                class="pointer-events-none absolute top-3.5 left-3 text-muted-foreground"
                ><Icon name="link" class="size-4" /></span
              >
              <label for="media-url" class="sr-only">{t("url.label")}</label>
              <Input
                id="media-url"
                type="url"
                bind:value={preview.url}
                placeholder="https://…"
                aria-describedby="url-help"
                aria-invalid={preview.error?.code === "invalid_url"
                  ? true
                  : undefined}
                aria-errormessage={preview.error?.code === "invalid_url"
                  ? "preview-error"
                  : undefined}
                autocomplete="off"
                spellcheck="false"
                class="pl-9"
              />
            </div>
            <Button
              type="submit"
              disabled={preview.pending}
              aria-describedby="url-help"
              ><Icon name="arrow" class="size-4" />{preview.pending
                ? t("url.analyzing")
                : t("url.submit")}</Button
            >
          </form>
          <p
            id="url-help"
            class="mt-3 text-xs leading-relaxed text-muted-foreground"
          >
            {t("url.help")}
          </p>
        </section>

        <MediaPreview
          media={preview.media}
          pending={preview.pending}
          error={preview.error}
          changedWhilePending={preview.changedWhilePending}
          onsettings={() => navigate("settings")}
          selectedProfile={preview.selectedProfile}
          onselect={preview.selectProfile}
        />

        <section
          aria-labelledby="downloads-heading"
          class="mt-5 flex flex-wrap items-center justify-between gap-3 rounded-xl border px-5 py-3"
        >
          <div class="flex min-w-0 items-center gap-3">
            <Icon
              name="download"
              class="size-5 shrink-0 text-muted-foreground"
            />
            <div>
              <h2 id="downloads-heading" class="font-medium">
                {t("home.downloads.heading")}
              </h2>
              <p class="mt-1 text-xs text-muted-foreground">
                {downloads.tasks.length
                  ? t("home.downloads.summary", {
                      active: active + queued,
                      total: downloads.tasks.length,
                    })
                  : t("home.downloads.none")}
              </p>
            </div>
          </div>
          <Button variant="ghost" onclick={() => navigate("downloads")}
            >{t("home.downloads.view")}
            <Icon name="arrow" class="size-4" /></Button
          >
        </section>
        {#if preview.media && preview.downloadRequest}
          <div class="mt-4 flex flex-wrap items-center gap-3">
            <Button
              disabled={downloads.starting}
              onclick={() =>
                downloads.start(preview.url, preview.downloadRequest!.profile)}
            >
              <Icon name="download" class="size-4" />{downloads.starting
                ? t("home.download.starting")
                : t("home.download.start")}
            </Button>
            <p class="text-xs text-muted-foreground">
              {t("home.download.destination")}
            </p>
          </div>
        {/if}
        {#if downloads.error}<p role="alert" class="mt-3 text-sm">
            {downloads.error}
          </p>{/if}
        {#if downloads.latest}
          <section aria-labelledby="latest-download-heading" class="mt-5">
            <h2 id="latest-download-heading" class="font-medium">
              {t("download.heading")}
            </h2>
            <div class="mt-3">
              {@render card(downloads.latest)}
            </div>
          </section>
        {/if}
      {:else if view === "downloads"}
        {#if downloads.error}<p role="alert" class="mb-4 text-sm">
            {downloads.error}
          </p>{/if}
        {#if downloads.tasks.length}
          <p class="text-sm font-medium tabular-nums">
            {t("queue.slots", {
              running: active,
              limit: downloads.limit,
              queued,
            })}
          </p>
          <p class="mt-1 text-xs text-muted-foreground">
            {t("download.note", { limit: downloads.limit })}
          </p>
          <ul aria-label={t("queue.list")} class="mt-4 grid gap-3">
            {#each newestFirst as task (task.id)}
              <li>{@render card(task)}</li>
            {/each}
          </ul>
        {:else}
          <section
            aria-labelledby="queue-heading"
            class="rounded-xl border bg-card px-6 py-12 text-center"
          >
            <span
              class="mx-auto mb-5 flex size-14 items-center justify-center rounded-2xl border bg-secondary text-muted-foreground"
              ><Icon name="download" class="size-7" /></span
            >
            <h2 id="queue-heading" class="text-lg font-medium">
              {t("queue.heading")}
            </h2>
            <p
              class="mx-auto mt-3 max-w-sm leading-relaxed text-muted-foreground"
            >
              {t("queue.body")}
            </p>
            <Button
              variant="secondary"
              class="mt-6"
              onclick={() => navigate("new")}
              ><Icon name="plus" class="size-4" />{t("queue.back")}</Button
            >
          </section>
        {/if}
      {:else}
        <LanguageSettings />
        <DestinationSettings />
        <DependencyStatus />
      {/if}
    </div>
  </main>
</div>
