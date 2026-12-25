<script lang="ts">
  // The Pekerja tab of the right panel: running and queued tasks of every folder.
  import { authLabel, CLI_NAMES, folderName, taskAgentLabel, type CliId } from "./api";
  import { store } from "./store.svelte";
  import { taskStatus } from "./tasks";
  import Badge from "./ui/Badge.svelte";

  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 5000);
    return () => clearInterval(t);
  });

  const live = $derived(
    store.liveAll().map((t) => ({
      t,
      s: taskStatus(
        t.phase,
        null,
        store.allEntries[t.project]?.find((e) => e.task_id === t.task_id)?.created,
        now,
        store.pendingApprovals(t.task_id).length > 0,
      ),
    })),
  );
</script>

<div class="body">
  {#if !live.length}
    <p class="muted">Tidak ada tugas yang berjalan atau antre.</p>
  {:else}
    {#each live as { t, s } (t.task_id)}
      <div class="row">
        <div class="top">
          <Badge tone={s.tone} dot={t.phase === "running"}>{s.label}</Badge>
          <code>{taskAgentLabel(t)}</code>
          <span class="muted small">{CLI_NAMES[t.cli as CliId] ?? t.cli_name} · {authLabel(t.auth)}</span>
          <span class="spacer"></span>
          <button class="small danger" onclick={() => store.cancel(t.task_id)}>Batalkan</button>
        </div>
        <button class="goal" title={t.goal} onclick={() => store.selectTask(t.project, t.task_id)}>
          <span class="muted">{folderName(t.project)} ·</span> {t.goal}
        </button>
      </div>
    {/each}
  {/if}
  <div class="foot muted small">
    {#if store.counts.paused}<span class="warn">Antrean dijeda dari tray.</span>{/if}
    CLI yang terpasang dan mode login ada di
    <button class="link" onclick={() => (store.view = "workers")}>halaman Pekerja</button>, token di
    <button class="link" onclick={() => (store.view = "usage")}>halaman Pemakaian</button>.
  </div>
</div>

<style>
  .body { padding: 12px; overflow: auto; flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 10px; }
  .row { border: 1px solid var(--line); border-radius: var(--radius); padding: 8px 10px; background: var(--panel); }
  .top { display: flex; gap: 8px; align-items: center; }
  .spacer { flex: 1; }
  .goal {
    display: block;
    width: 100%;
    margin-top: 4px;
    background: transparent;
    border: none;
    padding: 0;
    text-align: left;
    font-size: var(--text-sm);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .goal:hover:not(:disabled) { color: var(--accent); }
  .foot { margin-top: auto; }
  .link { background: transparent; border: none; padding: 0; color: var(--accent); font-size: inherit; }
  .small { font-size: var(--text-xs); }
</style>
