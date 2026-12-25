<script lang="ts">
  // The right panel next to the conversation: Diff and Workers tabs, closed with Ctrl+J
  // and resized by dragging its left edge.
  import DiffPanel from "./DiffPanel.svelte";
  import { t } from "./i18n";
  import { store, type PanelTab } from "./store.svelte";
  import Icon, { type IconName } from "./ui/Icon.svelte";
  import Kbd from "./ui/Kbd.svelte";
  import WorkersPanel from "./WorkersPanel.svelte";

  const tabs = $derived<{ id: PanelTab; label: string; icon: IconName; key: string }[]>([
    { id: "diff", label: "Diff", icon: "diff", key: "Ctrl+Shift+D" },
    { id: "workers", label: t("Workers", "Pekerja"), icon: "workers", key: "Ctrl+T" },
  ]);

  const liveCount = $derived(store.liveAll().length);

  let dragging = $state(false);
  function startDrag(e: PointerEvent) {
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    const startX = e.clientX;
    const startW = store.panelWidth;
    dragging = true;
    const move = (ev: PointerEvent) => {
      store.panelWidth = Math.min(900, Math.max(320, startW + (startX - ev.clientX)));
    };
    const up = () => {
      dragging = false;
      store.setPanelWidth(store.panelWidth);
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
  }

  function keyResize(e: KeyboardEvent) {
    if (e.key === "ArrowLeft") store.setPanelWidth(store.panelWidth + 24);
    else if (e.key === "ArrowRight") store.setPanelWidth(store.panelWidth - 24);
  }
</script>

<aside class="panel">
  <button
    class={["grip", { dragging }]}
    aria-label={t("Change the panel width (drag, or left and right arrows)", "Ubah lebar panel (seret, atau panah kiri dan kanan)")}
    title={t("Drag to change the width", "Seret untuk mengubah lebar")}
    onpointerdown={startDrag}
    onkeydown={keyResize}
  ></button>
  <div class="tabs" role="tablist">
    {#each tabs as tab (tab.id)}
      <button
        role="tab"
        aria-selected={store.panelTab === tab.id}
        class={["tab", { on: store.panelTab === tab.id }]}
        title={tab.key}
        onclick={() => store.setPanel(true, tab.id)}
      >
        <Icon name={tab.icon} size={15} />
        {tab.label}
        {#if tab.id === "workers" && liveCount}<span class="count">{liveCount}</span>{/if}
      </button>
    {/each}
    <span class="spacer"></span>
    <span class="hint"><Kbd>Ctrl+J</Kbd></span>
    <button class="icon-btn" title={t("Close the panel (Ctrl+J)", "Tutup panel (Ctrl+J)")} onclick={() => store.setPanel(false)}>
      <Icon name="close" size={15} />
    </button>
  </div>
  {#if store.panelTab === "diff"}
    <DiffPanel />
  {:else}
    <WorkersPanel />
  {/if}
</aside>

<style>
  .panel {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    height: 100%;
    background: var(--bg);
    border-left: 1px solid var(--line);
  }
  .grip {
    padding: 0;
    border: none;
    border-radius: 0;
    background: transparent;
    position: absolute;
    left: -3px;
    top: 0;
    bottom: 0;
    width: 6px;
    cursor: col-resize;
    z-index: 2;
  }
  .grip:hover, .grip.dragging, .grip:focus-visible { background: var(--accent); opacity: 0.6; outline: none; }
  .tabs {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 6px 8px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border-color: transparent;
    color: var(--muted);
    height: 28px;
    padding: 0 10px;
  }
  .tab.on { color: var(--text); background: var(--panel-2); border-color: var(--line); }
  .count { font-size: 11px; background: var(--accent); color: #1a1a1a; border-radius: 8px; padding: 0 5px; line-height: 16px; }
  .spacer { flex: 1; }
  .hint { margin-right: 4px; }
</style>
