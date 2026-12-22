<script lang="ts">
  import { onMount } from "svelte";
  import { appInfo, type AppInfo } from "./lib/api";
  import Workers from "./lib/Workers.svelte";
  import Settings from "./lib/Settings.svelte";
  import Conversation from "./lib/Conversation.svelte";
  import StatusLine from "./lib/StatusLine.svelte";

  type View = "conversation" | "workers" | "settings";
  let view: View = $state("conversation");
  let sidebar = $state(true);
  let info: AppInfo | null = $state(null);
  let error: string | null = $state(null);

  onMount(async () => {
    try {
      info = await appInfo();
    } catch (e) {
      error = String(e);
    }
  });

  const nav: { id: View; label: string }[] = [
    { id: "conversation", label: "Percakapan" },
    { id: "workers", label: "Pekerja" },
    { id: "settings", label: "Pengaturan" },
  ];
</script>

<div class={["shell", { collapsed: !sidebar }]}>
  {#if sidebar}
    <aside>
      <div class="brand">
        <img src="/logo.svg" alt="" width="22" height="22" />
        <span>Mandor</span>
      </div>
      <nav>
        {#each nav as item (item.id)}
          <button class={{ active: view === item.id }} onclick={() => (view = item.id)}>
            {item.label}
          </button>
        {/each}
      </nav>
    </aside>
  {/if}

  <main>
    <header>
      <button class="toggle" title="Sembunyikan atau tampilkan sidebar" onclick={() => (sidebar = !sidebar)}>
        ☰
      </button>
      <h1>{nav.find((n) => n.id === view)?.label}</h1>
    </header>
    <section class="content">
      {#if error}
        <p class="bad">Mandor tidak bisa membaca datanya: {error}</p>
      {/if}
      {#if view === "conversation"}
        <Conversation />
      {:else if view === "workers"}
        <Workers />
      {:else}
        <Settings {info} />
      {/if}
    </section>
    <StatusLine {info} />
  </main>
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 200px 1fr;
    height: 100%;
  }
  .shell.collapsed { grid-template-columns: 1fr; }
  aside {
    background: var(--panel);
    border-right: 1px solid var(--line);
    padding: 12px 8px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 600;
    padding: 4px 8px 16px;
  }
  nav { display: flex; flex-direction: column; gap: 2px; }
  nav button {
    text-align: left;
    background: transparent;
    border-color: transparent;
  }
  nav button.active { background: var(--panel-2); border-color: var(--line); }
  main {
    display: grid;
    grid-template-rows: auto 1fr auto;
    min-width: 0;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--line);
  }
  header h1 { margin: 0; }
  .toggle { padding: 2px 8px; }
  .content { overflow: auto; min-height: 0; }
</style>
