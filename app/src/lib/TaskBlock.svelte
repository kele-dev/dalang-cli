<script lang="ts">
  import { authLabel, CLI_NAMES, taskAgentLabel, type AgentEvent, type CliId } from "./api";
  import ApprovalCard from "./ApprovalCard.svelte";
  import Changes from "./Changes.svelte";
  import Markdown from "./Markdown.svelte";
  import { clockDuration } from "./tasks";
  import { store, type Entry } from "./store.svelte";

  let { entry, expandAll }: { entry: Entry; expandAll: boolean } = $props();

  let open = $state(false);
  const view = $derived(store.tasks[entry.task_id]);
  const info = $derived(view?.info ?? null);
  const result = $derived(info?.result ?? null);
  const phase = $derived(info?.phase ?? (view?.state === "queued" || view?.state === "running" ? view.state : "done"));
  const status = $derived(result?.status ?? view?.state ?? "?");
  const showSteps = $derived(open || expandAll);
  const write = $derived(store.writeOf(entry.task_id));
  /** A task a main CLI started through MCP names its CLI, not a mention. */
  const who = $derived(taskAgentLabel(entry));

  const STATUS: Record<string, string> = {
    queued: "antre",
    running: "berjalan",
    ok: "selesai",
    failed: "gagal",
    timeout: "melewati batas waktu",
    cancelled: "dibatalkan",
    denied: "ditolak",
    unavailable: "tidak bisa dijalankan",
    detached: "tidak diikuti jendela ini",
  };

  /** One folded line per event; messages and reasoning only in the full view. */
  function line(e: AgentEvent): { icon: string; text: string; full: boolean } | null {
    switch (e.type) {
      case "tool_call":
        return { icon: "›", text: e.detail ? `${e.name}: ${e.detail}` : e.name, full: false };
      case "file_change":
        return { icon: "±", text: `${e.change} ${e.path}`, full: false };
      case "message":
        return { icon: "·", text: e.text, full: true };
      case "reasoning":
        return { icon: "∴", text: e.text, full: true };
      case "error":
        return { icon: "!", text: e.message, full: false };
      case "approval_request":
        return {
          icon: "?",
          text: `minta izin: ${e.command ?? (e.kind === "file_change" ? "menulis file" : "perintah")}`,
          full: false,
        };
      case "approval_resolved":
        return { icon: "?", text: `izin: ${DECISION[e.decision ?? "none"]}`, full: false };
      case "next_run":
        return { icon: "↻", text: `Percobaan ${e.number}: ${e.worker}. ${e.reason}`, full: false };
      case "started":
        return e.model ? { icon: "○", text: `mulai, model ${e.model}`, full: false } : null;
      default:
        return null;
    }
  }

  const DECISION: Record<string, string> = {
    accept: "diizinkan sekali",
    accept_for_session: "diizinkan untuk tugas ini",
    decline: "ditolak",
    none: "tidak dijawab sebelum tugas selesai",
  };

  const approvals = $derived(store.pendingApprovals(entry.task_id));
  /** Messages you added to the running task (Ctrl+Enter). */
  const steered = $derived(
    (view?.steps ?? []).filter((e): e is Extract<AgentEvent, { type: "steered" }> => e.type === "steered"),
  );

  const lines = $derived(
    (view?.steps ?? []).map(line).filter((l): l is NonNullable<ReturnType<typeof line>> => !!l),
  );
  const toolCount = $derived(view?.tools ?? 0);

  // "Bekerja 2m 14d": how long the worker has run, ticking while it runs.
  let now = $state(Date.now());
  $effect(() => {
    if (phase !== "running") return;
    now = Date.now();
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
  const worked = $derived(
    result ? clockDuration(result.duration_ms) : phase === "running" ? clockDuration(Math.max(0, now - (view?.began ?? entry.created))) : null,
  );

  // Plain words for the errors people meet most; others keep the runner's message.
  const ERRORS: Record<string, string> = {
    cancelled: "Dibatalkan. Pekerja dan proses turunannya dihentikan; keluaran sejauh ini tetap tersimpan.",
    auth_missing: "API key belum ada. Simpan di Pengaturan, atau set di environment.",
    cli_not_found: "CLI-nya tidak ada di PATH. Pasang dulu, lalu cek di halaman Pekerja.",
    subscription_busy: "Tugas langganan lain untuk CLI ini sedang berjalan; batas ToS-nya satu tugas sekaligus.",
    accept_failed: "Cek gagal, jadi perubahannya ditahan. Lihat keluaran ceknya di bawah.",
    setup_failed: "Perintah persiapan (/setup) gagal, jadi agen tidak dijalankan. Lihat keluarannya di bawah.",
    out_of_scope: "Pekerja mengubah file di luar scope, jadi perubahannya ditahan.",
    budget_exceeded: "Anggaran tugas ini habis, jadi pekerja dihentikan. Perubahannya ditahan.",
  };
  function errorLine(e: { kind: string; message: string }): string {
    const plain = ERRORS[e.kind];
    if (e.kind === "cancelled") return plain ?? e.message;
    return plain ? `${plain} (${e.message})` : e.message;
  }

  /** The worker's answer without the closing <mandor-result> block, or its summary. */
  function answer(): string {
    const text = (result?.final_text ?? "").replace(/<mandor-result>[\s\S]*?<\/mandor-result>/g, "").trim();
    return text || result?.summary || "";
  }

  function tokens(): string | null {
    const u = result?.usage;
    if (!u) return null;
    const parts: string[] = [];
    if (u.input_tokens != null) parts.push(`${u.input_tokens.toLocaleString("id-ID")} masuk`);
    if (u.output_tokens != null) parts.push(`${u.output_tokens.toLocaleString("id-ID")} keluar`);
    if (u.cost_usd != null) parts.push(`USD ${u.cost_usd.toFixed(4)}`);
    return parts.length ? parts.join(" · ") : null;
  }

  const cliName = $derived(info ? (CLI_NAMES[info.cli as CliId] ?? info.cli_name) : "");
</script>

<div class={["block", { focused: store.focusTask === entry.task_id }]} data-task={entry.task_id}>
<div class="you">
  <div class="bubble"><code>{who}</code> {entry.goal}</div>
</div>

<div class={["task", phase]}>
  <div class="head">
    <span class={["dot", status]}>●</span>
    <span>
      <strong>{who}</strong>
      {#if info}<span class="muted">{cliName} · {authLabel(info.auth)}{info.model ? ` · ${info.model}` : ""}</span>{/if}
    </span>
    <span class={["state", status]}>{STATUS[status] ?? status}</span>
    {#if phase !== "done"}
      <button class="small danger" onclick={() => store.cancel(entry.task_id)} title="Batalkan (Esc)">Batalkan</button>
    {/if}
  </div>

  {#if lines.length}
    <button class="fold" onclick={() => (open = !open)}>
      {showSteps ? "▾" : "▸"} {phase === "running" ? "Bekerja" : "Dikerjakan"}{worked ? ` ${worked}` : ""} · {toolCount} langkah{phase === "running" ? "…" : ""}
      {#if !showSteps && lines.length}
        <span class="muted last">{lines[lines.length - 1]?.text}</span>
      {/if}
    </button>
    {#if showSteps}
      <div class="steps mono">
        {#each lines as l, i (i)}
          {#if !l.full || expandAll || open}
            <div class={["step", { full: l.full }]}><span class="icon">{l.icon}</span><span>{l.text}</span></div>
          {/if}
        {/each}
      </div>
    {/if}
  {:else if phase === "running"}
    <div class="muted">Bekerja {worked} · menunggu keluaran pertama…</div>
  {:else if phase === "queued"}
    <div class="muted">
      {store.counts.paused ? "Antrean dijeda dari tray." : "Antre: agen ini sedang mengerjakan tugas lain."}
    </div>
  {/if}

  {#each steered as s, i (i)}
    <div class="you steer">
      <div class={["bubble", { refused: !s.accepted }]}>
        <span class="muted small">{s.accepted ? "disisipkan" : `ditolak${s.message ? `: ${s.message}` : ""}`}</span>
        {s.text}
      </div>
    </div>
  {/each}

  {#each approvals as request (request.approval_id)}
    <ApprovalCard taskId={entry.task_id} {request} />
  {/each}

  {#if result}
    {#if result.error}
      <div class={result.status === "cancelled" ? "warn" : "bad"}>{errorLine(result.error)}</div>
    {/if}
    {#if answer()}
      <div class="final"><Markdown text={answer()} /></div>
    {/if}
    {#each result.warnings as w (w)}<div class="warn">⚠ {w}</div>{/each}
    {#if write}<Changes taskId={entry.task_id} {write} />{/if}
    <div class="muted meta">
      {(result.duration_ms / 1000).toFixed(1)} dtk{#if tokens()}{" "}· {tokens()}{/if}{#if result.attempts?.length}{" "}· {result.attempts.length} percobaan{/if}{#if result.total_cost_usd != null}{" "}· total USD {result.total_cost_usd.toFixed(4)}{/if}
    </div>
  {/if}
</div>
</div>

<style>
  .block { scroll-margin-top: 12px; border-radius: var(--radius); }
  .you { display: flex; justify-content: flex-end; margin: 20px 0 8px; }
  .bubble {
    max-width: 85%;
    white-space: pre-wrap;
    word-break: break-word;
    background: var(--panel-2);
    border: 1px solid var(--line);
    border-radius: 12px 12px 4px 12px;
    padding: 6px 12px;
  }
  .focused .bubble { border-color: var(--accent); }
  .steer { margin: 8px 0 4px; }
  .steer .bubble { font-size: var(--text-sm); }
  .steer .small { display: block; font-size: 11px; }
  .bubble.refused { opacity: 0.65; }
  .task { border-left: 2px solid var(--line); padding: 2px 0 2px 12px; margin-left: 4px; }
  .task.running { border-color: var(--accent); }
  .head { display: flex; gap: 8px; align-items: center; }
  .head .muted { margin-left: 6px; }
  .state { margin-left: auto; font-size: 12px; color: var(--muted); }
  .dot { font-size: 10px; color: var(--muted); }
  .dot.running { color: var(--accent); animation: blink 1s infinite; }
  .dot.ok { color: var(--ok); }
  .dot.failed, .dot.denied, .dot.timeout, .dot.unavailable { color: var(--bad); }
  .dot.cancelled { color: var(--warn); }
  @keyframes blink { 50% { opacity: 0.3; } }
  .fold {
    background: transparent;
    border: none;
    padding: 2px 0;
    color: var(--muted);
    display: flex;
    gap: 6px;
    max-width: 100%;
    text-align: left;
  }
  .last { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 600px; }
  .steps { font-size: 12px; padding: 4px 0; }
  .step { display: flex; gap: 6px; white-space: pre-wrap; word-break: break-word; }
  .step.full { color: var(--muted); }
  .icon { color: var(--muted); width: 12px; flex: none; }
  .final { margin: 6px 0; line-height: 1.55; }
  .meta { font-size: 12px; }
</style>
