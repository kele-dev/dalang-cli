<script lang="ts">
  import type { AppInfo } from "./api";

  let { info }: { info: AppInfo | null } = $props();
</script>

<div class="page">
  <dl>
    <dt>Versi</dt>
    <dd class="mono">{info?.version ?? "?"}</dd>
    <dt>Folder data</dt>
    <dd class="mono">{info?.data_dir ?? "tidak ditemukan"}</dd>
    <dt>Tabel ToS dicek</dt>
    <dd class="mono">{info?.policy_checked_on ?? "?"}</dd>
  </dl>
  <p class="muted">
    Folder data dipakai bersama oleh app dan perintah <code>mandor</code>. Login langganan
    Claude tidak pernah dibaca atau disimpan Mandor.
  </p>
</div>

<style>
  .page { padding: 16px; max-width: 720px; }
  dl { display: grid; grid-template-columns: 160px 1fr; gap: 6px 16px; margin: 0 0 16px; }
  dt { color: var(--muted); }
  dd { margin: 0; word-break: break-all; }
</style>
