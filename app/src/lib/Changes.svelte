<script lang="ts">
  // The changes of a task that wrote: files with their diff, the accept check, and the
  // buttons Terapkan, Buang and Undo.
  import { api, errorText, type ChangeAction, type HoldReason, type WriteOutcome } from "./api";
  import { store } from "./store.svelte";

  let { taskId, write, openDiff = false }: { taskId: string; write: WriteOutcome; openDiff?: boolean } =
    $props();

  let showDiff = $state(false);
  let patch: string | null = $state(null);
  let patchCut = $state(false);
  let busy = $state(false);
  let error: string | null = $state(null);
  let openFiles: Record<string, boolean> = $state({});

  const STATE: Record<string, string> = {
    no_changes: "tidak ada file yang diubah",
    pending: "menunggu kamu",
    applied: "sudah diterapkan ke foldermu",
    conflict: "belum bisa diterapkan",
    discarded: "dibuang",
    undone: "dibatalkan dengan undo",
  };

  const HELD: Record<HoldReason, string> = {
    manual_mode: "Mode tulis dengan persetujuan: perubahan menunggu kamu.",
    test_task: "Perubahan dari penguji tidak diterapkan otomatis. Terapkan sendiri kalau perlu.",
    worker_failed: "Pekerja tidak selesai dengan baik, jadi perubahannya ditahan.",
    accept_failed: "Cek gagal, jadi perubahannya ditahan.",
    out_of_scope: "Ada file yang diubah di luar scope, jadi perubahannya ditahan.",
  };

  const outside = $derived(write.files.filter((f) => !f.in_scope));
  const canApply = $derived(["pending", "conflict", "undone"].includes(write.state));
  const canDiscard = $derived(canApply);
  const canUndo = $derived(write.state === "applied");

  $effect(() => {
    if (openDiff && !showDiff) void toggleDiff();
  });

  async function toggleDiff() {
    showDiff = !showDiff;
    if (showDiff && patch === null) {
      try {
        const v = await api.taskChanges(taskId);
        patch = v?.patch ?? "";
        patchCut = v?.patch_cut ?? false;
      } catch (e) {
        error = errorText(e);
      }
    }
  }

  /** The patch split per file, keyed by the path after "b/" (or "a/" for a delete). */
  const perFile = $derived.by(() => {
    const map: Record<string, string[]> = {};
    if (!patch) return map;
    let current: string | null = null;
    for (const line of patch.split("\n")) {
      const head = /^diff --git a\/(.+?) b\/(.+)$/.exec(line);
      if (head) {
        current = head[2] ?? head[1] ?? null;
        if (current) map[current] = [];
        continue;
      }
      if (current && !/^(index |--- |\+\+\+ |new file mode|deleted file mode|similarity|old mode|new mode)/.test(line)) {
        map[current]!.push(line);
      }
    }
    return map;
  });

  function lineClass(l: string): string {
    if (l.startsWith("+")) return "add";
    if (l.startsWith("-")) return "del";
    if (l.startsWith("@@")) return "hunk";
    return "";
  }

  async function run(action: ChangeAction) {
    if (action === "apply_force") {
      const ok = window.confirm(
        `${outside.length} file ada di luar scope:\n${outside.map((f) => f.path).join("\n")}\n\nTetap terapkan semua?`,
      );
      if (!ok) return;
    }
    if (action === "discard" && !window.confirm("Buang perubahan ini? Patch-nya tetap tersimpan di folder data Mandor.")) {
      return;
    }
    busy = true;
    error = null;
    try {
      await store.act(taskId, action);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  function changeMark(c: string) {
    return c === "added" ? "A" : c === "deleted" ? "D" : "M";
  }
</script>

{#if write.files.length || write.accept}
  <div class="changes">
    <div class="row">
      <strong>Perubahan</strong>
      <span class={["badge", write.state]}>{STATE[write.state] ?? write.state}</span>
      {#if write.files.length}
        <button class="small link" onclick={toggleDiff}>{showDiff ? "Sembunyikan diff" : "Lihat diff"}</button>
      {/if}
      <span class="actions">
        {#if canApply}
          {#if outside.length}
            <button class="small" disabled={busy} onclick={() => run("apply_force")}>Terapkan semua</button>
          {:else}
            <button class="small primary" disabled={busy} onclick={() => run("apply")}>Terapkan</button>
          {/if}
        {/if}
        {#if canDiscard}
          <button class="small danger" disabled={busy} onclick={() => run("discard")}>Buang</button>
        {/if}
        {#if canUndo}
          <button class="small" disabled={busy} onclick={() => run("undo")}>Undo</button>
        {/if}
      </span>
    </div>

    {#if write.held && write.state === "pending"}<div class="muted">{HELD[write.held]}</div>{/if}
    {#if write.state === "conflict"}
      <div class="warn">
        Foldermu berubah di tempat yang sama sejak tugas ini mulai, jadi tidak ada yang ditimpa. Rapikan
        dulu bagian yang bentrok, lalu tekan Terapkan lagi, atau Buang.
      </div>
    {/if}
    {#if write.scope.length}<div class="muted small">Scope: <code>{write.scope.join(", ")}</code></div>{/if}

    {#if write.files.length}
      <div class="files mono">
        {#each write.files as f (f.path)}
          <div>
            <button class="file" onclick={() => { if (!showDiff) void toggleDiff(); openFiles[f.path] = !openFiles[f.path]; }}>
              <span class={["mark", f.change]}>{changeMark(f.change)}</span>
              <span>{f.path}</span>
              {#if f.additions != null}
                <span class="add">+{f.additions}</span><span class="del">-{f.deletions}</span>
              {:else}
                <span class="muted">biner</span>
              {/if}
              {#if !f.in_scope}<span class="bad">di luar scope</span>{/if}
            </button>
            {#if showDiff && (openFiles[f.path] ?? write.files.length <= 3) && perFile[f.path]}
              <pre class="diff">{#each perFile[f.path] ?? [] as l, i (i)}<span class={lineClass(l)}>{l}
</span>{/each}</pre>
            {/if}
          </div>
        {/each}
        {#if showDiff && patchCut}<div class="muted small">Diff dipotong di 512 KB. Lihat semuanya dengan <code>mandor diff {taskId}</code>.</div>{/if}
      </div>
    {/if}

    {#if write.accept}
      <details class="accept">
        <summary class={write.accept.passed ? "ok" : "bad"}>
          Cek <code>{write.accept.command}</code>
          {write.accept.passed ? "lulus" : write.accept.timed_out ? "dihentikan karena terlalu lama" : `gagal (kode ${write.accept.exit_code ?? "?"})`}
          · {(write.accept.duration_ms / 1000).toFixed(1)} dtk
        </summary>
        {#if write.accept.output_tail}<pre class="tail">{write.accept.output_tail}</pre>{/if}
      </details>
    {/if}

    {#if write.note && write.state !== "conflict"}<div class="muted small">{write.note}</div>{/if}
    {#if error}<div class="bad">{error}</div>{/if}
  </div>
{/if}

<style>
  .changes { margin: 8px 0; padding: 8px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .actions { margin-left: auto; display: flex; gap: 6px; }
  .badge { font-size: 12px; padding: 1px 8px; border-radius: 10px; border: 1px solid var(--line); color: var(--muted); }
  .badge.applied { color: var(--ok); border-color: var(--ok); }
  .badge.pending { color: var(--warn); border-color: var(--warn); }
  .badge.conflict { color: var(--bad); border-color: var(--bad); }
  .files { margin-top: 6px; font-size: 12px; }
  .file { display: flex; gap: 8px; width: 100%; text-align: left; background: transparent; border: none; padding: 2px 0; }
  .mark { width: 12px; color: var(--muted); }
  .mark.added { color: var(--ok); }
  .mark.deleted { color: var(--bad); }
  .add { color: var(--ok); }
  .del { color: var(--bad); }
  .hunk { color: var(--accent); }
  .diff {
    margin: 2px 0 8px 20px;
    padding: 6px 8px;
    background: var(--panel-2);
    border-radius: 6px;
    overflow: auto;
    max-height: 420px;
    font-size: 12px;
    line-height: 1.45;
  }
  .diff span { display: block; white-space: pre; }
  .accept { margin-top: 6px; font-size: 13px; }
  .accept summary { cursor: pointer; }
  .accept summary.ok { color: var(--ok); }
  .accept summary.bad { color: var(--bad); }
  .tail { margin: 4px 0; padding: 6px 8px; background: var(--panel-2); border-radius: 6px; overflow: auto; max-height: 260px; font-size: 12px; white-space: pre-wrap; }
  .small { font-size: 12px; padding: 2px 8px; }
  .link { background: transparent; border-color: transparent; color: var(--accent); }
</style>
