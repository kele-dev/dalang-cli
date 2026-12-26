<script lang="ts">
  import { tick, untrack } from "svelte";
  import { roleWrites, type Role, type Team } from "./api";
  import AgentRows from "./AgentRows.svelte";
  import { lang, mentionLabel, t } from "./i18n";
  import { agentState } from "./ready";
  import { store } from "./store.svelte";

  let { team, mentions, onPick }: { team: Team; mentions: string[]; onPick: (text: string) => void } = $props();

  let list: HTMLDivElement | undefined = $state();

  const missing = $derived(
    [team.main, ...team.helpers].some((a, i) => {
      const state = agentState(a, store.detection, i === 0);
      return !!state && state.need !== "ready";
    }),
  );

  // Again in a new language: the texts of the login modes come from Rust.
  $effect(() => {
    void lang();
    untrack(() => void store.detect());
  });

  // On arrival, and when the rows with the focused button go away: focus is not left on the body.
  $effect(() => {
    void missing;
    void tick().then(() => {
      if (document.activeElement === document.body) list?.querySelector("button")?.focus();
    });
  });

  function example(role: Role): string {
    switch (role) {
      case "researcher":
        return t("explain how this project is organized", "jelaskan susunan proyek ini");
      case "reviewer":
        return t("review the last changes in this folder", "review perubahan terakhir di folder ini");
      case "coder":
        return t("write a short README section about running this project", "tulis bagian README singkat tentang cara menjalankan proyek ini");
      case "tester":
        return t("run the tests and explain what fails", "jalankan tesnya dan jelaskan yang gagal");
    }
  }

  function note(role: Role): string {
    if (!roleWrites(role)) return t("reads only", "hanya membaca");
    return store.project?.write_mode === "read_only"
      ? t("write mode is read only", "mode tulis: baca saja")
      : t("writes files (git repository only), can be undone", "menulis file (hanya di repo git), bisa di-undo");
  }
</script>

<div class="starters">
  <h2>{t("What should be done first?", "Apa yang dikerjakan dulu?")}</h2>
  <p class="muted">{t("Pick an example or write your own below. Enter sends it.", "Pilih contoh atau tulis sendiri di bawah. Enter untuk mengirim.")}</p>
  <div class="list" bind:this={list}>
    {#each team.helpers as h, i (i)}
      {const name = $derived(mentionLabel(mentions[i] ?? ""))}
      <button onclick={() => onPick(`@${name} ${example(h.role)}`)}>
        <code>@{name}</code>
        <span class="text">{example(h.role)}</span>
        <span class="muted note">{note(h.role)}</span>
      </button>
    {/each}
  </div>
  {#if missing}<AgentRows {team} />{/if}
  <p class="muted">
    <code>/help</code> {t("lists the commands; the main agent is in the", "menampilkan daftar perintah; agen utama ada di tab")}
    <strong>Terminal</strong>{t(" tab.", ".")}
  </p>
</div>

<style>
  .starters { margin: 24px 0; }
  .list { display: flex; flex-direction: column; gap: 8px; margin-bottom: 12px; }
  .list button { display: flex; flex-wrap: wrap; gap: 2px 10px; align-items: baseline; text-align: left; padding: 8px 12px; }
  .text { flex: 1 1 14rem; }
  .note { font-size: var(--text-xs); }
  p:last-child { font-size: var(--text-sm); }
</style>
