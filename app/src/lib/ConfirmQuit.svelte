<script lang="ts">
  import { api } from "./api";
  import { counted, t } from "./i18n";
  import { store } from "./store.svelte";
  import { modal } from "./ui/modal";

  let quitting = $state(false);

  async function quit() {
    quitting = true;
    await api.quitApp();
  }
</script>

<div class="modal-back">
  <div
    class="modal small"
    role="dialog"
    aria-modal="true"
    aria-labelledby="confirm-quit-title"
    {@attach (node) => modal(node, { onEscape: () => (store.confirmQuit = false) })}
  >
    <h2 id="confirm-quit-title">{t("Quit Mandor?", "Keluar dari Mandor?")}</h2>
    <p>
      {t(
        `${counted(store.counts.running, "task is", "tasks are")} running and ${store.counts.queued} queued. If you quit, Mandor cancels all of them and stops their process trees. The output so far is kept.`,
        `${store.counts.running} tugas berjalan dan ${store.counts.queued} antre. Kalau keluar, Mandor membatalkan semuanya dan menghentikan pohon prosesnya. Keluaran sejauh ini tetap tersimpan.`,
      )}
    </p>
    <div class="actions">
      <button data-autofocus onclick={() => (store.confirmQuit = false)} disabled={quitting}>{t("Do not quit", "Jangan keluar")}</button>
      <button class="danger" onclick={quit} disabled={quitting}>
        {quitting ? t("Cancelling…", "Membatalkan…") : t("Cancel tasks and quit", "Batalkan tugas dan keluar")}
      </button>
    </div>
  </div>
</div>

<style>
  .small { width: min(480px, calc(100vw - 48px)); }
  .actions { display: flex; justify-content: flex-end; gap: 8px; }
</style>
