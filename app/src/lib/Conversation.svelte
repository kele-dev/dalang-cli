<script lang="ts">
  import { tick, untrack } from "svelte";
  import {
    api,
    authLabel,
    CLI_NAMES,
    errorText,
    roleLabel,
    roleWrites,
    taskAgentLabel,
    WRITE_MODES,
    writeModeLabel,
    type WriteMode,
  } from "./api";
  import { store } from "./store.svelte";
  import ProjectFileBanner from "./ProjectFileBanner.svelte";
  import TaskBlock from "./TaskBlock.svelte";
  import { fromTerminal, termRunning } from "./termstate.svelte";
  import UndoList from "./UndoList.svelte";
  import {
    applyPick,
    cliMentions,
    contextRefs,
    matchingFiles,
    parseBudget,
    parseLine,
    parseMinutes,
    receiver,
    scopeOf,
    wordAt,
  } from "./recipient";

  let { onPickFolder }: { onPickFolder: () => void } = $props();

  let text = $state("");
  let notes: { id: number; lines: string[]; error?: boolean }[] = $state([]);
  let noteId = 0;
  /** The agent picked with /pakai, and the time of the last /baru, for the open folder. */
  let pick: string | null = $state(null);
  let mark = $state(0);
  let caret = $state(0);
  /** The list that Esc closed: shown again only when the word (or the "/" text) changes. */
  let dismissed: string | null = $state(null);
  let files: string[] = $state([]);
  let fileSeq = 0;
  /** Paths chosen from the list in this window: a first "@word" among them is a path. */
  const picked = new Set<string>();
  let expandAll = $state(false);
  let suggestIndex = $state(0);
  let historyPos = $state(-1);
  let searching = $state(false);
  let box: HTMLTextAreaElement | undefined = $state();
  let scroller: HTMLDivElement | undefined = $state();
  let lastEsc = 0;

  const writeMode = $derived<WriteMode>(store.project?.write_mode ?? "auto");

  const mentions = $derived(store.team ? store.mentionsOf(store.team.id) : []);
  const live = $derived(store.liveForProject());
  const word = $derived(wordAt(text, caret));
  const receiverName = $derived(receiver({ pick, entries: store.entries, mark, team: mentions }));
  // Who gets the text as it stands: the agent it starts with, else decision 11. A "/" text is a command.
  const byCli = $derived(cliMentions(store.team?.helpers ?? [], mentions));
  const parsed = $derived(parseLine(text.trim(), mentions, byCli, picked));
  // An unknown first word has no receiver. While it is still being typed, the line waits.
  const typingFirst = $derived(word?.start === 0 && word.end === text.length);
  const badWord = $derived(typingFirst ? null : parsed.unknown);
  const target = $derived(
    text.trim().startsWith("/") ? receiverName : badWord !== null ? null : (parsed.agent ?? receiverName),
  );
  const targetHelper = $derived(store.team?.helpers[mentions.indexOf(target ?? "")]);
  const targetWrites = $derived(!!targetHelper && roleWrites(targetHelper.role));
  // Earlier tasks that go along; the line under the box counts at most 5.
  const context = $derived(contextRefs(store.entries, mark));

  const COMMANDS: { name: string; args?: string; help: string }[] = [
    { name: "help", help: "Daftar perintah dan tombol" },
    { name: "pakai", args: "<peran>", help: "Pilih agen untuk pesan tanpa @ (misalnya /pakai reviewer)" },
    { name: "baru", help: "Topik baru: tugas berikutnya tidak membawa tugas sebelumnya" },
    { name: "batas", args: "<menit>", help: "Batas waktu tiap tugas di folder ini, misalnya /batas 90 (/batas hapus menghapusnya)" },
    { name: "anggaran", args: "<usd>", help: "Batas biaya tiap tugas dalam USD, misalnya /anggaran 2 (/anggaran hapus menghapusnya)" },
    { name: "mode", help: "Mode login tiap agen Tim dan status ToS-nya" },
    { name: "tasks", help: "Tugas yang berjalan dan antre di folder ini" },
    { name: "cancel", help: "Batalkan semua tugas folder ini" },
    { name: "workers", help: "Buka halaman Pekerja" },
    { name: "tim", help: "Buka halaman Tim" },
    { name: "config", help: "Buka Pengaturan" },
    { name: "clear", help: "Kosongkan percakapan folder ini (tugas tetap tercatat)" },
    { name: "undo", help: "Daftar perubahan yang bisa di-undo (juga Esc dua kali)" },
    { name: "diff", help: "Buka diff tugas terakhir yang mengubah file di panel kanan" },
    { name: "cek", args: "<perintah>", help: "Perintah cek untuk tugas yang menulis, misalnya /cek npm test (/cek hapus menghapusnya)" },
    { name: "setup", args: "<perintah>", help: "Persiapan di salinan repo sebelum agen menulis, misalnya /setup npm ci (/setup hapus menghapusnya)" },
    { name: "izin", help: "Ganti mode tulis (juga Shift+Tab)" },
    { name: "usage", help: "Buka halaman Pemakaian: token per model, hari dan tugas" },
  ];

  // Suggestions: "/" commands, history while searching, then "@" words. At the start of the
  // text the agents come first, then paths; elsewhere only paths. A word is "word: true".
  const suggestions = $derived.by(() => {
    const t = text;
    const slash = /^\/(\w*)$/.exec(t);
    if (slash) {
      const q = (slash[1] ?? "").toLowerCase();
      return COMMANDS.filter((c) => c.name.startsWith(q)).map((c) => ({
        word: false,
        insert: `/${c.name}${c.args ? " " : ""}`,
        label: `/${c.name}${c.args ? ` ${c.args}` : ""}`,
        help: c.help,
      }));
    }
    if (searching) {
      const q = t.toLowerCase();
      return store
        .history()
        .filter((h) => h.toLowerCase().includes(q))
        .reverse()
        .slice(0, 8)
        .map((h) => ({ word: false, insert: h, label: h, help: "" }));
    }
    if (word) {
      const q = word.text.slice(1).toLowerCase();
      const agents = word.start === 0
        ? mentions.filter((m) => m.startsWith(q)).map((m) => ({ word: true, insert: m, label: `@${m}`, help: helperHelp(m) }))
        : [];
      return [...agents, ...matchingFiles(files, q).map((f) => ({ word: true, insert: f, label: `@${f}`, help: "" }))];
    }
    return [];
  });

  const listKey = $derived(word ? `@${word.start}${word.text}` : text.startsWith("/") ? text : null);
  // The history search has no word of its own (null), so Esc never dismisses its list this way.
  const listOpen = $derived(suggestions.length > 0 && (listKey === null || listKey !== dismissed));
  // A dismissed list may open again as soon as the word has changed.
  $effect(() => {
    if (dismissed !== null && listKey !== dismissed) dismissed = null;
  });

  // Paths for the "@" word under the caret, asked 120 ms after the last key. An agent's full name asks nothing.
  $effect(() => {
    const cur = store.current;
    const q = word ? word.text.slice(1) : null;
    const seq = ++fileSeq;
    if (q === null || !cur || q.toLowerCase() === "utama" || mentions.includes(q.toLowerCase())) {
      files = [];
      return;
    }
    const timer = setTimeout(() => {
      api
        .projectFiles(cur, q)
        .catch(() => [] as string[])
        .then((list) => {
          if (seq === fileSeq && store.current === cur) files = list;
        });
    }, 120);
    return () => clearTimeout(timer);
  });

  function helperHelp(mention: string): string {
    const team = store.team;
    if (!team) return "";
    const i = mentions.indexOf(mention);
    const h = team.helpers[i];
    return h ? `${roleLabel(h.role)} · ${CLI_NAMES[h.cli]} · ${authLabel(h.auth)}` : "";
  }

  function note(lines: string[], error = false) {
    notes = [...notes, { id: ++noteId, lines, error }];
    void scrollDown();
  }

  async function scrollDown() {
    await tick();
    scroller?.scrollTo({ top: scroller.scrollHeight });
  }

  function runCommand(line: string) {
    const [cmd = "", ...rest] = line.slice(1).trim().split(/\s+/);
    const arg = rest.join(" ");
    switch (cmd.toLowerCase()) {
      case "help":
        note([
          "Kirim tugas: @peran lalu tugasnya, misalnya @reviewer cek perubahan di src/auth",
          "Penulis kode dan penguji bekerja di salinan repo (worktree). Tambah @folder atau @file untuk membatasi scope, misalnya @penulis @src/auth perbaiki login",
          ...COMMANDS.map((c) => `/${c.name}${c.args ? ` ${c.args}` : ""}: ${c.help}`),
          "Ctrl+Enter menyisipkan pesan ke tugas agen yang sedang berjalan (Codex lewat app-server); Enter biasa memasukkannya ke antrean",
          "Enter mengirim, Shift+Enter baris baru, Esc menutup daftar saran dulu, Esc membatalkan tugas terakhir yang berjalan, Esc dua kali membuka undo, Shift+Tab mengganti mode tulis",
          "Panah atas: riwayat, Ctrl+R: cari riwayat, Ctrl+O: transkrip lengkap",
          "Ctrl+B: sidebar, Ctrl+J: panel kanan, Ctrl+Shift+D: Diff, Ctrl+T: Pekerja",
        ]);
        break;
      case "pakai": {
        const m = arg.replace(/^@/, "").toLowerCase();
        if (!m) {
          setPick(null);
          note(["Pilihan /pakai dihapus. Pesan tanpa @ ikut aturan biasa"]);
        } else if (mentions.includes(m)) {
          setPick(m);
          note([`Pesan tanpa @ dikirim ke @${m}`]);
        } else {
          note([`Tidak ada @${m} di Tim ini. Pilihannya: ${mentions.map((x) => `@${x}`).join(", ")}`], true);
        }
        break;
      }
      case "baru":
        if (store.current) {
          mark = Date.now();
          store.setMark(store.current, mark);
        }
        note(["Topik baru. Tugas berikutnya tidak membawa tugas sebelumnya"]);
        break;
      case "batas": {
        const p = store.project;
        const budget = p?.budget_usd ?? null;
        if (!arg) {
          note([
            p?.limit_minutes
              ? `Batas waktu folder ini: ${p.limit_minutes} menit untuk tiap tugas. /batas hapus menghapusnya`
              : "Folder ini belum punya batas waktu. Contoh: /batas 90",
          ]);
        } else if (arg.toLowerCase() === "hapus") {
          void store.setLimits(null, budget).then(() => note(["Batas waktu dihapus"]))
            .catch((e) => note([errorText(e)], true));
        } else {
          const n = parseMinutes(arg);
          if (n === null) {
            note(["Batas waktu harus bilangan bulat 1 sampai 600 menit"], true);
          } else {
            void store.setLimits(n, budget).then(() => note([`Batas waktu: ${n} menit untuk tiap tugas di folder ini`]))
              .catch((e) => note([errorText(e)], true));
          }
        }
        break;
      }
      case "anggaran": {
        const p = store.project;
        const minutes = p?.limit_minutes ?? null;
        if (!arg) {
          note([
            p?.budget_usd
              ? `Anggaran folder ini: ${p.budget_usd} USD per tugas. /anggaran hapus menghapusnya`
              : "Folder ini belum punya anggaran. Contoh: /anggaran 2",
          ]);
        } else if (arg.toLowerCase() === "hapus") {
          void store.setLimits(minutes, null).then(() => note(["Anggaran dihapus"]))
            .catch((e) => note([errorText(e)], true));
        } else {
          const usd = parseBudget(arg);
          if (usd === null) {
            note(["Anggaran harus angka di atas 0 dalam USD, misalnya 2 atau 0,5"], true);
          } else {
            void store.setLimits(minutes, usd).then(() => note([`Anggaran: ${usd} USD per tugas di folder ini`]))
              .catch((e) => note([errorText(e)], true));
          }
        }
        break;
      }
      case "mode": {
        const team = store.team;
        if (!team) {
          note(["Folder ini belum punya Tim"], true);
          break;
        }
        note([
          `Utama: ${CLI_NAMES[team.main.cli]} · ${authLabel(team.main.auth)}`,
          ...team.helpers.map(
            (h, i) => `@${mentions[i]}: ${roleLabel(h.role)} · ${CLI_NAMES[h.cli]} · ${authLabel(h.auth)}`,
          ),
          "Mode diubah di halaman Tim; Mandor memeriksa ToS setiap kali Tim disimpan",
        ]);
        break;
      }
      case "tasks":
        note(
          live.length
            ? live.map((t) => `${taskAgentLabel(t)} ${t.phase === "running" ? "berjalan" : "antre"}: ${t.goal.slice(0, 80)}`)
            : ["Tidak ada tugas berjalan di folder ini"],
        );
        break;
      case "cancel":
        store.cancelAllRunning();
        note([live.length ? `Membatalkan ${live.length} tugas` : "Tidak ada tugas untuk dibatalkan"]);
        break;
      case "workers":
        store.view = "workers";
        break;
      case "tim":
        store.view = "teams";
        break;
      case "config":
        store.view = "settings";
        break;
      case "clear":
        store.clearConversation();
        notes = [];
        break;
      case "undo":
        store.showUndo = true;
        break;
      case "diff": {
        const last = [...store.entries].reverse().find((e) => store.writeOf(e.task_id)?.files.length);
        if (last) {
          store.openDiff(last.task_id);
        } else {
          note(["Belum ada tugas yang mengubah file di percakapan ini"]);
        }
        break;
      }
      case "cek": {
        const accept = store.project?.accept ?? null;
        if (!arg) {
          note([
            accept
              ? `Perintah cek folder ini: ${accept}. Dijalankan di worktree setelah penulis kode atau penguji selesai.`
              : "Folder ini belum punya perintah cek. Contoh: /cek npm test",
          ]);
        } else if (arg.toLowerCase() === "hapus") {
          void store.setWrite(writeMode, null).then(() => note(["Perintah cek dihapus"]));
        } else {
          store
            .setWrite(writeMode, arg)
            .then(() => note([`Perintah cek: ${arg}. Mandor menjalankannya sendiri di worktree, tanpa API key-mu, maksimal 10 menit.`]))
            .catch((e) => note([errorText(e)], true));
        }
        break;
      }
      case "setup": {
        const setup = store.project?.setup ?? null;
        if (!arg) {
          note([
            setup
              ? `Persiapan folder ini: ${setup}. Dijalankan di salinan repo sebelum penulis kode atau penguji mulai; file yang dibuatnya tidak ikut di diff.`
              : "Folder ini belum punya perintah persiapan. Contoh: /setup npm ci",
          ]);
        } else if (arg.toLowerCase() === "hapus") {
          void store.setSetup(null).then(() => note(["Perintah persiapan dihapus"]));
        } else {
          store
            .setSetup(arg)
            .then(() =>
              note([
                `Persiapan: ${arg}. Mandor menjalankannya di salinan repo sebelum agen menulis, tanpa API key-mu, maksimal 10 menit. Kalau gagal, tugasnya berhenti.`,
              ]),
            )
            .catch((e) => note([errorText(e)], true));
        }
        break;
      }
      case "izin":
        cycleMode();
        break;
      case "usage":
        store.view = "usage";
        break;
      default:
        note([`Perintah /${cmd} tidak dikenal. Ketik /help`], true);
    }
  }

  function setText(t: string) {
    text = t;
    caret = t.length;
  }

  function setPick(agent: string | null) {
    pick = agent;
    if (store.current) store.setPick(store.current, agent);
  }

  function syncCaret() {
    caret = box?.selectionStart ?? 0;
  }

  /**
   * Enter sends a new task (it waits in the agent's queue while the agent is busy).
   * Ctrl+Enter adds the message to the agent's running task instead, where the worker
   * can take one (Codex through the app server).
   */

  async function submit(steer = false) {
    const line = text.trim();
    if (!line) return;
    searching = false;
    if (line.startsWith("/")) {
      setText("");
      runCommand(line);
      return;
    }
    const p = parseLine(line, mentions, byCli, picked);
    if (p.unknown !== null) {
      const agents = mentions.map((m) => `@${m}`).join(", ");
      note([`Tidak ada agen @${p.unknown} di Tim ini. Pilihannya: ${agents}. Untuk folder, tulis @${p.unknown}/`], true);
      return;
    }
    const name = target;
    if (!name) {
      note([`Sebut agennya dulu, misalnya @${mentions[0] ?? "reviewer"} ${line}, atau pilih agen dengan /pakai`], true);
      return;
    }
    if (name === "utama") {
      note(["Agen utama ada di tab Terminal. Tulis pesanmu di sana."], true);
      return;
    }
    const goal = p.goal;
    if (steer) {
      // An MCP task's agent is the main CLI's id, not a Tim agent: never a steer target.
      const running = live.find((t) => t.origin !== "mcp" && t.agent === name && t.phase === "running");
      if (!running) {
        note([`@${name} tidak sedang bekerja di folder ini. Tekan Enter untuk mengirimnya sebagai tugas baru.`], true);
        return;
      }
      try {
        if (await store.steer(running.task_id, goal)) {
          setText("");
          historyPos = -1;
          void scrollDown();
        } else {
          note([
            `@${name} tidak bisa menerima pesan sisipan. Hanya Codex lewat app-server (Pengaturan > Codex) yang bisa. Tekan Enter untuk memasukkannya ke antrean.`,
          ], true);
        }
      } catch (e) {
        note([errorText(e)], true);
      }
      return;
    }
    // For roles that write, @folder and @file in the message become the scope.
    const scope = targetWrites ? scopeOf(goal, mentions) : [];
    try {
      await store.send(name, goal, scope, context);
      setText("");
      historyPos = -1;
      void scrollDown();
    } catch (e) {
      note([errorText(e)], true);
    }
  }

  function accept(i: number) {
    const s = suggestions[i];
    if (!s) return;
    if (s.word && word) {
      if (!mentions.includes(s.insert)) picked.add(s.insert);
      const r = applyPick(text, word, s.insert);
      text = r.text;
      caret = r.caret;
      void tick().then(() => box?.setSelectionRange(r.caret, r.caret));
    } else {
      setText(s.insert);
    }
    searching = false;
    suggestIndex = 0;
    box?.focus();
  }

  function onKey(e: KeyboardEvent) {
    const caretAtStart = box ? box.selectionStart === 0 && box.selectionEnd === 0 : false;
    if (listOpen) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        suggestIndex = (suggestIndex + 1) % suggestions.length;
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        suggestIndex = (suggestIndex - 1 + suggestions.length) % suggestions.length;
        return;
      }
      const chosen = suggestions[suggestIndex];
      // A word that already is the pick: Enter sends.
      const already = chosen !== undefined && (chosen.word
        ? word?.text === `@${chosen.insert}` || word?.text === `@${chosen.insert.replace(/\/$/, "")}`
        : chosen.insert.trim() === text.trim());
      if ((e.key === "Tab" && !e.shiftKey) || (e.key === "Enter" && !e.shiftKey && !already && (searching || word !== null || !text.includes(" ")))) {
        e.preventDefault();
        accept(suggestIndex);
        return;
      }
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void submit(e.ctrlKey);
      return;
    }
    if (e.key === "Tab" && e.shiftKey) {
      e.preventDefault();
      cycleMode();
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      if (searching) {
        searching = false;
        return;
      }
      // An open list is closed first and Esc does nothing else.
      if (listOpen) {
        dismissed = listKey;
        return;
      }
      if (store.showUndo) {
        store.showUndo = false;
        return;
      }
      const now = Date.now();
      if (now - lastEsc < 600) {
        lastEsc = 0;
        store.showUndo = true;
        return;
      }
      lastEsc = now;
      const newest = [...live].reverse().find((t) => t.phase === "running") ?? live[live.length - 1];
      if (newest) void store.cancel(newest.task_id);
      return;
    }
    if (e.ctrlKey && e.key.toLowerCase() === "r") {
      e.preventDefault();
      searching = !searching;
      suggestIndex = 0;
      return;
    }
    if (e.key === "ArrowUp" && (text === "" || caretAtStart || historyPos >= 0)) {
      const h = store.history();
      if (!h.length) return;
      e.preventDefault();
      historyPos = Math.min(historyPos + 1, h.length - 1);
      setText(h[h.length - 1 - historyPos] ?? "");
      return;
    }
    if (e.key === "ArrowDown" && historyPos >= 0) {
      e.preventDefault();
      historyPos -= 1;
      const h = store.history();
      setText(historyPos >= 0 ? (h[h.length - 1 - historyPos] ?? "") : "");
    }
  }

  function cycleMode() {
    const order = WRITE_MODES.map((m) => m.id);
    const next = order[(order.indexOf(writeMode) + 1) % order.length] ?? "auto";
    store
      .setWrite(next, store.project?.accept ?? null)
      .then(() => note([`Mode: ${writeModeLabel(next)}. ${WRITE_MODES.find((m) => m.id === next)?.help ?? ""}`]))
      .catch((err) => note([errorText(err)], true));
  }

  function onGlobalKey(e: KeyboardEvent) {
    if (fromTerminal(e)) return;
    if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "o") {
      e.preventDefault();
      expandAll = !expandAll;
    }
  }

  $effect(() => {
    // Reset per folder.
    const cur = store.current;
    untrack(() => {
      notes = [];
      pick = cur ? store.pickOf(cur) : null;
      mark = cur ? store.markOf(cur) : 0;
      historyPos = -1;
      store.showUndo = false;
      if (!store.scrollTo) void scrollDown();
    });
  });

  // A task picked in the sidebar or the Diff panel: scroll to it.
  $effect(() => {
    const id = store.scrollTo;
    if (!id || !scroller) return;
    void tick().then(() => {
      const el = scroller?.querySelector<HTMLElement>(`[data-task="${CSS.escape(id)}"]`);
      el?.scrollIntoView({ block: "start", behavior: "smooth" });
      store.scrollTo = null;
    });
  });

  $effect(() => {
    void text;
    suggestIndex = 0;
  });
