<script lang="ts">
  import { authLabel, CLI_NAMES } from "./api";
  import { store } from "./store.svelte";

  // A Tim has at most one Codex subscription agent.
  const codexSubFree = $derived.by(() => {
    const team = store.team;
    if (!team) return null;
    const uses = [team.main, ...team.helpers].some((a) => a.cli === "codex" && a.auth === "subscription");
    if (!uses) return null;
    const busy = Object.values(store.tasks).some(
      (t) => t.info && t.info.phase === "running" && t.info.cli === "codex" && t.info.auth === "subscription",
    );
    return busy ? 0 : 1;
  });
</script>

<footer class="mono">
  {#if store.team}
    <span>Tim: {store.team.name}</span>
    <span class="muted">utama: {CLI_NAMES[store.team.main.cli]} ({authLabel(store.team.main.auth)})</span>
  {:else}
    <span class="muted">Tim: belum dipilih</span>
  {/if}
  <span class={store.counts.running ? "warn" : "muted"}>berjalan: {store.counts.running}</span>
  {#if store.counts.queued}<span class="muted">antre: {store.counts.queued}</span>{/if}
  {#if store.counts.paused}<span class="warn">antrean dijeda</span>{/if}
  {#if codexSubFree !== null}<span class="muted">slot Codex langganan: {codexSubFree}/1</span>{/if}
  <span class="muted right">Mandor {store.info?.version ?? ""} · tabel ToS {store.info?.policy_checked_on ?? "?"}</span>
</footer>

<style>
  footer {
    display: flex;
    gap: 16px;
    padding: 4px 16px;
    border-top: 1px solid var(--line);
    background: var(--panel);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
  }
  .right { margin-left: auto; }
</style>
