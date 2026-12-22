<script lang="ts">
  import type { AppInfo } from "./api";

  let { info }: { info: AppInfo | null } = $props();
</script>

<footer class="mono">
  <span>Mandor {info?.version ?? ""}</span>
  <span class="muted">tugas berjalan: 0</span>
  <span class="muted">tabel ToS: {info?.policy_checked_on ?? "?"}</span>
  {#if info?.store_warning}
    <span class="warn">{info.store_warning}</span>
  {/if}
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
</style>