</script>

<svelte:window onkeydown={onGlobalKey} />

{#if !store.current}
  <div class="empty">
    <h2>Buka folder proyek</h2>
    <p class="muted">
      Tiap folder bisa memakai Tim yang berbeda, dan Tim terakhir untuk folder itu diingat. Mandor
      tidak menulis apa pun ke repo.
    </p>
    <button class="primary" onclick={onPickFolder}>Pilih folder</button>
  </div>
{:else}
  <div class="conv">
    <div class="teambar">
      <label>
        Tim
        <select
          value={store.project?.team_id ?? ""}
          onchange={(e) => store.setTeam(e.currentTarget.value || null)}
        >
          <option value="">Belum dipilih</option>
          {#each store.teams.teams as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
        </select>
      </label>
      {#if store.team}
        <span class="muted">
          {#each mentions as m, i (m)}<code>@{m}</code>{i < mentions.length - 1 ? " " : ""}{/each}
          {#if pick}· pilihan <code>@{pick}</code>{/if}
        </span>
      {:else}
        <button class="small" onclick={() => { store.view = "teams"; store.editTeam = "new:claude-codex"; }}>Susun Tim</button>
      {/if}
      <div class="seg right" role="tablist" aria-label="Tampilan tengah">
        <button role="tab" aria-selected={store.centerTab === "chat"} class={["small", { on: store.centerTab === "chat" }]} onclick={() => (store.centerTab = "chat")}>Percakapan</button>
        <button
          role="tab"
          aria-selected={store.centerTab === "terminal"}
          class={["small", { on: store.centerTab === "terminal" }]}
          title="Agen utama di terminal, kamu yang mengetik (Ctrl+`)"
          disabled={!store.team}
          onclick={() => (store.centerTab = "terminal")}
        >
          Terminal{#if termRunning(store.current)}<span class="dot" aria-label="berjalan"></span>{/if}
        </button>
      </div>
      <button class="small mode" title="Mode tulis (Shift+Tab)" onclick={cycleMode}>
        {writeModeLabel(writeMode)}
      </button>
      <button class="small" title="Lupakan folder ini dari daftar" onclick={() => store.current && store.forgetProject(store.current)}>Lupakan folder</button>
    </div>

    {#if store.centerTab === "terminal" && store.team && store.current}
      {#key store.current}
        <div class="termarea">
          {#await import("./TerminalView.svelte")}
            <div class="muted loading">Memuat terminal…</div>
          {:then m}
            <m.default project={store.current} />
          {:catch e}
            <div class="note bad">Terminal tidak bisa dimuat: {errorText(e)}</div>
          {/await}
        </div>
      {/key}
    {:else}
    <div class="transcript" bind:this={scroller}>
      <div class="column">
      <ProjectFileBanner />
      {#if !store.entries.length && !notes.length}
        <div class="hint muted">
          {#if store.team}
            Tulis <code>@{mentions[0]}</code> lalu tugasnya, misalnya
            <code>@{mentions[0]} review perubahan terakhir di folder ini</code>. Ketik <code>/help</code> untuk perintah.
            Penulis kode dan penguji bekerja di salinan repo, lalu perubahannya tampil sebagai diff yang bisa kamu
            terapkan, buang atau undo.
          {:else}
            Pilih Tim untuk folder ini di atas, atau susun yang baru.
          {/if}
        </div>
      {/if}
      {#each store.entries as entry (entry.task_id)}
        <TaskBlock {entry} {expandAll} />
      {/each}
      {#each notes as n (n.id)}
        <div class={["note", { bad: n.error }]}>
          {#each n.lines as l, i (i)}<div>{l}</div>{/each}
        </div>
      {/each}
      </div>
    </div>

    {#if store.showUndo}<UndoList />{/if}

    <div class="inputwrap">
      <div class="column composer">
      {#if listOpen}
        <div class="suggest">
          {#if searching}<div class="muted small">Cari riwayat (Esc menutup)</div>{/if}
          {#each suggestions as s, i (i + s.label)}
            <button class={["sug", { on: i === suggestIndex }]} onmousedown={(e) => { e.preventDefault(); accept(i); }}>
              <span class="mono">{s.label}</span>
              {#if s.help}<span class="muted">{s.help}</span>{/if}
            </button>
          {/each}
        </div>
      {/if}
      <div class="box">
        <span class="prompt">›</span>
        <textarea
          bind:this={box}
          bind:value={text}
          rows={Math.min(8, Math.max(1, text.split("\n").length))}
          placeholder={store.team ? `@${receiverName ?? mentions[0] ?? "peran"} tugasnya…  (/ untuk perintah)` : "Pilih Tim dulu"}
          disabled={!store.team}
          onkeydown={onKey}
          oninput={syncCaret}
          onclick={syncCaret}
          onkeyup={syncCaret}
        ></textarea>
      </div>
      {#if store.team}
        <div class="recv muted small">
          {#if badWord !== null}
            <code>@{badWord}</code> bukan agen Tim ini. Untuk folder, tulis <code>@{badWord}/</code>
          {:else if target === "utama"}
            Agen utama ada di tab Terminal
          {:else if target}
            Ke <code>@{target}</code> ({targetWrites ? "menulis file" : "hanya membaca"}){#if context.length}{" "}· membawa {Math.min(5, context.length)} tugas sebelumnya, /baru untuk topik baru{/if}{#if !targetWrites && live.some((t) => t.phase === "running")}{" "}· yang masih berjalan tidak ikut{/if}
          {:else}
            Tulis <code>@{mentions[0] ?? "peran"}</code> di depan, atau pilih agen dengan /pakai
          {/if}
        </div>
      {/if}
      </div>
    </div>
    {/if}
  </div>
{/if}

<style>
  .empty { max-width: 560px; margin: 64px auto; padding: 0 16px; }
  .conv { display: grid; grid-template-rows: auto 1fr auto auto; height: 100%; min-height: 0; }
  .column { max-width: var(--content-w); margin: 0 auto; width: 100%; }
  .composer { position: relative; }
  .mode { color: var(--accent); }
  .seg { display: flex; gap: 2px; padding: 2px; border: 1px solid var(--line); border-radius: var(--radius-sm); }
  .seg button { border: none; background: transparent; }
  .seg button.on { background: var(--panel-2); color: var(--text); }
  .dot { display: inline-block; width: 6px; height: 6px; margin-left: 6px; border-radius: 50%; background: var(--ok); vertical-align: middle; }
  .termarea { grid-row: 2 / -1; min-height: 0; }
  .loading { padding: 16px; }
  .teambar {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 8px 16px;
    border-bottom: 1px solid var(--line);
  }
  .teambar label { display: flex; gap: 8px; align-items: center; color: var(--muted); }
  .right { margin-left: auto; }
  .transcript { overflow: auto; padding: 4px 20px 16px; min-height: 0; }
  .hint { margin: 24px 0; }
  .note { margin: 12px 0; padding: 6px 10px; border: 1px dashed var(--line); border-radius: 6px; font-size: 13px; }
  .inputwrap { padding: 8px 20px 14px; }
  .box {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 10px 12px;
    background: var(--panel);
  }
  .box:focus-within { border-color: var(--accent); }
  .prompt { color: var(--accent); font-weight: 700; line-height: 22px; }
  textarea {
    flex: 1;
    resize: none;
    border: none;
    background: transparent;
    padding: 0;
    font-family: var(--mono);
    font-size: 13px;
    line-height: 22px;
  }
  .suggest {
    position: absolute;
    bottom: 100%;
    left: 0;
    right: 0;
    background: var(--panel-2);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 4px;
    max-height: 260px;
    overflow: auto;
  }
  .sug { display: flex; gap: 12px; width: 100%; text-align: left; background: transparent; border-color: transparent; }
  .sug.on { background: var(--panel); border-color: var(--line); }
  .recv { padding: 4px 4px 0; }
  .small { font-size: 12px; padding: 2px 6px; }
</style>
