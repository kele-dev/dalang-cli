<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorText, type CliId, type KeyStatus } from "./api";
  import { store } from "./store.svelte";
  import { updater } from "./updater.svelte";

  let keys: KeyStatus[] = $state([]);
  let drafts: Record<string, string> = $state({});
  let experimental: [CliId, string][] = $state([]);
  let error: string | null = $state(null);
  let saved: string | null = $state(null);

  async function load() {
    try {
      keys = await api.keyStatuses();
      experimental = await api.experimentalClis();
    } catch (e) {
      error = errorText(e);
    }
  }
  onMount(load);

  async function saveKey(v: string) {
    error = null;
    saved = null;
    try {
      await api.saveKey(v, drafts[v] ?? "");
      drafts[v] = "";
      saved = `${v} tersimpan di Credential Manager`;
      await load();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function deleteKey(v: string) {
    error = null;
    saved = null;
    try {
      await api.deleteKey(v);
      saved = `${v} dihapus dari Credential Manager`;
      await load();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function update(patch: Partial<NonNullable<typeof store.info>["settings"]>) {
    if (!store.info) return;
    try {
      store.info.settings = await api.saveSettings({ ...store.info.settings, ...patch });
    } catch (e) {
      error = errorText(e);
    }
  }

  function toggleExperimental(cli: CliId, on: boolean) {
    const list = store.info?.settings.experimental ?? [];
    void update({ experimental: on ? [...list.filter((c) => c !== cli), cli] : list.filter((c) => c !== cli) });
  }
</script>

<div class="page">
  {#if error}<p class="bad">{error}</p>{/if}
  {#if saved}<p class="ok">{saved}</p>{/if}

  <h2>API key</h2>
  <p class="muted">
    {#if store.info?.key_store}
      Key disimpan di Windows Credential Manager dan diberikan ke pekerja saat tugas mulai. Variabel
      environment yang sudah ada tetap dipakai lebih dulu. Mandor tidak pernah menampilkan key yang
      tersimpan.
    {:else}
      Di sistem ini Mandor membaca API key dari variabel environment saja.
    {/if}
  </p>
  <table class="grid">
    <thead><tr><th>Variabel</th><th>Dipakai</th><th>Status</th><th></th></tr></thead>
    <tbody>
      {#each keys as k (k.var)}
        <tr>
          <td class="mono">{k.var}</td>
          <td class="muted">{k.used_by.join(", ")}</td>
          <td>
            {#if k.in_env}<span class="tag ok">environment</span>{/if}
            {#if k.stored}<span class="tag ok">tersimpan</span>{/if}
            {#if !k.in_env && !k.stored}<span class="muted">belum ada</span>{/if}
          </td>
          <td class="key-actions">
            {#if store.info?.key_store}
              <input
                type="password"
                autocomplete="off"
                placeholder={k.stored ? "Ganti key" : "Tempel key"}
                bind:value={drafts[k.var]}
              />
              <button class="small" disabled={!drafts[k.var]?.trim()} onclick={() => saveKey(k.var)}>Simpan</button>
              {#if k.stored}
                <button class="small danger" onclick={() => deleteKey(k.var)}>Hapus</button>
              {/if}
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>

  <h2>Jendela dan tray</h2>
  <label class="check">
    <input
      type="checkbox"
      checked={store.info?.settings.keep_in_tray ?? false}
      onchange={(e) => update({ keep_in_tray: e.currentTarget.checked })}
    />
    Tetap di tray saat jendela ditutup, juga kalau tidak ada tugas berjalan
  </label>
  <p class="muted">Selama ada tugas berjalan, menutup jendela selalu menyembunyikannya ke tray, supaya pekerja tidak ikut mati.</p>

  <label class="check">
    <input
      type="checkbox"
      checked={!(store.info?.settings.mute_notifications ?? false)}
      onchange={(e) => update({ mute_notifications: !e.currentTarget.checked })}
    />
    Tampilkan notifikasi Windows saat jendela tidak di depan
  </label>
  <p class="muted">Mandor memberi tahu saat tugas butuh izin, perubahan menunggu persetujuanmu, atau tugas selesai. Tugas lewat MCP hanya memberi tahu kalau butuh kamu.</p>

  <h2>Codex</h2>
  <label class="check">
    <input
      type="checkbox"
      checked={store.info?.settings.codex_app_server ?? false}
      onchange={(e) => update({ codex_app_server: e.currentTarget.checked })}
    />
    Jalankan Codex lewat <code>codex app-server</code> (percobaan)
  </label>
  <p class="muted">
    Mandor bicara dengan Codex dalam satu sesi, bukan sekali jalan. Ini dasar untuk kartu izin di percakapan.
    Dengan API key, key-nya dikirim ke Codex lewat stdin dan hanya disimpan di memori Codex, di folder Codex
    milik Mandor, jadi login dan pengaturan Codex-mu sendiri tidak disentuh. Dengan login langganan, Codex
    memakai login-nya sendiri seperti biasa. Butuh Codex yang punya <code>codex app-server</code> (dicoba dengan
    versi 0.180). Variabel <code>MANDOR_CODEX_APP_SERVER</code> tetap berlaku lebih dulu.
  </p>

  <h2>Adapter eksperimental</h2>
  <p class="muted">
    Adapter ini dibangun dari dokumentasi dan belum dicoba dengan CLI asli. Nyalakan hanya kalau kamu
    mau mencobanya. Variabel <code>MANDOR_EXPERIMENTAL</code> tetap berlaku lebih dulu.
  </p>
  {#each experimental as [cli, name] (cli)}
    <label class="check">
      <input
        type="checkbox"
        checked={store.info?.settings.experimental.includes(cli) ?? false}
        onchange={(e) => toggleExperimental(cli, e.currentTarget.checked)}
      />
      {name}
    </label>
  {/each}

  <h2>Tentang</h2>
  <dl>
    <dt>Versi</dt><dd class="mono">{store.info?.version ?? "?"}</dd>
    <dt>Folder data</dt><dd class="mono">{store.info?.data_dir ?? "tidak ditemukan"}</dd>
    <dt>Tabel ToS dicek</dt><dd class="mono">{store.info?.policy_checked_on ?? "?"}</dd>
  </dl>
  <p class="muted">Folder data dipakai bersama oleh app dan perintah <code>mandor</code>. Tim disimpan di sana, bukan di repo.</p>
  <button onclick={() => (store.showFirstRun = true)}>Tampilkan lagi pemeriksaan awal</button>

  <h2>Update</h2>
  <p class="muted">
    Mandor mengecek rilis terbaru di GitHub saat dibuka dan setiap 6 jam. Kalau ada versi baru,
    muncul pemberitahuan di atas jendela dengan tombol Update sekarang atau Nanti. Mandor hanya mau
    memasang update yang ditandatangani dengan kunci rilis Mandor.
  </p>
  <div class="update-row">
    <button onclick={() => updater.check()} disabled={updater.checking || updater.installing}>
      {updater.checking ? "Mengecek…" : "Cek update sekarang"}
    </button>
    {#if updater.last?.state === "up_to_date"}
      <span class="ok">Kamu sudah memakai versi terbaru ({updater.last.current}).</span>
    {:else if updater.last?.state === "available"}
      <span class="ok">Mandor {updater.last.version} tersedia.</span>
      {#if updater.dismissed === updater.last.version}
        <button class="small primary" onclick={() => (updater.dismissed = null)}>Tampilkan</button>
      {/if}
    {:else if updater.last?.state === "off"}
      <span class="muted">{updater.last.reason}</span>
    {:else if updater.last?.state === "failed"}
      <span class="bad">{updater.last.message}</span>
    {/if}
  </div>
</div>

<style>
  h2 { margin-top: 24px; }
  h2:first-of-type { margin-top: 0; }
  .key-actions { display: flex; gap: 6px; align-items: center; }
  .key-actions input { width: 220px; }
  .check { display: flex; gap: 8px; align-items: center; margin: 6px 0; }
  dl { display: grid; grid-template-columns: 160px 1fr; gap: 6px 16px; }
  dt { color: var(--muted); }
  dd { margin: 0; word-break: break-all; }
  .update-row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
</style>
