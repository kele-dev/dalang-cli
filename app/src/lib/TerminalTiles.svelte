<script lang="ts">
  // The Terminal tab: the main agent's terminal and one tile per worker beside it. The
  // layout changes with CSS only, so that the terminal keeps its place in the DOM.
  import { CLI_NAMES, errorText, taskAgentLabel } from "./api";
  import { isAgentName, t } from "./i18n";
  import { store } from "./store.svelte";
  import { clampSizes, moveDivider, NARROW_W, TILE_MIN_H, TILE_MIN_W, tilesOf } from "./tiles";
  import WorkerTile, { type WorkerTask } from "./WorkerTile.svelte";

  let { project }: { project: string } = $props();

  const DIVIDER = 6;
  const STEP = 0.02;

  let width = $state(0);
  let columnHeight = $state(0);
  let main = $state(store.tileMain);
  let rows: number[] = $state(store.tileRows);

  const narrow = $derived(width > 0 && width < NARROW_W);

  /** The folder's tasks this window follows, oldest first. Steps are not read here. */
  const tasks = $derived(
    Object.values(store.tasks)
      .flatMap((view): WorkerTask[] => {
        const info = view.info;
        if (view.since === null || !info || info.project !== project) return [];
        const { origin, agent, cli, kind } = info;
        const who = origin === "mcp" ? taskAgentLabel({ agent: isAgentName(agent) ? agent : (CLI_NAMES[cli] ?? agent), origin }) : null;
        return [{ id: info.task_id, origin, agent, cli, kind, who, since: view.since, view }];
      })
      .sort((a, b) => a.since - b.since),
  );
  const tiles = $derived(
    tilesOf(store.team?.helpers ?? [], store.team ? store.mentionsOf(store.team.id) : [], tasks),
  );

  const across = $derived(Math.max(0, width - DIVIDER));
  const sides = $derived(clampSizes([main, 1 - main], across, TILE_MIN_W));
  const down = $derived(Math.max(0, columnHeight - DIVIDER * (tiles.length - 1)));
  const shares = $derived(
    clampSizes(
      rows.length === tiles.length ? rows : tiles.map(() => 1 / tiles.length),
      down,
      TILE_MIN_H,
    ),
  );

  const columns = $derived(
    narrow
      ? ""
      : `grid-template-columns: minmax(${TILE_MIN_W}px, ${sides[0]}fr) ${DIVIDER}px minmax(${TILE_MIN_W}px, ${sides[1]}fr)`,
  );
  const workerTracks = $derived(
    narrow
      ? `grid-template-columns: repeat(${tiles.length}, minmax(${TILE_MIN_W}px, 1fr))`
      : `grid-template-rows: ${shares.map((s) => `minmax(${TILE_MIN_H}px, ${s}fr)`).join(` ${DIVIDER}px `)}`,
  );

  /** A divider: -1 is the one beside the main agent, else the one under that worker tile. */
  function move(index: number, from: number[], delta: number) {
    if (index < 0) main = moveDivider(from, 0, delta, across, TILE_MIN_W)[0]!;
    else rows = moveDivider(from, index, delta, down, TILE_MIN_H);
  }

  function save() {
    store.setTiles(main, $state.snapshot(rows));
  }

  function drag(e: PointerEvent, index: number) {
    if (e.button !== 0) return;
    // No text selection, and the terminal keeps the focus.
    e.preventDefault();
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const at = (p: PointerEvent) => (index < 0 ? p.clientX : p.clientY);
    const origin = at(e);
    const from = index < 0 ? sides : shares;
    const total = index < 0 ? across : down;
    let moved = false;
    const follow = (p: PointerEvent) => {
      if (!total || (!moved && at(p) === origin)) return;
      moved = true;
      move(index, from, (at(p) - origin) / total);
    };
    el.addEventListener("pointermove", follow);
    el.addEventListener(
      "lostpointercapture",
      () => {
        el.removeEventListener("pointermove", follow);
        if (moved) save();
      },
      { once: true },
    );
  }

  function key(e: KeyboardEvent, index: number) {
    const [less, more] = index < 0 ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
    if (e.key !== less && e.key !== more) return;
    e.preventDefault();
    move(index, index < 0 ? sides : shares, e.key === less ? -STEP : STEP);
    save();
  }

  /** The place of a divider as percentages, for screen readers. */
  function values(sizes: number[], index: number, total: number, min: number) {
    const pair = (sizes[index] ?? 0) + (sizes[index + 1] ?? 0);
    const floor = total > 0 ? Math.min(pair / 2, min / total) : 0;
    const percent = (x: number) => Math.round(x * 100);
    return {
      "aria-valuenow": percent(sizes[index] ?? 0),
      "aria-valuemin": percent(floor),
      "aria-valuemax": percent(pair - floor),
    };
  }
</script>

{#snippet divider(index: number, label: string)}
  <!-- A focusable separator is a widget in ARIA; the check does not know that. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class={["divider", index < 0 ? "side" : "row"]}
    role="separator"
    tabindex="0"
    aria-label={label}
    aria-orientation={index < 0 ? "vertical" : "horizontal"}
    {...index < 0 ? values(sides, 0, across, TILE_MIN_W) : values(shares, index, down, TILE_MIN_H)}
    onpointerdown={(e) => drag(e, index)}
    onkeydown={(e) => key(e, index)}
  ></div>
{/snippet}

<div class={["tiles", { narrow }]} style={columns} bind:clientWidth={width}>
  <div class="main">
    {#await import("./TerminalView.svelte")}
      <div class="muted loading">{t("Loading the terminal…", "Memuat terminal…")}</div>
    {:then m}
      <m.default {project} />
    {:catch e}
      <div class="bad loading" role="alert">{t("The terminal could not load", "Terminal tidak bisa dimuat")}: {errorText(e)}</div>
    {/await}
  </div>
  {@render divider(-1, t("Width of the main agent", "Lebar agen utama"))}
  <div class="workers" style={workerTracks} bind:clientHeight={columnHeight}>
    {#each tiles as tile, i (tile.key)}
      {#if i > 0}{@render divider(i - 1, t(`Divider between panels ${i} and ${i + 1}`, `Batas tinggi panel ${i} dan ${i + 1}`))}{/if}
      <WorkerTile {tile} />
    {/each}
  </div>
</div>

<style>
  .tiles {
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    height: 100%;
    min-height: 0;
    overflow: auto;
  }
  .main { min-width: 0; min-height: 120px; overflow: hidden; }
  .workers { display: grid; grid-template-columns: minmax(0, 1fr); min-width: 0; min-height: 0; overflow: auto; }
  .loading { padding: 16px; }
  .divider { background: var(--line); background-clip: content-box; touch-action: none; }
  .divider.side { padding: 0 2px; cursor: col-resize; }
  .divider.row { padding: 2px 0; cursor: row-resize; }
  .divider:hover, .divider:focus-visible { background-color: var(--accent); }
  .divider:focus-visible { outline: 2px solid var(--accent); outline-offset: -1px; }
  .narrow { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(120px, 55fr) minmax(120px, 45fr); }
  .narrow .divider { display: none; }
  .narrow .main { border-bottom: 1px solid var(--line); }
  .narrow .workers { grid-template-rows: minmax(0, 1fr); column-gap: 1px; background: var(--line); }
</style>
