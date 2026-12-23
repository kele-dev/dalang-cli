<script lang="ts">
  import { authLabel, type Detection, type WorkersReport } from "./api";

  let { report, detection = null }: { report: WorkersReport; detection?: Detection | null } = $props();

  const extra = (cli: string) => detection?.clis.find((c) => c.cli === cli);
</script>

{#if report.in_ci}
  <p class="warn">Variabel CI menyala, jadi mode langganan dimatikan.</p>
{/if}
<table class="grid">
  <thead>
    <tr><th>CLI</th><th>Terpasang</th><th>Mode login menurut tabel ToS</th></tr>
  </thead>
  <tbody>
    {#each report.workers as w (w.cli)}
      <tr>
        <td>
          <strong>{w.name}</strong>
          {#if w.experimental}
            <span class={["tag", w.enabled ? "ok" : "warn"]}>{w.enabled ? "eksperimental, menyala" : "eksperimental"}</span>
          {/if}
          <div class="muted mono">{w.program ?? "-"}</div>
        </td>
        <td>
          {#if w.installed}
            <span class="ok">Ya</span>{#if extra(w.cli)?.version}<span class="muted mono"> {extra(w.cli)?.version}</span>{/if}
            <div class="muted mono path" title={w.path}>{w.path}</div>
            {#if extra(w.cli) && extra(w.cli)?.saved_login !== null}
              <div class="muted">Login tersimpan CLI: {extra(w.cli)?.saved_login ? "ada" : "tidak ada"}</div>
            {/if}
          {:else}
            <span class="muted">Tidak ada di PATH</span>
          {/if}
        </td>
        <td>
          {#each extra(w.cli)?.modes ?? w.modes.map((m) => ({ auth: m.auth, usable: m.usable, text: m.reason })) as m (m.auth)}
            <div class="mode">
              <span class={m.usable ? "ok" : "bad"}>{m.usable ? "✓" : "✕"}</span>
              <span><strong>{authLabel(m.auth)}</strong>{#if m.text}<span class="muted">: {m.text}</span>{/if}</span>
            </div>
          {/each}
        </td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .mode { display: flex; gap: 6px; }
  .path { max-width: 280px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
