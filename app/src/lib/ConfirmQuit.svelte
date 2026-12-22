<script lang="ts">
  import { api } from "./api";
  import { store } from "./store.svelte";

  let quitting = $state(false);

  async function quit() {
    quitting = true;
    await api.quitApp();
  }
</script>

<div class="modal-back">
  <div class="modal small">
    <h2>Keluar dari Mandor?</h2>
    <p>
      {store.counts.running} tugas berjalan dan {store.counts.queued} antre. Kalau keluar, Mandor
      membatalkan semuanya dan menghentikan pohon prosesnya. Keluaran sejauh ini tetap tersimpan.
    </p>
    <div class="actions">
      <button onclick={() => (store.confirmQuit = false)} disabled={quitting}>Jangan keluar</button>
      <button class="danger" onclick={quit} disabled={quitting}>
        {quitting ? "Membatalkan…" : "Batalkan tugas dan keluar"}
      </button>
    </div>
  </div>
</div>

<style>
  .small { width: min(480px, calc(100vw - 48px)); }
  .actions { display: flex; justify-content: flex-end; gap: 8px; }
</style>
