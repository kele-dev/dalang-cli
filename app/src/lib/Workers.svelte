<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, type Detection } from "./api";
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

  onMount(load);
</script>

<div class="page">
  <div class="bar">
    <p class="muted">
      Mandor mencari CLI di PATH, mengecek apakah API key ada di environment atau Credential Manager
      tanpa membaca isinya, dan hanya melihat apakah file login CLI ada. Mode login ditandai menurut
      tabel ToS.
    </p>
    <button onclick={load} disabled={loading}>{loading ? "Memeriksa…" : "Periksa lagi"}</button>
  </div>
  {#if error}<p class="bad">{error}</p>{/if}
  {#if detection}
    <WorkerTable report={detection.report} {detection} />
  {/if}
</div>

<style>
  .bar { display: flex; align-items: flex-start; gap: 16px; justify-content: space-between; }
  .bar p { margin: 0 0 12px; max-width: 680px; }
</style>
