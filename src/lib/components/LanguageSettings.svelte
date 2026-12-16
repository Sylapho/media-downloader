<script lang="ts">
  import { i18n, locales, t, type Locale } from "$lib/i18n.svelte";

  function select(code: Locale) {
    i18n.locale = code;
  }
</script>

<section
  aria-labelledby="language-heading"
  class="mb-5 flex flex-wrap items-center justify-between gap-3 rounded-xl border bg-card px-5 py-4"
>
  <div class="min-w-0">
    <h2 id="language-heading" class="font-medium">
      {t("settings.language.heading")}
    </h2>
    <p id="language-help" class="mt-1 text-xs text-muted-foreground">
      {t("settings.language.description")}
    </p>
  </div>
  <fieldset
    class="flex gap-1 rounded-lg border bg-background p-1"
    aria-describedby="language-help"
  >
    <legend class="sr-only">{t("settings.language.label")}</legend>
    {#each locales as option (option.code)}
      <label
        class={[
          "flex cursor-pointer items-center gap-2 rounded-md px-3 py-1.5 text-sm has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2 has-[:focus-visible]:outline-ring",
          i18n.locale === option.code
            ? "bg-primary text-primary-foreground"
            : "text-foreground hover:bg-secondary",
        ]}
      >
        <input
          class="sr-only"
          type="radio"
          name="interface-language"
          value={option.code}
          checked={i18n.locale === option.code}
          onchange={() => select(option.code)}
        />
        <span class="font-mono text-xs uppercase" aria-hidden="true"
          >{option.code}</span
        >
        <span lang={option.code}>{option.label}</span>
      </label>
    {/each}
  </fieldset>
</section>
