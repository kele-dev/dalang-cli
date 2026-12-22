<script lang="ts">
  import { onMount } from "svelte";
  import { authLabel, workersReport, type WorkersReport } from "./api";

  let report: WorkersReport | null = $state(null);
  let error: string | null = $state(null);
  let loading = $state(false);

  async function load() {
    loading = true;
    error = null;
    try {
      report = await workersReport();
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  onMount(load);
</script>

<div class="page">
  <div class="bar">
    <p class="muted">
      Mandor mencari CLI di PATH dan hanya mengecek apakah variabel API key terisi, tanpa
      membaca isinya. Mode login ditandai menurut tabel ToS.
    </p>
    <button onclick={load} disabled={loading}>{loading ? "Memeriksa…" : "Periksa lagi"}</button>
  </div>

  {#if error}
    <p class="bad">{error}</p>
  {/if}

  {#if report}
    {#if report.in_ci}
      <p class="warn">Variabel CI menyala, jadi mode langganan dimatikan.</p>
    {/if}
    <table>
      <thead>
        <tr><th>CLI</th><th>Terpasang</th><th>Mode login</th></tr>
      </thead>
      <tbody>
        {#each report.workers as w (w.cli)}
          <tr>
            <td>
              <strong>{w.name}</strong>
              {#if w.experimental}<span class="tag">eksperimental</span>{/if}
              <div class="muted mono">{w.program ?? "-"}</div>
            </td>
            <td>
              {#if w.installed}
                <span class="ok">Ya</span>
                <div class="muted mono path" title={w.path}>{w.path}</div>
              {:else}
                <span class="muted">Tidak ada di PATH</span>
              {/if}
            </td>
            <td>
              {#each w.modes as m (m.auth)}
                <div class="mode">
                  <span class={m.usable ? "ok" : "bad"}>{m.usable ? "✓" : "✕"}</span>
                  <span>{authLabel(m.auth)}</span>
                  {#if m.reason}<span class="muted">: {m.reason}</span>{/if}
                </div>
              {/each}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</div>

<style>
  .page { padding: 16px; }
  .bar { display: flex; align-items: flex-start; gap: 16px; justify-content: space-between; }
  .bar p { margin: 0 0 12px; max-width: 640px; }
  table { width: 100%; border-collapse: collapse; }
  th, td { text-align: left; vertical-align: top; padding: 8px; border-bottom: 1px solid var(--line); }
  th { color: var(--muted); font-weight: 500; }
  .tag { font-size: 11px; color: var(--warn); border: 1px solid var(--warn); border-radius: 4px; padding: 0 4px; margin-left: 6px; }
  .mode { display: flex; gap: 6px; }
  .path { max-width: 280px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
