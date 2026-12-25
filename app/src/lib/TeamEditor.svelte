<script lang="ts">
  import { untrack } from "svelte";
  import {
    ALL_CLIS,
    CLI_NAMES,
    ROLES,
    api,
    errorText,
    type AgentSpec,
    type Slot,
    type Team,
    type TeamIssue,
  } from "./api";
  import { lang, t } from "./i18n";
  import { store } from "./store.svelte";

  let { initial, onDone }: { initial: Team; onDone: (saved: Team | null) => void } = $props();

  // A deep copy, so cancelling leaves the list as it was.
  let draft: Team = $state(untrack(() => JSON.parse(JSON.stringify(initial)) as Team));
  let issues: TeamIssue[] = $state([]);
  let error: string | null = $state(null);
  let saving = $state(false);

  const MAX_HELPERS = 3;
  const MAIN_CLIS = ["claude", "codex"] as const;

  $effect(() => {
    const snapshot = JSON.parse(JSON.stringify(draft)) as Team;
    // Checked again in a new language: the issue texts come from Rust.
    void lang();
    const timer = setTimeout(async () => {
      try {
        issues = await api.checkTeam(snapshot);
      } catch (e) {
        error = errorText(e);
      }
    }, 150);
    return () => clearTimeout(timer);
  });

  const sameSlot = (a: Slot, b: Slot) =>
    a.kind === b.kind && (a.kind !== "helper" || (b.kind === "helper" && a.index === b.index));
  const issuesFor = (slot: Slot) => issues.filter((i) => sameSlot(i.slot, slot));
  const hasErrors = $derived(issues.some((i) => i.severity === "error"));

  function addHelper() {
    if (draft.helpers.length >= MAX_HELPERS) return;
    draft.helpers.push({ role: "reviewer", cli: "codex", auth: "api_key", model: null });
  }

  async function save() {
    saving = true;
    error = null;
    try {
      const saved = await api.saveTeam(JSON.parse(JSON.stringify(draft)) as Team);
      await store.loadTeams();
      onDone(saved);
    } catch (e) {
      error = errorText(e);
    } finally {
      saving = false;
    }
  }

  function setModel(a: AgentSpec, value: string) {
    a.model = value.trim() ? value : null;
  }
</script>

{#snippet issueList(slot: Slot)}
  {#each issuesFor(slot) as i (i.message)}
    <div class={["issue", i.severity]}>
      <span>{i.severity === "error" ? "✕" : "ⓘ"} {i.message}</span>
      {#if i.suggestion}<span class="muted">{" "}{t("Suggestion", "Saran")}: {i.suggestion}</span>{/if}
    </div>
  {/each}
{/snippet}

<div class="editor">
  <label class="field">
    <span>{t("Team name", "Nama Tim")}</span>
    <input bind:value={draft.name} placeholder={t("for example Shop project", "misalnya Proyek toko")} />
  </label>
  {@render issueList({ kind: "team" })}

  <fieldset>
    <legend>{t("Main agent", "Agen utama")}</legend>
    <div class="row">
      <select bind:value={draft.main.cli} aria-label={t("Main CLI", "CLI utama")}>
        {#each MAIN_CLIS as c (c)}<option value={c}>{CLI_NAMES[c]}</option>{/each}
      </select>
      <select bind:value={draft.main.auth} aria-label={t("Main login", "Login utama")}>
        <option value="subscription">{t("Subscription", "Langganan")}</option>
        <option value="api_key">API key</option>
      </select>
      <input
        aria-label={t("Main model", "Model utama")}
        placeholder={t("model (empty = CLI default)", "model (kosong = bawaan CLI)")}
        value={draft.main.model ?? ""}
        oninput={(e) => setModel(draft.main, e.currentTarget.value)}
      />
    </div>
    <p class="muted small">
      {t(
        "The main agent runs in the Terminal tab: you type there, and Mandor never types into it. The helpers get tasks from the conversation with",
        "Agen utama berjalan di tab Terminal: kamu yang mengetik di sana, Mandor tidak pernah mengetik ke dalamnya. Agen pembantu menerima tugas dari percakapan lewat",
      )} <code>@{t("role", "peran")}</code>{t(", or from the main agent.", ", atau dari agen utama.")}
    </p>
    {@render issueList({ kind: "main" })}
  </fieldset>

  {#each draft.helpers as h, i (i)}
    <fieldset>
      <legend>{t("Agent", "Agen")} {i + 2}</legend>
      <div class="row">
        <select bind:value={h.role} aria-label={t("Role", "Peran")}>
          {#each ROLES as r (r.id)}
            <option value={r.id} disabled={!r.available}>
              {r.label}{r.available
                ? r.writes
                  ? t(" (writes, Claude Code or Codex)", " (menulis, Claude Code atau Codex)")
                  : ""
                : t(` (from ${r.since})`, ` (mulai ${r.since})`)}
            </option>
          {/each}
        </select>
        <select bind:value={h.cli} aria-label={t("CLI", "CLI")}>
          {#each ALL_CLIS as c (c)}<option value={c}>{CLI_NAMES[c]}</option>{/each}
        </select>
        <select bind:value={h.auth} aria-label={t("Login mode", "Mode login")}>
          <option value="api_key">API key</option>
          <option value="subscription">{t("Subscription", "Langganan")}</option>
        </select>
        <input
          aria-label={t("Model", "Model")}
          placeholder={h.cli === "opencode" || h.cli === "omp"
            ? "provider/model"
            : t("model (empty = CLI default)", "model (kosong = bawaan CLI)")}
          value={h.model ?? ""}
          oninput={(e) => setModel(h, e.currentTarget.value)}
        />
        <button class="small danger" onclick={() => draft.helpers.splice(i, 1)}>{t("Delete", "Hapus")}</button>
      </div>
      {@render issueList({ kind: "helper", index: i })}
    </fieldset>
  {/each}

  <button onclick={addHelper} disabled={draft.helpers.length >= MAX_HELPERS}>
    + {t("Add a helper", "Tambah agen pembantu")} ({draft.helpers.length}/{MAX_HELPERS})
  </button>

  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <div class="actions">
    <button onclick={() => onDone(null)}>{t("Cancel", "Batalkan")}</button>
    <button class="primary" onclick={save} disabled={saving || hasErrors}>
      {saving ? t("Saving…", "Menyimpan…") : t("Save team", "Simpan Tim")}
    </button>
  </div>
</div>

<style>
  .editor { display: flex; flex-direction: column; gap: 12px; max-width: 860px; }
  .field { display: flex; flex-direction: column; gap: 4px; max-width: 360px; }
  fieldset { border: 1px solid var(--line); border-radius: 8px; padding: 10px 12px; margin: 0; }
  legend { color: var(--muted); padding: 0 4px; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .row input { flex: 1; min-width: 240px; }
  .issue { margin-top: 6px; font-size: 13px; }
  .issue.error > span:first-child { color: var(--bad); }
  .issue.note > span:first-child { color: var(--muted); }
  .small { font-size: 12px; margin: 6px 0 0; }
  .actions { display: flex; gap: 8px; justify-content: flex-end; }
</style>
