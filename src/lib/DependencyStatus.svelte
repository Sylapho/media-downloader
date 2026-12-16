<script lang="ts">
  import { onMount } from "svelte";
  import { createDependencyCheck } from "./dependency-check.svelte";
  import Button from "$lib/components/ui/button/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { openHelp } from "./help";
  import { dependencyMessage, t } from "$lib/i18n.svelte";

  const model = createDependencyCheck();
  let statuses = $derived(model.statuses);
  let checking = $derived(model.checking);
  let error = $derived(model.error);
  let helpError = $state<"" | "deps.helpError">("");
  async function help(event: MouseEvent, topic: "yt_dlp" | "ffmpeg") {
    event.preventDefault();
    helpError = "";
    try {
      await openHelp(topic);
    } catch {
      helpError = "deps.helpError";
    }
  }
  const isRuntime = (tool: string) => tool === "deno" || tool === "node";
  let hasRuntime = $derived(
    statuses.some((status) => isRuntime(status.tool) && status.available),
  );
  let issues = $derived(
    statuses.filter(
      (status) =>
        !status.available &&
        (!isRuntime(status.tool) ||
          !hasRuntime ||
          status.error?.code === "invalid_configuration"),
    ),
  );

  onMount(() => {
    void model.check();
  });
</script>

<section
  aria-labelledby="dependencies-heading"
  aria-busy={checking}
  class="min-w-0 rounded-xl border bg-card p-5"
>
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2 id="dependencies-heading" class="font-medium">
      {t("deps.heading")}
    </h2>
    <Button variant="secondary" onclick={model.check} disabled={checking}>
      {checking ? t("deps.checking") : t("deps.checkAgain")}
    </Button>
  </div>
  <p class="mt-3 text-xs leading-relaxed text-muted-foreground">
    {t("deps.requirements")}
  </p>
  <div aria-live="polite" class="mt-4">
    {#if checking}
      <p
        role="status"
        class="rounded-lg border bg-background p-4 text-muted-foreground"
      >
        {t("deps.checkingTools")}
      </p>
    {:else if error}
      <p
        role="alert"
        class="flex items-start gap-2 rounded-lg border border-destructive/40 bg-destructive/5 p-4 text-destructive"
      >
        <Icon name="alert" class="mt-0.5 size-4 shrink-0" />{error}
      </p>
    {:else if statuses.length > 0}
      <table class="w-full table-fixed text-left text-sm">
        <caption class="sr-only">{t("deps.caption")}</caption>
        <thead
          ><tr
            ><th
              scope="col"
              class="w-1/4 py-3 font-medium text-muted-foreground"
              >{t("deps.colTool")}</th
            ><th
              scope="col"
              class="w-1/4 py-3 font-medium text-muted-foreground"
              >{t("deps.colStatus")}</th
            ><th scope="col" class="py-3 font-medium text-muted-foreground"
              >{t("deps.colVersion")}</th
            ></tr
          ></thead
        >
        <tbody>
          {#each statuses as status (status.tool)}
            <tr
              ><th
                scope="row"
                class="border-t py-3 pr-2 font-medium [overflow-wrap:anywhere]"
                >{status.tool}</th
              ><td class="border-t py-3 pr-2 [overflow-wrap:anywhere]"
                ><span
                  class={status.available ? "text-primary" : "text-destructive"}
                  >{status.available
                    ? t("deps.available")
                    : t("deps.unavailable")}</span
                ></td
              ><td
                class="border-t py-3 font-mono text-xs text-muted-foreground [overflow-wrap:anywhere]"
                >{status.version ?? t("deps.notDetected")}</td
              ></tr
            >
          {/each}
        </tbody>
      </table>
      {#each issues as status (status.tool)}
        <p
          class="mt-3 rounded-lg border border-destructive/30 p-3 text-sm leading-relaxed [overflow-wrap:anywhere]"
        >
          <strong>{status.tool}:</strong>
          {status.error
            ? dependencyMessage(status.tool, status.error)
            : t("deps.installFallback")}
        </p>
      {/each}
      {#if issues.length > 0}
        <p class="mt-4 text-xs leading-relaxed text-muted-foreground">
          {t("deps.install.before")}
          <a
            href="https://github.com/yt-dlp/yt-dlp#installation"
            onclick={(event) => help(event, "yt_dlp")}
            class="rounded-sm text-primary underline underline-offset-4"
            rel="noreferrer">yt-dlp</a
          >
          {t("deps.install.and")}
          <a
            href="https://ffmpeg.org/download.html"
            onclick={(event) => help(event, "ffmpeg")}
            class="rounded-sm text-primary underline underline-offset-4"
            rel="noreferrer">{t("deps.install.ffmpeg")}</a
          >
          {t("deps.install.after")}
        </p>
      {/if}
      {#if helpError}<p role="alert" class="mt-3 text-sm text-destructive">
          {t(helpError)}
        </p>{/if}
    {:else}
      <p
        role="status"
        class="rounded-lg border bg-background p-4 text-muted-foreground"
      >
        {t("deps.empty")}
      </p>
    {/if}
  </div>
</section>
