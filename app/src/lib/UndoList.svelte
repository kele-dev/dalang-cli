<script lang="ts">
  // The undo list of the open folder: tasks whose changes are applied, newest first.
  // Opened with /undo or by pressing Esc twice.
  import { errorText, taskAgentLabel, type WriteOutcome } from "./api";
  import { counted, t } from "./i18n";
  import { store } from "./store.svelte";

  let items: [string, WriteOutcome][] = $state([]);
  let loading = $state(true);
  let error: string | null = $state(null);
  let busy: string | null = $state(null);

  async function load() {
    loading = true;
    try {
      items = await store.undoable();
    } catch (e) {
      error = errorText(e);
    } finally {
      loading = false;
    }
  }
  void load();

  const goalOf = (id: string) => store.entries.find((e) => e.task_id === id);

  async function undo(id: string) {
    busy = id;
    error = null;
    try {
      await store.act(id, "undo");
      await load();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = null;
    }
  }
</script>


<div class="undo">
  <div class="head">
    <strong>Undo</strong>
    <span class="muted">{t("applied changes of this folder, newest first", "perubahan yang sudah diterapkan di folder ini, terbaru di atas")}</span>
    <button class="small right" onclick={() => (store.showUndo = false)}>{t("Close (Esc)", "Tutup (Esc)")}</button>
  </div>
  {#if loading}
    <div class="muted">{t("Loading…", "Memuat…")}</div>
  {:else if !items.length}
    <div class="muted">{t("No changes have been applied in this conversation yet.", "Belum ada perubahan yang diterapkan di percakapan ini.")}</div>
  {:else}
    {#each items as [id, w] (id)}
      <div class="item">
        <code>{goalOf(id) ? taskAgentLabel(goalOf(id)!) : "?"}</code>
        <span class="goal">{goalOf(id)?.goal ?? id}</span>
        <span class="muted small">{t(counted(w.files.length, "file", "files"), `${w.files.length} file`)}</span>
        <button class="small" disabled={busy !== null} onclick={() => undo(id)}>
          {busy === id ? t("Undoing…", "Membatalkan…") : "Undo"}
        </button>
      </div>
    {/each}
    <div class="muted small">
      {t(
        "Undo is safest from the newest one. If the files changed again, Mandor changes nothing and tells you.",
        "Undo paling aman dimulai dari yang terbaru. Kalau file-nya sudah berubah lagi, Mandor tidak mengubah apa pun dan memberi tahu kamu.",
      )}
    </div>
  {/if}
  {#if error}<div class="bad" role="alert">{error}</div>{/if}
</div>

<style>
  .undo { border-top: 1px solid var(--line); padding: 8px 16px; background: var(--panel-2); max-height: 40vh; overflow: auto; }
  .head { display: flex; gap: 8px; align-items: center; margin-bottom: 6px; }
  .right { margin-left: auto; }
  .item { display: flex; gap: 8px; align-items: center; padding: 3px 0; font-size: 13px; }
  .goal { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 12px; padding: 2px 8px; }
</style>
