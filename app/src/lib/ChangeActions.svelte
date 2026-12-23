<script lang="ts">
  // Terapkan, Buang and Undo for a task's changes. Used on the card in the conversation
  // and in the Diff panel.
  import { errorText, type ChangeAction, type WriteOutcome } from "./api";
  import { store } from "./store.svelte";

  let { taskId, write }: { taskId: string; write: WriteOutcome } = $props();

  let busy = $state(false);
  let error: string | null = $state(null);

  const outside = $derived(write.files.filter((f) => !f.in_scope));
  const canApply = $derived(["pending", "conflict", "undone"].includes(write.state));
  const canUndo = $derived(write.state === "applied");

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
</script>

{#if canApply || canUndo}
  <span class="actions">
    {#if canApply}
      {#if outside.length}
        <button class="small" disabled={busy} onclick={() => run("apply_force")}>Terapkan semua</button>
      {:else}
        <button class="small primary" disabled={busy} onclick={() => run("apply")}>Terapkan</button>
      {/if}
      <button class="small danger" disabled={busy} onclick={() => run("discard")}>Buang</button>
    {/if}
    {#if canUndo}
      <button class="small" disabled={busy} onclick={() => run("undo")}>Undo</button>
    {/if}
  </span>
{/if}
{#if error}<div class="bad error">{error}</div>{/if}

<style>
  .actions { display: inline-flex; gap: 6px; }
  .error { flex-basis: 100%; font-size: var(--text-sm); }
</style>
