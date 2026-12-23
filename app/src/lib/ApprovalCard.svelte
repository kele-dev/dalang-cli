<script lang="ts">
  // A worker asks for permission: run a command or write outside what its sandbox
  // allows. The task waits until you answer; Tolak lets it carry on without it.
  import { api, errorText, type ApprovalDecision, type ApprovalRequest } from "./api";
  import Icon from "./ui/Icon.svelte";

  let { taskId, request }: { taskId: string; request: ApprovalRequest } = $props();

  let busy: ApprovalDecision | null = $state(null);
  let error: string | null = $state(null);

  const title = $derived(
    request.kind === "command" ? "Butuh izin menjalankan perintah" : "Butuh izin menulis file",
  );

  async function answer(decision: ApprovalDecision) {
    busy = decision;
    error = null;
    try {
      const ok = await api.answerApproval(taskId, request.approval_id, decision);
      if (!ok) error = "Tugas ini sudah tidak berjalan di jendela ini.";
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = null;
    }
  }
</script>

<div class="card" role="group" aria-label={title}>
  <div class="head">
    <span class="icon"><Icon name="stop" size={14} /></span>
    <strong>{title}</strong>
  </div>
  {#if request.command}<pre class="cmd mono">{request.command}</pre>{/if}
  {#if request.reason}<div class="muted line">Alasan dari agen: {request.reason}</div>{/if}
  {#if request.cwd}<div class="muted line small">Folder: <code>{request.cwd}</code></div>{/if}
  <div class="actions">
    <button class="small primary" disabled={busy !== null} onclick={() => answer("accept")}>
      {busy === "accept" ? "Mengirim…" : "Izinkan sekali"}
    </button>
    <button class="small" disabled={busy !== null} onclick={() => answer("accept_for_session")}
      title="Izinkan juga permintaan yang sama berikutnya selama tugas ini berjalan">
      {busy === "accept_for_session" ? "Mengirim…" : "Izinkan untuk tugas ini"}
    </button>
    <button class="small danger" disabled={busy !== null} onclick={() => answer("decline")}>
      {busy === "decline" ? "Mengirim…" : "Tolak"}
    </button>
    <span class="muted small hint">Tugas menunggu jawabanmu; batas waktu total tugas tetap berlaku.</span>
  </div>
  {#if error}<div class="bad line">{error}</div>{/if}
</div>

<style>
  .card {
    margin: 10px 0 4px;
    padding: 10px 12px;
    border: 1px solid var(--warn);
    border-radius: var(--radius);
    background: var(--panel);
  }
  .head { display: flex; align-items: center; gap: 8px; }
  .icon { color: var(--warn); display: inline-grid; }
  .cmd {
    margin: 8px 0 4px;
    padding: 6px 8px;
    background: var(--panel-2);
    border-radius: var(--radius-sm);
    white-space: pre-wrap;
    word-break: break-word;
    font-size: 12px;
  }
  .line { margin-top: 4px; font-size: var(--text-sm); }
  .small { font-size: var(--text-xs); }
  .actions { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; margin-top: 8px; }
  .hint { margin-left: auto; }
</style>
