<script lang="ts">
  // The folder's main agent in a terminal, typed in by the user.
  import { onDestroy, onMount } from "svelte";
  import { store } from "./store.svelte";
  import { t } from "./i18n";
  import { terms } from "./terminal.svelte";
  import { termStatus } from "./termstate.svelte";

  let { project }: { project: string } = $props();

  let host: HTMLDivElement;
  let observer: ResizeObserver | null = null;

  const status = $derived(termStatus[project]);
  const authText = $derived(
    status?.auth === "subscription"
      ? t("subscription login", "login langganan")
      : status?.auth === "api_key"
        ? "API key"
        : "",
  );

  onMount(() => {
    terms.attach(project, host);
    observer = new ResizeObserver(() => terms.fit(project));
    observer.observe(host);
  });

  onDestroy(() => observer?.disconnect());

  function restart() {
    void terms.restart(project, host);
  }
</script>

<div class="wrap">
  <div class="bar">
    {#if status?.cliName}
      <span><strong>{status.cliName}</strong> <span class="muted">· {authText}</span></span>
    {:else if status?.state === "starting"}
      <span class="muted">{t("Starting the main agent…", "Menjalankan agen utama…")}</span>
    {/if}
    {#if status?.state === "exited"}
      <span class="muted">
        {status.code === null
          ? t("The program stopped.", "Program berhenti.")
          : t(`The program ended (code ${status.code}).`, `Program selesai (kode ${status.code}).`)}
      </span>
    {/if}
    <span class="spacer"></span>
    <span class="muted hint">{t("You type here. Ctrl+` goes back to the conversation.", "Kamu yang mengetik di sini. Ctrl+` kembali ke percakapan.")}</span>
    <!-- Always there, only hidden while starting: the bar keeps its height, and so does the terminal. -->
    <button class={["small", { waiting: !status || status.state === "starting" }]} onclick={restart}>
      {status?.state === "exited" || status?.state === "failed" ? t("Run again", "Jalankan lagi") : t("Restart", "Mulai ulang")}
    </button>
  </div>
  {#if status?.state === "failed"}
    <div class="failed">
      <p>{status.message}</p>
      <div class="row">
        <button class="small primary" onclick={restart}>{t("Try again", "Coba lagi")}</button>
        {#if !store.team}
          <span class="muted">{t("The terminal runs the main agent of this folder's team.", "Terminal menjalankan agen utama Tim folder ini.")}</span>
        {/if}
      </div>
    </div>
  {/if}
  <div class="screen" bind:this={host}></div>
</div>

<style>
  /* A column, so that the screen takes the rest also without the failure box: xterm is fit
     to the host's size, which must not come from xterm itself. */
  .wrap { display: flex; flex-direction: column; height: 100%; min-width: 0; min-height: 0; }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    align-items: center;
    padding: 6px 16px;
    border-bottom: 1px solid var(--line);
    font-size: var(--text-sm);
    white-space: nowrap;
  }
  .spacer { flex: 1; }
  .waiting { visibility: hidden; }
  .hint { font-size: var(--text-xs); min-width: 0; white-space: normal; }
  .failed { margin: 12px 16px; padding: 10px 12px; border: 1px solid var(--bad); border-radius: var(--radius); }
  .failed p { margin: 0 0 8px; }
  .row { display: flex; gap: 10px; align-items: center; }
  .screen { flex: 1; min-height: 0; padding: 6px 0 6px 12px; overflow: hidden; }
  .screen :global(.term-host) { width: 100%; height: 100%; }
</style>
