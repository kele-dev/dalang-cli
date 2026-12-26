<script lang="ts">
  // The language of the app: first in Settings and at the top of the first-run window.
  import { errorText } from "./api";
  import { lang, type Lang } from "./i18n";
  import { store } from "./store.svelte";

  let error: string | null = $state(null);

  async function choose(select: HTMLSelectElement) {
    error = null;
    try {
      await store.saveSettings({ language: select.value as Lang });
    } catch (e) {
      error = errorText(e);
    }
    // A failed save leaves the old language.
    select.value = lang();
  }
</script>

<label class="language">
  <span>Language / Bahasa</span>
  <select value={lang()} onchange={(e) => choose(e.currentTarget)}>
    <option value="en">English</option>
    <option value="id">Bahasa Indonesia</option>
  </select>
</label>
{#if error}<p class="bad" role="alert">{error}</p>{/if}

<style>
  .language { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; margin-bottom: 20px; }
</style>
