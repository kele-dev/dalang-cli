<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { errorText, folderName } from "./lib/api";
  import { store, type View } from "./lib/store.svelte";
  import Workers from "./lib/Workers.svelte";
  import Settings from "./lib/Settings.svelte";
  import Conversation from "./lib/Conversation.svelte";
  import Teams from "./lib/Teams.svelte";
  import StatusLine from "./lib/StatusLine.svelte";
  import FirstRun from "./lib/FirstRun.svelte";
  import ConfirmQuit from "./lib/ConfirmQuit.svelte";
  import UpdateBanner from "./lib/UpdateBanner.svelte";

  let sidebar = $state(true);

  onMount(() => {
    void store.init();
  });

  async function pickFolder() {
    try {
      const path = await open({ directory: true, multiple: false, title: "Pilih folder proyek" });
      if (typeof path === "string") await store.openFolder(path);
    } catch (e) {
      store.error = errorText(e);
    }
  }

  const nav: { id: View; label: string }[] = [
    { id: "teams", label: "Tim" },
    { id: "workers", label: "Pekerja" },
    { id: "settings", label: "Pengaturan" },
  ];

  const title = $derived(
    store.view === "conversation"
      ? store.current
        ? folderName(store.current)
        : "Percakapan"
      : (nav.find((n) => n.id === store.view)?.label ?? ""),
  );
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.ctrlKey && e.key.toLowerCase() === "b") {
      e.preventDefault();
      sidebar = !sidebar;
    }
  }}
/>

<div class={["shell", { collapsed: !sidebar }]}>
  {#if sidebar}
    <aside>
      <div class="brand">
        <img src="/logo.svg" alt="" width="22" height="22" />
        <span>Mandor</span>
      </div>
      <div class="section">
        <div class="section-title">
          <span>Proyek</span>
          <button class="small" onclick={pickFolder} title="Buka folder proyek">+ Folder</button>
        </div>
        {#each store.projects as p (p.path)}
          <button
            class={["item", { active: store.view === "conversation" && store.current === p.path }]}
            title={p.path}
            onclick={() => store.selectProject(p.path)}
          >
            {folderName(p.path)}
          </button>
        {:else}
          <p class="muted hint">Belum ada folder. Buka folder repo untuk mulai.</p>
        {/each}
      </div>
      <nav>
        {#each nav as item (item.id)}
          <button class={["item", { active: store.view === item.id }]} onclick={() => (store.view = item.id)}>
            {item.label}
          </button>
        {/each}
      </nav>
    </aside>
  {/if}

  <main>
    <header>
      <button class="toggle" title="Sidebar (Ctrl+B)" onclick={() => (sidebar = !sidebar)}>☰</button>
      <h1 title={store.view === "conversation" ? (store.current ?? "") : ""}>{title}</h1>
    </header>
    <section class="content">
      <UpdateBanner />
      {#if store.error}
        <div class="banner bad">
          <span>{store.error}</span>
          <button class="small" onclick={() => (store.error = null)}>Tutup</button>
        </div>
      {/if}
      {#each store.info?.warnings ?? [] as w (w)}
        <div class="banner warn">{w}</div>
      {/each}
      {#if store.view === "conversation"}
        <Conversation onPickFolder={pickFolder} />
      {:else if store.view === "teams"}
        <Teams />
      {:else if store.view === "workers"}
        <Workers />
      {:else}
        <Settings />
      {/if}
    </section>
    <StatusLine />
  </main>
</div>

{#if store.showFirstRun}
  <FirstRun />
{/if}
{#if store.confirmQuit}
  <ConfirmQuit />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 220px 1fr;
    height: 100%;
  }
  .shell.collapsed { grid-template-columns: 1fr; }
  aside {
    background: var(--panel);
    border-right: 1px solid var(--line);
    padding: 12px 8px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    overflow: auto;
  }
  .brand { display: flex; align-items: center; gap: 8px; font-weight: 600; padding: 4px 8px 0; }
  .section { display: flex; flex-direction: column; gap: 2px; }
  .section-title {
    display: flex;
    justify-content: space-between;
    align-items: center;
    color: var(--muted);
    font-size: 12px;
    padding: 0 8px 4px;
  }
  .hint { font-size: 12px; padding: 0 8px; margin: 0; }
  nav { display: flex; flex-direction: column; gap: 2px; margin-top: auto; }
  .item {
    text-align: left;
    background: transparent;
    border-color: transparent;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item.active { background: var(--panel-2); border-color: var(--line); }
  main { display: grid; grid-template-rows: auto 1fr auto; min-width: 0; min-height: 0; }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--line);
  }
  header h1 { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .toggle { padding: 2px 8px; }
  .content { overflow: hidden; min-height: 0; display: flex; flex-direction: column; }
  .banner {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 16px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }
</style>
