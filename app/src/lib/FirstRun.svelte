<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, type Detection } from "./api";
  import { store } from "./store.svelte";
  import WorkerTable from "./WorkerTable.svelte";

  let detection: Detection | null = $state(null);
  let error: string | null = $state(null);

  onMount(async () => {
    try {
      detection = await api.detect();
    } catch (e) {
      error = errorText(e);
    }
  });

  async function done(next: "teams" | "settings" | "conversation") {
    try {
      if (store.info) {
        const settings = await api.saveSettings({ ...store.info.settings, first_run_done: true });
        store.info.settings = settings;
      }
    } catch (e) {
      store.error = errorText(e);
    }
    store.showFirstRun = false;
    store.view = next;
    if (next === "teams") store.editTeam = "new:claude-codex";
  }
</script>

<div class="modal-back">
  <div class="modal">
    <h1>Selamat datang di Mandor</h1>
    <p class="muted">
      Ini CLI yang Mandor temukan di komputermu. Tiap pasangan CLI dan mode login ditandai boleh atau
      ditolak menurut tabel ToS. Mandor tidak membaca isi kredensial apa pun, dan login langganan
      Claude tidak pernah dibaca atau disimpan.
    </p>
    {#if error}<p class="bad">{error}</p>{/if}
    {#if detection}
      <WorkerTable report={detection.report} {detection} />
    {:else if !error}
      <p class="muted">Memeriksa…</p>
    {/if}
    <p>
      Langkah berikutnya: susun Tim (agen utama dan sampai tiga agen pembantu), lalu buka folder
      proyek. Kalau butuh API key, simpan di Pengaturan.
    </p>
    <div class="actions">
      <button onclick={() => done("settings")}>Simpan API key dulu</button>
      <button onclick={() => done("conversation")}>Nanti saja</button>
      <button class="primary" onclick={() => done("teams")}>Susun Tim</button>
    </div>
  </div>
</div>

<style>
  .actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
</style>
