<script lang="ts">
  import {
    outputSummary,
    processingDescription,
    profileLabel,
    type DownloadChoice,
    type DownloadProfile,
  } from "$lib/download-profiles";
  import { backendMessage, backendNotice, t } from "$lib/i18n.svelte";
  let {
    choices,
    selectedProfile,
    onselect,
  }: {
    choices: DownloadChoice[];
    selectedProfile: DownloadProfile | null;
    onselect: (profile: DownloadProfile) => void;
  } = $props();
  const selected = $derived(
    choices?.find((choice) => choice.profile === selectedProfile)?.intent,
  );
</script>

<fieldset class="mt-6 min-w-0 border-t pt-4">
  <legend class="font-medium">{t("output.legend")}</legend>
  <p class="mt-2 text-xs leading-relaxed text-muted-foreground">
    {t("output.help")}
  </p>
  {#if !choices?.length}
    <p class="mt-3 text-sm text-muted-foreground">
      {t("output.unavailable")}
    </p>
  {:else}
    <div class="mt-4 grid min-w-0 gap-3">
      {#each choices as choice (choice.profile)}
        <label
          class="flex min-w-0 items-start gap-3 rounded-lg border p-3 text-sm"
        >
          <input
            class="mt-1 shrink-0 accent-primary"
            type="radio"
            name="output-profile"
            value={choice.profile}
            checked={choice.profile === selectedProfile}
            disabled={!choice.intent}
            onchange={() => onselect(choice.profile)}
            aria-describedby={`output-${choice.profile}`}
          />
          <span class="min-w-0 [overflow-wrap:anywhere]">
            <span class="font-medium">{profileLabel(choice)}</span>
            <span
              id={`output-${choice.profile}`}
              class="mt-1 block text-xs leading-relaxed text-muted-foreground"
            >
              {#if choice.intent?.alternatives[0]}
                {outputSummary(choice.intent.alternatives[0])}<br
                />{processingDescription(choice.intent.alternatives[0])}
              {:else}
                {choice.error
                  ? backendMessage("plan", choice.error)
                  : t("output.choiceUnavailable")}
              {/if}
            </span>
          </span>
        </label>
      {/each}
    </div>
    {#if selected}
      <div
        role="status"
        class="mt-4 rounded-lg border bg-background p-3 text-xs leading-relaxed [overflow-wrap:anywhere]"
      >
        <p class="font-medium">
          {t("output.selected", {
            summary: outputSummary(selected.alternatives[0]),
          })}
        </p>
        <p class="mt-1">{processingDescription(selected.alternatives[0])}</p>
        {#if selected.notice}<p class="mt-2">
            {backendNotice(selected.notice)}
          </p>{/if}
        {#if selected.alternatives.length > 1}
          <p class="mt-2">
            {t("output.alternatives")}
          </p>
          <ol class="mt-1 list-inside list-decimal space-y-1">
            {#each selected.alternatives.slice(1) as alternative (alternative.formatIds.join("+"))}
              <li>
                {outputSummary(alternative)} — {processingDescription(
                  alternative,
                )}
              </li>
            {/each}
          </ol>
        {/if}
        <p class="mt-2">
          {t("output.sizeNote")}
        </p>
      </div>
    {/if}
  {/if}
</fieldset>
