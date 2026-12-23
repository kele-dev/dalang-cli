<script lang="ts">
  import { api, agentLabel, errorText, folderName, roleLabel, type Team } from "./api";
  import { store } from "./store.svelte";
  import TeamEditor from "./TeamEditor.svelte";

  let error: string | null = $state(null);

  const editing: Team | null = $derived.by(() => {
    const id = store.editTeam;
    if (!id) return null;
    if (id.startsWith("new:")) {
      const tpl = store.teams.templates.find((t) => `new:${t.id}` === id);
      return tpl
        ? { ...structuredClone($state.snapshot(tpl.team)), id: "" }
        : {
            schema: "mandor.team/v0",
            id: "",
            name: "",
            main: { cli: "claude", auth: "subscription", model: null },
            helpers: [{ role: "reviewer", cli: "codex", auth: "api_key", model: null }],
          };
    }
    return store.teams.teams.find((t) => t.id === id) ?? null;
  });

  const usedBy = (id: string) => store.projects.filter((p) => p.team_id === id);

  async function remove(t: Team) {
    error = null;
    try {
      await api.deleteTeam(t.id);
      await store.loadTeams();
      await store.loadProjects();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function done(saved: Team | null) {
    store.editTeam = null;
    // A Tim made while a folder without a Tim is open goes to that folder.
    if (saved && store.project && !store.project.team_id) {
      await store.setTeam(saved.id);
    }
  }
</script>

<div class="page">
  {#if editing}
    {#key store.editTeam}
      <h2>{editing.id ? `Ubah ${editing.name}` : "Tim baru"}</h2>
      <TeamEditor initial={editing} onDone={done} />
    {/key}
  {:else}
    <p class="muted">
      Tim adalah satu agen utama dan sampai tiga agen pembantu dengan perannya. Pemeriksaan ToS
      terjadi saat Tim disusun. Tim disimpan di folder data Mandor, bukan di repo.
    </p>
    {#if error}<p class="bad">{error}</p>{/if}

    <h2>Mulai dari template</h2>
    <div class="cards">
      {#each store.teams.templates as t (t.id)}
        <button class="card" onclick={() => (store.editTeam = `new:${t.id}`)}>
          <strong>{t.name}</strong>
          <span class="muted">{t.description}</span>
        </button>
      {/each}
      <button class="card" onclick={() => (store.editTeam = "new:")}>
        <strong>Tim kosong</strong>
        <span class="muted">Susun sendiri dari awal</span>
      </button>
    </div>

    <h2>Tim kamu</h2>
    {#each store.teams.teams as t (t.id)}
      <div class="team">
        <div class="head">
          <strong>{t.name}</strong>
          <div class="buttons">
            {#if store.project && store.project.team_id !== t.id}
              <button class="small" onclick={() => store.setTeam(t.id)}>
                Pakai untuk {folderName(store.project.path)}
              </button>
            {/if}
            <button class="small" onclick={() => (store.editTeam = t.id)}>Ubah</button>
            <button class="small danger" onclick={() => remove(t)}>Hapus</button>
          </div>
        </div>
        <div class="muted">Utama: {agentLabel(t.main)}</div>
        {#each t.helpers as h, i (i)}
          <div><code>@{store.mentionsOf(t.id)[i]}</code> {roleLabel(h.role)}: {agentLabel(h)}</div>
        {/each}
        {#if usedBy(t.id).length}
          <div class="muted small">Dipakai di: {usedBy(t.id).map((p) => folderName(p.path)).join(", ")}</div>
        {/if}
      </div>
    {:else}
      <p class="muted">Belum ada Tim. Pilih template di atas.</p>
    {/each}
  {/if}
</div>

<style>
  h2 { margin-top: 20px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 8px; }
  .card { display: flex; flex-direction: column; gap: 4px; text-align: left; padding: 10px 12px; }
  .team { border: 1px solid var(--line); border-radius: 8px; padding: 10px 12px; margin-bottom: 8px; }
  .head { display: flex; justify-content: space-between; align-items: center; margin-bottom: 4px; }
  .buttons { display: flex; gap: 6px; }
  .small { font-size: 12px; }
</style>
