<script lang="ts">
  import { untrack } from "svelte";
  import { api, errorText, type Detection } from "./api";
  import { lang, t } from "./i18n";
  import LanguageChoice from "./LanguageChoice.svelte";
  import { store } from "./store.svelte";
  import WorkerTable from "./WorkerTable.svelte";
  import { modal } from "./ui/modal";

  let detection: Detection | null = $state(null);
  let error: string | null = $state(null);

  // Again in a new language: the texts of the login modes come from Rust.
  $effect(() => {
    void lang();
    untrack(() => void detect());
  });

  async function detect() {
    try {
      detection = await api.detect();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function done(next: "teams" | "settings" | "conversation") {
    try {
      await store.saveSettings({ first_run_done: true });
    } catch (e) {
      store.error = errorText(e);
    }
    store.showFirstRun = false;
    store.view = next;
    if (next === "teams") store.editTeam = "new:claude-codex";
  }
</script>

<div class="modal-back">
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-labelledby="first-run-title"
    {@attach (node) => modal(node, { onEscape: () => done("conversation") })}
  >
    <LanguageChoice />
    <h1 id="first-run-title">{t("Welcome to Mandor", "Selamat datang di Mandor")}</h1>
    <p class="muted">
      {t(
        "These are the CLIs Mandor found on your computer. Each pair of CLI and login mode is marked as allowed or refused according to the ToS table. Mandor reads no credentials, and a Claude subscription login is never read or stored.",
        "Ini CLI yang Mandor temukan di komputermu. Tiap pasangan CLI dan mode login ditandai boleh atau ditolak menurut tabel ToS. Mandor tidak membaca isi kredensial apa pun, dan login langganan Claude tidak pernah dibaca atau disimpan.",
      )}
    </p>
    {#if error}<p class="bad" role="alert">{error}</p>{/if}
    {#if detection}
      <WorkerTable report={detection.report} {detection} />
    {:else if !error}
      <p class="muted">{t("Checking…", "Memeriksa…")}</p>
    {/if}
    <p>
      {t(
        "Next: set up a team (a main agent and up to three helpers), then open a project folder. If you need an API key, save it in Settings.",
        "Langkah berikutnya: susun Tim (agen utama dan sampai tiga agen pembantu), lalu buka folder proyek. Kalau butuh API key, simpan di Pengaturan.",
      )}
    </p>
    <div class="actions">
      <button onclick={() => done("settings")}>{t("Save an API key first", "Simpan API key dulu")}</button>
      <button onclick={() => done("conversation")}>{t("Later", "Nanti saja")}</button>
      <button class="primary" data-autofocus onclick={() => done("teams")}>{t("Set up a team", "Susun Tim")}</button>
    </div>
  </div>
</div>

<style>
  .actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
</style>
