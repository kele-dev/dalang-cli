<script lang="ts" module>
  import type { TaskView } from "./store.svelte";
  import type { TileTask } from "./tiles";

  export interface WorkerTask extends TileTask {
    id: string;
    cli: import("./api").CliId;
    /** "Codex lewat MCP" for a task a main CLI started. */
    who: string | null;
    since: number;
    view: TaskView;
  }
</script>

<script lang="ts">
  // One helper's tasks, written like a terminal. It is read only: text, no input.
  import { authLabel, CLI_NAMES, errorText, roleLabel } from "./api";
  import ApprovalCard from "./ApprovalCard.svelte";
  import { store } from "./store.svelte";
  import { clockDuration } from "./tasks";
  import { recentTasks, STATE_WORDS, tileLines, type Tile } from "./tiles";

  let { tile }: { tile: Tile<WorkerTask> } = $props();

  const title = $derived(
    tile.type === "helper" ? `@${tile.mention}` : tile.type === "other" ? "Pekerja lain" : "Tambah pembantu",
  );

  const shown = $derived(
    recentTasks(tile.tasks.map((t) => ({ task: t, phase: t.view.info?.phase ?? "done" }))),
  );
  const lines = $derived(
    tileLines(
      shown.map(({ task, phase }) => {
        const info = task.view.info!;
        // A tile of its own helper says who it is; only "Pekerja lain" has to name the agent.
        const who = task.who ?? (tile.type === "other" ? `@${task.agent}` : undefined);
        return {
          id: task.id,
          goal: info.goal,
          steps: task.view.steps,
          phase,
          status: info.result?.status ?? task.view.state,
          durationMs: info.result?.duration_ms ?? null,
          who,
          // agy sends a message in pieces.
          joinMessages: info.cli === "agy",
        };
      }),
      clockDuration,
    ),
  );

  const running = $derived(tile.tasks.filter((t) => t.view.info?.phase === "running"));
  /** The one Batalkan stops: the newest that runs. */
  const active = $derived(running[running.length - 1]);
  const approvals = $derived(
    tile.tasks.flatMap((t) => store.pendingApprovals(t.id).map((request) => ({ taskId: t.id, request }))),
  );
  const summary = $derived.by(() => {
    if (approvals.length) return "butuh izin";
    if (active) return "berjalan";
    if (tile.tasks.some((t) => t.view.info?.phase === "queued")) return "antre";
    const last = tile.tasks[tile.tasks.length - 1];
    return last ? (STATE_WORDS[last.view.state] ?? last.view.state) : "siap";
  });

  let now = $state(Date.now());
  $effect(() => {
    if (!active) return;
    now = Date.now();
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  let error: string | null = $state(null);
  async function cancel(taskId: string) {
    error = null;
    try {
      await store.cancel(taskId);
    } catch (e) {
      error = errorText(e);
    }
  }

  // The tile stays at the bottom until the user scrolls up.
  let log: HTMLDivElement | undefined = $state();
  let follow = $state(true);

  function stick() {
    if (follow && log) log.scrollTop = log.scrollHeight;
  }
  function onScroll() {
    if (log) follow = log.scrollHeight - log.scrollTop - log.clientHeight < 8;
  }
  function toBottom() {
    follow = true;
    stick();
  }

  // After the new lines are in the DOM.
  $effect(() => {
    void lines;
    stick();
  });
  // A smaller tile or a narrower one (lines wrap) moves the bottom without a scroll.
  $effect(() => {
    if (!log) return;
    const observer = new ResizeObserver(stick);
    observer.observe(log);
    return () => observer.disconnect();
  });
</script>

<section class="tile" aria-label={title}>
  <header>
    <strong>{title}</strong>
    {#if tile.helper}
      <span class="muted who">
        {roleLabel(tile.helper.role)} · {CLI_NAMES[tile.helper.cli]} · {authLabel(tile.helper.auth)}
      </span>
    {/if}
    <span class="spacer"></span>
    {#if tile.type !== "add"}
      <span class={["state", { warn: approvals.length, on: active }]}>
        {summary}{#if active}{" "}· {clockDuration(now - active.since)}{/if}
      </span>
    {/if}
    {#if active}
      <button class="small danger" title={active.view.info?.goal} onclick={() => cancel(active.id)}>Batalkan</button>
    {/if}
  </header>
  {#if error}<div class="bad failed">{error}</div>{/if}

  <div class="body">
    <div
      class="log mono"
      bind:this={log}
      onscroll={onScroll}
      onwheel={(e) => {
        // Before the scroll event: a new line must not pull the view back down.
        if (e.deltaY < 0 && log && log.scrollTop > 0) follow = false;
      }}
    >
      {#if tile.type === "add"}
        <p class="muted empty">
          Tim ini belum punya pembantu. Tambahkan di halaman Tim, lalu kirim tugas dengan @peran dari
          tab Percakapan.
        </p>
      {:else if !lines.length}
        <p class="muted empty">
          {#if tile.type === "helper"}
            Belum ada tugas. Di tab Percakapan, tulis @{tile.mention} lalu tugasnya; agen utama juga bisa
            mengirimnya lewat MCP.
          {:else}
            Tugas yang tidak cocok dengan pembantu mana pun tampil di sini.
          {/if}
        </p>
      {/if}
      {#each lines as l (l.key)}<div class={["line", l.kind]}>{l.text}</div>{/each}
    </div>
    {#if !follow}
      <button class="small down" onclick={toBottom}>Ke bawah</button>
    {/if}
  </div>

  {#if approvals.length}
    <div class="approvals">
      {#each approvals as a (`${a.taskId}:${a.request.approval_id}`)}
        <ApprovalCard taskId={a.taskId} request={a.request} />
      {/each}
    </div>
  {/if}
</section>

<style>
  .tile { display: flex; flex-direction: column; min-width: 0; min-height: 0; overflow: hidden; background: var(--bg); }
  header {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 4px 10px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    font-size: var(--text-sm);
    white-space: nowrap;
  }
  .who { font-size: var(--text-xs); min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .spacer { flex: 1; }
  .state { font-size: var(--text-xs); color: var(--muted); }
  .state.on { color: var(--accent); }
  .state.warn { color: var(--warn); }
  .failed { padding: 2px 10px; font-size: var(--text-xs); }
  .body { position: relative; flex: 1 1 0; min-height: 0; }
  .log { height: 100%; overflow: auto; padding: 4px 10px; font-size: 12px; line-height: 1.5; }
  .line { white-space: pre-wrap; overflow-wrap: anywhere; min-height: 1.5em; }
  .goal { color: var(--accent); }
  .reasoning, .output, .note { color: var(--muted); }
  .add, .ok { color: var(--ok); }
  .del, .bad { color: var(--bad); }
  .warn { color: var(--warn); }
  .empty { margin: 8px 0; font-family: var(--sans); }
  .down { position: absolute; right: 14px; bottom: 6px; }
  .approvals { flex: 0 1 auto; min-height: 0; max-height: 70%; overflow: auto; padding: 0 8px 4px; }
</style>
