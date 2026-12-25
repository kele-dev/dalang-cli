<script lang="ts">
  // The Pemakaian page: the tokens and cost of worker runs, per day, model and task.
  import { untrack } from "svelte";
  import { ALL_CLIS, api, authLabel, CLI_NAMES, errorText, folderName, type CliId, type UsageReport } from "./api";
  import { store } from "./store.svelte";
  import {
    addTokens,
    buckets,
    formatCost,
    formatCostTotal,
    formatDay,
    formatTokens,
    PERIODS,
    type Bucket,
    type Period,
  } from "./usage";

  const PERIOD_KEY = "mandor.usage.period";
  /** Height of the largest column of "Semua CLI"; every row uses this scale. */
  const TOTAL_H = 72;
  const CLI_H = 36;
  /** The number of tasks a full report lists. */
  const TASKS = 20;

  function readPeriod(): Period {
    const saved = localStorage.getItem(PERIOD_KEY);
    return PERIODS.find((p) => p.id === saved)?.id ?? "7";
  }

  let period: Period = $state(readPeriod());
  /** The report on screen, with the period it was asked for. */
  let shown = $state<{ period: Period; report: UsageReport } | null>(null);
  let error: string | null = $state(null);
  let loading = $state(false);
  let request = 0;

  let chartEl: HTMLDivElement | undefined = $state();
  let chartW = $state(0);
  let tipW = $state(0);
  let tip: { bucket: Bucket; x: number; y: number } | null = $state(null);

  async function load(p: Period) {
    const mine = ++request;
    loading = true;
    error = null;
    try {
      const report = await api.usageReport(PERIODS.find((x) => x.id === p)?.days ?? null);
      if (mine !== request) return;
      tip = null;
      shown = { period: p, report };
    } catch (e) {
      if (mine !== request) return;
      shown = null;
      error = errorText(e);
    }
    loading = false;
  }

  $effect(() => {
    const p = period;
    void store.usageTick;
    untrack(() => void load(p));
    return () => {
      request++;
    };
  });

  function choose(p: Period) {
    period = p;
    localStorage.setItem(PERIOD_KEY, p);
  }

  const report = $derived(shown?.report ?? null);
  const chart = $derived(report && shown?.period !== "today" ? buckets(report) : null);
  const ran = $derived(ALL_CLIS.filter((c) => report?.clis.some((r) => r.cli === c)));
  const scale = $derived.by(() => {
    const max = Math.max(0, ...(chart?.list.map((b) => b.total ?? 0) ?? []));
    return max > 0 ? TOTAL_H / max : 0;
  });
  const withYear = $derived(!!chart && chart.list[0]?.from.slice(0, 4) !== report?.until.slice(0, 4));
  const unit = $derived(chart?.size === 7 ? "minggu" : chart?.size === 28 ? "4 minggu" : "hari");

  interface Row {
    name: string;
    total: number | null;
    height: number;
    values: (number | null)[];
  }

  const rows = $derived.by((): Row[] => {
    if (!report || !chart) return [];
    const all: Row = {
      name: "Semua CLI",
      total: report.total.total_tokens,
      height: TOTAL_H,
      values: chart.list.map((b) => b.total),
    };
    if (ran.length < 2) return [all];
    return [
      all,
      ...ran.map((cli) => {
        const values = chart.list.map((b) => b.clis[cli] ?? null);
        return {
          name: CLI_NAMES[cli],
          total: cliTotal(cli),
          height: Math.max(CLI_H, ...values.map((v) => (v ?? 0) * scale)),
          values,
        };
      }),
    ];
  });

  /** A CLI's total over both login modes. */
  function cliTotal(cli: CliId): number | null {
    return (report?.clis ?? []).filter((r) => r.cli === cli).reduce<number | null>((n, r) => addTokens(n, r.total_tokens), null);
  }

  /** The first, middle and last date under the columns. */
  const axis = $derived.by(() => {
    if (!chart) return [];
    const n = chart.list.length;
    return [...new Set([0, Math.floor((n - 1) / 2), n - 1])].map((i) => ({
      at: ((i + 0.5) / n) * 100,
      text: formatDay(i === n - 1 ? chart.list[i]!.to : chart.list[i]!.from, withYear),
    }));
  });

  const range = (b: Bucket) =>
    b.from === b.to ? formatDay(b.from, withYear) : `${formatDay(b.from, withYear)} sampai ${formatDay(b.to, withYear)}`;

  function rowLabel(row: Row): string {
    let best = -1;
    row.values.forEach((v, i) => {
      if (v !== null && v > (row.values[best] ?? 0)) best = i;
    });
    const largest = best < 0 ? "" : `, ${unit} terbesar ${range(chart!.list[best]!)}: ${formatTokens(row.values[best]!)}`;
    return `${row.name}: total ${formatTokens(row.total)} token${largest}`;
  }

  function hover(e: PointerEvent, bucket: Bucket) {
    if (!chartEl) return;
    const slot = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const box = chartEl.getBoundingClientRect();
    tip = { bucket, x: slot.left - box.left + slot.width / 2, y: slot.top - box.top };
  }

  const columnHeight = (v: number | null) => (v !== null && v > 0 ? Math.max(2, v * scale) : 0);
  const hasCost = $derived(report?.models.some((m) => m.cost_usd !== null) ?? false);
  const used = $derived(chart?.list.filter((b) => b.runs > 0).reverse() ?? []);

  /** Each task with the folder of its conversation, when this window lists it. */
  const tasks = $derived(
    (report?.tasks ?? []).map((t) => ({
      t,
      folder: Object.entries(store.allEntries).find(([, list]) => list.some((e) => e.task_id === t.task_id))?.[0],
    })),
  );
