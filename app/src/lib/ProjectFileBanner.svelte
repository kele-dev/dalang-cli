<script lang="ts">
  // The question about a folder's mandor.json. Its commands come from the repository,
  // so nothing in it is used until the user presses Pakai.
  import { errorText, writeModeLabel } from "./api";
  import { store } from "./store.svelte";

  let busy = $state<"use" | "ignore" | null>(null);
  let failed = $state<string | null>(null);

  const file = $derived(store.projectFile);

  async function answer(useIt: boolean) {
    busy = useIt ? "use" : "ignore";
    failed = null;
    try {
      await store.answerProjectFile(useIt);
    } catch (e) {
      failed = errorText(e);
    } finally {
      busy = null;
    }
  }
</script>

{#if file}
  <div class="banner" role="region" aria-label="mandor.json">
    {#if file.error}
      <p><code>mandor.json</code> di folder ini tidak bisa dipakai: {file.error}.</p>
    {:else}
      <p>Folder ini punya <code>mandor.json</code> dengan saran untuk tugas yang menulis:</p>
      <dl>
        {#if file.setup}
          <dt>Persiapan</dt>
          <dd><code>{file.setup}</code> <span class="muted">jalan di salinan repo sebelum agen mulai</span></dd>
        {/if}
        {#if file.check}
          <dt>Cek</dt>
          <dd><code>{file.check}</code> <span class="muted">jalan setelah agen selesai</span></dd>
        {/if}
        {#if file.mode}
          <dt>Mode</dt>
          <dd>{writeModeLabel(file.mode)}</dd>
        {/if}
      </dl>
      <p class="muted small">
        Perintahnya berasal dari repo, jadi Mandor baru memakainya kalau kamu setuju. Bisa diubah lagi dengan
        <code>/setup</code>, <code>/cek</code> dan Shift+Tab.
      </p>
    {/if}
    {#if failed}<p class="bad small">{failed}</p>{/if}
    <div class="actions">
      {#if !file.error}
        <button class="small primary" disabled={busy !== null} onclick={() => answer(true)}>
          {busy === "use" ? "Memakai…" : "Pakai"}
        </button>
      {/if}
      <button class="small" disabled={busy !== null} onclick={() => answer(false)}>
        {busy === "ignore" ? "Menyimpan…" : "Abaikan"}
      </button>
    </div>
  </div>
{/if}

<style>
  .banner {
    margin: 14px 0;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--accent);
    border-radius: var(--radius);
    background: var(--panel);
    font-size: var(--text-sm);
  }
  p { margin: 0 0 6px; }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 4px 12px; margin: 6px 0 8px; }
  dt { color: var(--muted); }
  dd { margin: 0; }
  .actions { display: flex; gap: 8px; margin-top: 6px; }
  .bad { color: var(--bad); }
  .small { font-size: var(--text-xs); }
</style>
