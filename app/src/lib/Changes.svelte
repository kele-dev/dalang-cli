<script lang="ts">
  // The "file berubah" card under a task that wrote: how many files and lines changed, a
  // compact folder tree, the accept check, and Terapkan, Buang and Undo. The diff itself
  // opens in the right panel.
  import type { FileDiff, HoldReason, WriteOutcome } from "./api";
  import ChangeActions from "./ChangeActions.svelte";
  import { store } from "./store.svelte";
  import { diffStat, fileTree } from "./tasks";
  import Badge from "./ui/Badge.svelte";
  import Icon from "./ui/Icon.svelte";

  let { taskId, write }: { taskId: string; write: WriteOutcome } = $props();

  /** Rows of the tree shown before "lainnya". */
  const TREE_ROWS = 8;
  let showAll = $state(false);

  const STATE: Record<string, { label: string; tone: "ok" | "warn" | "bad" | "muted" }> = {
    no_changes: { label: "tidak ada file yang diubah", tone: "muted" },
    pending: { label: "menunggu kamu", tone: "warn" },
    applied: { label: "sudah diterapkan", tone: "ok" },
    conflict: { label: "belum bisa diterapkan", tone: "bad" },
    discarded: { label: "dibuang", tone: "muted" },
    undone: { label: "dibatalkan dengan undo", tone: "muted" },
  };

  const HELD: Record<HoldReason, string> = {
    manual_mode: "Mode tulis dengan persetujuan: perubahan menunggu kamu.",
    test_task: "Perubahan dari penguji tidak diterapkan otomatis. Terapkan sendiri kalau perlu.",
    worker_failed: "Pekerja tidak selesai dengan baik, jadi perubahannya ditahan.",
    accept_failed: "Cek gagal, jadi perubahannya ditahan.",
    out_of_scope: "Ada file yang diubah di luar scope, jadi perubahannya ditahan.",
  };

  const stat = $derived(diffStat(write.files));
  const tree = $derived(fileTree(write.files));
  const rows = $derived(showAll ? tree : tree.slice(0, TREE_ROWS));
  const badge = $derived(STATE[write.state] ?? { label: write.state, tone: "muted" as const });
  const focused = $derived(store.panelOpen && store.panelTab === "diff" && store.focusTask === taskId);

  function changeMark(c: FileDiff["change"]) {
    return c === "added" ? "A" : c === "deleted" ? "D" : "M";
  }
</script>

{#snippet fileRow(f: FileDiff, name: string, depth: number)}
  <button class="file" style:padding-left="{depth * 14 + 4}px" onclick={() => store.openDiff(taskId, f.path)} title={f.path}>
    <span class={["mark", f.change]}>{changeMark(f.change)}</span>
    <span class="name">{name}</span>
    {#if !f.in_scope}<span class="bad">di luar scope</span>{/if}
    <span class="spacer"></span>
    {#if f.additions != null}
      <span class="add">+{f.additions}</span><span class="del">−{f.deletions}</span>
    {:else}
      <span class="muted">biner</span>
    {/if}
  </button>
{/snippet}

{#if write.files.length || write.accept || write.setup}
  <div class={["card", { focused }]}>
    <div class="row">
      <strong>{stat.files ? `${stat.files} file berubah` : "Tidak ada file berubah"}</strong>
      {#if stat.files}
        <span class="mono stat"><span class="add">+{stat.additions}</span><span class="del">−{stat.deletions}</span></span>
      {/if}
      <Badge tone={badge.tone}>{badge.label}</Badge>
      <span class="spacer"></span>
      {#if stat.files}
        <button class="small ghost open" onclick={() => store.openDiff(taskId)} title="Buka diff di panel kanan">
          <Icon name="diff" size={14} /> Buka diff
        </button>
      {/if}
      <ChangeActions {taskId} {write} />
    </div>

    {#if write.held && write.state === "pending"}<div class="muted line">{HELD[write.held]}</div>{/if}
    {#if write.state === "conflict"}
      <div class="warn line">
        Foldermu berubah di tempat yang sama sejak tugas ini mulai, jadi tidak ada yang ditimpa. Rapikan
        dulu bagian yang bentrok, lalu tekan Terapkan lagi, atau Buang.
      </div>
    {/if}
    {#if write.scope.length}<div class="muted line">Scope: <code>{write.scope.join(", ")}</code></div>{/if}

    {#if tree.length}
      <div class="tree mono">
        {#each rows as r, i (i)}
          {#if r.file}
            {@render fileRow(r.file, r.name, r.depth)}
          {:else}
            <div class="dir muted" style:padding-left="{r.depth * 14 + 4}px">
              <Icon name="folder" size={13} />{r.name}
            </div>
          {/if}
        {/each}
        {#if tree.length > TREE_ROWS}
          <button class="small ghost more" onclick={() => (showAll = !showAll)}>
            {showAll ? "Ringkas" : `${tree.length - TREE_ROWS} baris lainnya`}
          </button>
        {/if}
      </div>
    {/if}

    {#each [{ label: "Persiapan", o: write.setup }, { label: "Cek", o: write.accept }] as c (c.label)}
      {#if c.o}
        <details class="accept">
          <summary class={c.o.passed ? "ok" : "bad"}>
            {c.label} <code>{c.o.command}</code>
            {c.o.passed ? "lulus" : c.o.timed_out ? "dihentikan karena terlalu lama" : `gagal (kode ${c.o.exit_code ?? "?"})`}
            · {(c.o.duration_ms / 1000).toFixed(1)} dtk
          </summary>
          {#if c.o.output_tail}<pre class="tail">{c.o.output_tail}</pre>{/if}
        </details>
      {/if}
    {/each}

    {#if write.note && write.state !== "conflict"}<div class="muted line">{write.note}</div>{/if}
  </div>
{/if}

<style>
  .card {
    margin: 10px 0 4px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--panel);
  }
  .card.focused { border-color: var(--accent); }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .spacer { flex: 1; }
  .stat { font-size: var(--text-sm); }
  .open { display: inline-flex; align-items: center; gap: 5px; color: var(--accent); }
  .line { margin-top: 6px; font-size: var(--text-sm); }
  .tree { margin-top: 8px; font-size: var(--text-xs); border-top: 1px solid var(--line); padding-top: 6px; }
  .file, .dir { display: flex; gap: 8px; align-items: center; width: 100%; min-height: 22px; }
  .file {
    text-align: left;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 4px;
    padding-top: 0;
    padding-bottom: 0;
    padding-right: 4px;
  }
  .file:hover:not(:disabled) { background: var(--panel-2); border-color: transparent; }
  .dir { gap: 5px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mark { width: 12px; color: var(--muted); flex: none; }
  .mark.added { color: var(--ok); }
  .mark.deleted { color: var(--bad); }
  .add { color: var(--ok); }
  .del { color: var(--bad); margin-left: 6px; }
  .more { margin-top: 2px; color: var(--muted); }
  .accept { margin-top: 8px; font-size: var(--text-sm); }
  .accept summary { cursor: pointer; }
  .accept summary.ok { color: var(--ok); }
  .accept summary.bad { color: var(--bad); }
  .tail {
    margin: 4px 0;
    padding: 6px 8px;
    background: var(--panel-2);
    border-radius: var(--radius-sm);
    overflow: auto;
    max-height: 260px;
    font-size: 12px;
    white-space: pre-wrap;
  }
</style>