</script>

<div class="page">
  <div class="inner">
    <div class="periods" role="group" aria-label="Rentang waktu">
      {#each PERIODS as p (p.id)}
        <button aria-pressed={period === p.id} onclick={() => choose(p.id)}>{p.label}</button>
      {/each}
    </div>

    {#if error}
      <section>
        <p class="bad">{error}</p>
        <button onclick={() => load(period)}>Coba lagi</button>
      </section>
    {:else if !report}
      <section><p class="muted">Memuat pemakaian…</p></section>
    {:else}
      <div class={{ stale: loading }}>
        {#if !report.total.runs}
          <section>
            <p>Belum ada tugas pekerja di rentang ini.</p>
            {#if shown?.period === "all"}
              <p class="muted">Kirim tugas dari percakapan; pemakaiannya muncul di sini setelah tugas selesai.</p>
            {:else}
              <button onclick={() => choose("all")}>Lihat semua waktu</button>
            {/if}
          </section>
        {:else}
          <section>
            <p class="total"><strong>{formatTokens(report.total.total_tokens)}</strong> <span class="muted">token</span></p>
            <p class="muted">
              {formatTokens(report.total.runs)} run ·
              {#if report.total.cost_usd === null}
                biaya tidak dilaporkan
              {:else}
                {formatCostTotal(report.total.cost_usd)} perkiraan ({formatTokens(report.total.runs - report.total.runs_without_cost)} dari
                {formatTokens(report.total.runs)} run)
              {/if}
            </p>
          </section>

          {#if chart}
            <section>
              <h2>Token per {unit}</h2>
              <div class="chart" bind:this={chartEl} bind:clientWidth={chartW}>
                {#each rows as row (row.name)}
                  <div class="line">
                    <span class="name">{row.name}</span>
                    <div class="plot" style:height="{row.height}px" role="img" aria-label={rowLabel(row)}>
                      {#each chart.list as b, i (b.to)}
                        <div class="slot" role="presentation" onpointerenter={(e) => hover(e, b)} onpointerleave={() => (tip = null)}>
                          <div class="column" style:height="{columnHeight(row.values[i] ?? null)}px"></div>
                        </div>
                      {/each}
                    </div>
                    <span class="sum">{formatTokens(row.total)}</span>
                  </div>
                {/each}
                <div class="line" aria-hidden="true">
                  <span></span>
                  <div class="axis muted">
                    {#each axis as a (a.at)}
                      <span style:left="clamp(0px, calc({a.at}% - 3.5em), calc(100% - 7em))">{a.text}</span>
                    {/each}
                  </div>
                  <span></span>
                </div>
                {#if tip}
                  <div
                    class="tip"
                    bind:clientWidth={tipW}
                    style:left="{Math.max(0, Math.min(chartW - tipW, tip.x - tipW / 2))}px"
                    style:top="{tip.y}px"
                  >
                    <div class="muted">{range(tip.bucket)}</div>
                    <div><strong>{formatTokens(tip.bucket.total)}</strong> token</div>
                    {#each ALL_CLIS.filter((c) => tip?.bucket.clis[c]) as c (c)}
                      <div><strong>{formatTokens(tip.bucket.clis[c] ?? null)}</strong> <span class="muted">{CLI_NAMES[c]}</span></div>
                    {/each}
                  </div>
                {/if}
              </div>
              <details>
                <summary>Lihat angkanya</summary>
                <div class="scroll">
                  <table class="grid">
                    <thead>
                      <tr>
                        <th>Tanggal</th>
                        <th class="num">Run</th>
                        <th class="num">Total</th>
                        {#each ran as c (c)}<th class="num">{CLI_NAMES[c]}</th>{/each}
                      </tr>
                    </thead>
                    <tbody>
                      {#each used as b (b.to)}
                        <tr>
                          <td>{range(b)}</td>
                          <td class="num">{formatTokens(b.runs)}</td>
                          <td class="num">{formatTokens(b.total)}</td>
                          {#each ran as c (c)}<td class="num">{formatTokens(b.clis[c] ?? null)}</td>{/each}
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              </details>
            </section>
          {/if}

          <section>
            <h2>Per model</h2>
            <div class="scroll">
              <table class="grid">
                <thead>
                  <tr>
                    <th>Model</th>
                    <th class="num">Run</th>
                    <th class="num">Input baru</th>
                    <th class="num">Cache dibaca</th>
                    <th class="num">Cache ditulis</th>
                    <th class="num">Output</th>
                    <th class="num">Total</th>
                    {#if hasCost}<th class="num">Biaya</th>{/if}
                  </tr>
                </thead>
                <tbody>
                  {#each report.models as m (JSON.stringify([m.cli, m.model, m.auth_mode]))}
                    <tr>
                      <td class="model">
                        <strong>{m.model ?? "model tidak dilaporkan"}</strong>
                        <div class="muted">{CLI_NAMES[m.cli]} · {authLabel(m.auth_mode)}</div>
                      </td>
                      <td class="num">{formatTokens(m.runs)}</td>
                      <td class="num">{formatTokens(m.input_tokens)}</td>
                      <td class="num">{formatTokens(m.cache_read_tokens)}</td>
                      <td class="num">{formatTokens(m.cache_write_tokens)}</td>
                      <td class="num">{formatTokens(m.output_tokens)}</td>
                      <td class="num">{formatTokens(m.total_tokens)}</td>
                      {#if hasCost}<td class="num">{formatCost(m.cost_usd)}</td>{/if}
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </section>

          <section>
            <h2>{report.tasks.length === TASKS ? `${TASKS} tugas terbesar` : "Tugas terbesar"}</h2>
            <ul class="tasks">
              {#each tasks as { t, folder } (t.task_id)}
                <li>
                  <div class="what">
                    {#if folder !== undefined}
                      <button class="goal" title={t.goal} onclick={() => store.selectTask(folder, t.task_id)}>
                        {t.goal || "(tanpa judul)"}
                      </button>
                    {:else}
                      <div class="goal" title={t.goal}>{t.goal || "(tanpa judul)"}</div>
                    {/if}
                    <div class="muted meta">
                      {[folderName(t.cwd), CLI_NAMES[t.cli], t.models.join(", "), formatDay(t.day, true)].filter(Boolean).join(" · ")}
                    </div>
                  </div>
                  <span class="sum">{formatTokens(t.total_tokens)}</span>
                </li>
              {/each}
            </ul>
          </section>

          <section>
            <ul class="notes muted">
              <li>Angka berasal dari laporan tiap CLI di akhir tugas. Hari mengikuti jam komputer ini.</li>
              {#if report.total.runs_without_tokens > 0}
                <li>
                  {formatTokens(report.total.runs_without_tokens)} dari {formatTokens(report.total.runs)} run tidak melaporkan token, jadi tidak
                  ikut dihitung.
                </li>
              {/if}
              {#if report.total.cost_usd !== null}
                <li>Biaya adalah perkiraan CLI, atau token dikali harga di config.toml. Ini bukan tagihan. Di mode Langganan, itu bukan uang yang kamu bayar.</li>
              {/if}
              <li>Percakapan di tab Terminal tidak tercatat di sini.</li>
            </ul>
          </section>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .inner { max-width: 1100px; }
  .periods { display: flex; flex-wrap: wrap; gap: 4px; }
  .periods button[aria-pressed="true"] { border-color: var(--accent); color: var(--accent); }
  section { margin-top: 28px; }
  p { margin: 0 0 8px; }
  .stale { opacity: 0.6; }
  .total strong { font-size: 32px; font-weight: 600; line-height: 1.2; }

  .chart { position: relative; }
  .line {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr) 110px;
    gap: 8px;
    align-items: end;
    margin-bottom: 12px;
  }
  .name { font-size: var(--text-sm); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sum { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; font-size: var(--text-sm); }
  .plot { display: flex; box-sizing: content-box; border-bottom: 1px solid var(--line); }
  /* The 1px padding on both sides is the 2px gap, without a dead zone for the pointer. */
  .slot { flex: 1 1 0; min-width: 0; display: flex; align-items: flex-end; justify-content: center; padding: 0 1px; }
  .slot:hover { background: var(--panel-2); }
  .column { width: 100%; max-width: 24px; background: var(--data); border-radius: 3px 3px 0 0; }
  .axis { position: relative; height: 18px; font-size: var(--text-xs); }
  .axis span { position: absolute; top: 0; width: 7em; text-align: center; white-space: nowrap; }
  .tip {
    position: absolute;
    transform: translateY(calc(-100% - 6px));
    pointer-events: none;
    z-index: 2;
    background: var(--panel-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    padding: 6px 10px;
    font-size: var(--text-xs);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  summary { cursor: pointer; color: var(--muted); font-size: var(--text-sm); }

  .scroll { overflow-x: auto; }
  table.grid { font-size: var(--text-sm); }
  table.grid th.num, table.grid td.num { text-align: right; font-variant-numeric: tabular-nums; }
  td.num { white-space: nowrap; }
  .model { min-width: 150px; overflow-wrap: anywhere; }

  .tasks { list-style: none; margin: 0; padding: 0; }
  .tasks li { display: flex; gap: 16px; align-items: flex-start; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .what { flex: 1; min-width: 0; }
  .goal { display: block; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: left; }
  button.goal { background: transparent; border: none; padding: 0; }
  button.goal:hover { text-decoration: underline; }
  .meta { font-size: var(--text-xs); overflow-wrap: anywhere; }
  .notes { margin: 0; padding-left: 18px; font-size: var(--text-sm); }
</style>
