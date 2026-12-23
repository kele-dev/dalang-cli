<script lang="ts">
  import { onMount } from "svelte";
  import { formatBytes, updater } from "./updater.svelte";

  onMount(() => updater.start());

  const u = $derived(updater.banner);
  const percent = $derived(
    updater.total ? Math.min(100, Math.round((updater.downloaded / updater.total) * 100)) : null,
  );
</script>

{#if u}
  <div class="update" role="status">
    <div class="text">
      <strong>Mandor {u.version} tersedia</strong>
      <span class="muted">Kamu memakai {u.current}.</span>
      {#if updater.installing}
        <span class="muted">
          {#if percent !== null}
            Mengunduh {percent}% ({formatBytes(updater.downloaded)} dari {formatBytes(updater.total ?? 0)}).
          {:else if updater.downloaded > 0}
            Mengunduh {formatBytes(updater.downloaded)}.
          {:else}
            Mulai mengunduh.
          {/if}
          Setelah itu Mandor menutup, memasang update, lalu terbuka lagi.
        </span>
      {/if}
      {#if updater.error}<span class="bad">{updater.error}</span>{/if}
      {#if u.notes && !updater.installing}
        <details>
          <summary>Apa yang baru</summary>
          <pre>{u.notes}</pre>
        </details>
      {/if}
    </div>
    <div class="actions">
      <button class="small" onclick={() => updater.later()} disabled={updater.installing}>Nanti</button>
      <button class="small primary" onclick={() => updater.install()} disabled={updater.installing}>
        {updater.installing ? "Memasang…" : "Update sekarang"}
      </button>
    </div>
  </div>
{/if}

<style>
  .update {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    padding: 8px 16px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
    border-left: 3px solid var(--accent);
  }
  .text { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .actions { display: flex; gap: 6px; flex-shrink: 0; }
  details { margin-top: 4px; }
  summary { cursor: pointer; color: var(--muted); font-size: 12px; }
  pre {
    white-space: pre-wrap;
    font-family: inherit;
    margin: 4px 0 0;
    max-height: 160px;
    overflow: auto;
  }
</style>
