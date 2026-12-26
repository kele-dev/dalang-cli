<script lang="ts">
  import { untrack } from "svelte";
  import { api, errorText, type Detection } from "./api";
  import { lang, t } from "./i18n";
  import WorkerTable from "./WorkerTable.svelte";

  let detection: Detection | null = $state(null);
  let error: string | null = $state(null);
  let loading = $state(false);

  async function load() {
    loading = true;
    error = null;
    try {
      detection = await api.detect();
    } catch (e) {
      error = errorText(e);
    } finally {
      loading = false;
    }
  }

  // Again in a new language: the texts of the login modes come from Rust.
  $effect(() => {
    void lang();
    untrack(() => void load());
  });
</script>

<div class="page">
  <div class="bar">
    <p class="muted">
      {t(
        "Mandor looks for the CLIs on PATH, checks whether an API key is in the environment or in Credential Manager without reading it, and only looks whether a CLI's login file exists. Login modes are marked according to the ToS table.",
        "Mandor mencari CLI di PATH, mengecek apakah API key ada di environment atau Credential Manager tanpa membaca isinya, dan hanya melihat apakah file login CLI ada. Mode login ditandai menurut tabel ToS.",
      )}
    </p>
    <button onclick={load} disabled={loading}>{loading ? t("Checking…", "Memeriksa…") : t("Check again", "Periksa lagi")}</button>
  </div>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if detection}
    <WorkerTable report={detection.report} {detection} />
  {/if}
</div>

<style>
  .bar { display: flex; align-items: flex-start; gap: 16px; justify-content: space-between; }
  .bar p { margin: 0 0 12px; max-width: 680px; }
</style>
