# Roles with a procedure, and custom roles

## Goal

A helper works by the procedure (SOP) of its role, and the user can assign more roles than the four of
v0.3, or write their own. Today a role only decides reading or writing: the Reviewer and the Researcher
get the same prompt.

Non-goals: more than three helpers per team, a library of custom roles shared by teams, roles for the
main agent (the user types there), roles for tasks without a helper (`mandor run`, MCP with `worker`).

## Decisions

1. **Eight built-in roles and one custom role.** New: Planner, Debugger, UI designer, Security auditor.
2. **The role's access is enforced as before** (task kind: read only, or a private worktree on Claude
   Code or Codex). The procedure is an instruction in the prompt: it cannot be enforced, so it is
   checked: the worker must say which steps it skipped, and Mandor shows that as a warning.
3. **A custom role lives in its helper** in `app.json`: name, access, steps (one per line).
4. **The prompt always gets the English steps** of a built-in role; the window shows them in its
   language. A custom procedure goes as the user wrote it.
5. **Without a role the prompt keeps the same bytes.** `mandor.prompt/v0` stays, as with the context
   section.
6. A task outside the role is not done: the worker leaves that part out, or ends with `blocked`.

## Roles

| `Role` (serde) | Label en / id | Stored mention / English | Kind |
| --- | --- | --- | --- |
| Planner `planner` | Planner / Perencana | perencana / planner | Explore |
| Researcher | as now | peneliti / researcher | Research |
| Designer `designer` | UI designer / Desainer UI | desainer / designer | Edit |
| Coder | as now | penulis / coder | Edit |
| Debugger `debugger` | Debugger / Debugger | debugger / debugger | Edit |
| Tester | as now | penguji / tester | Test |
| Reviewer | as now | reviewer / reviewer | Review |
| Security `security` | Security auditor / Auditor keamanan | auditor / auditor | Review |
| Custom `custom` | its own name | from its name | Edit if it writes, else Explore |

`Role::ALL` and the window use this order.

## Part A: Rust (`crates/**`, `app/src-tauri/**`)

### `crates/mandor-core/src/role.rs` (new)

Move `Role` here from `team.rs` and re-export it there (`pub use crate::role::Role`), so callers keep
compiling. Contents:

```rust
/// How a worker must do its task: the name of its role and the steps, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleBrief { pub name: String, pub steps: Vec<String> }

/// A role the user wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRole { pub name: String, #[serde(default)] pub writes: bool, #[serde(default)] pub procedure: String }

impl Role { pub fn steps(self) -> &'static [(&'static str, &'static str)] } // (English, Indonesian); Custom: empty
impl CustomRole {
    pub fn mention(&self) -> String;      // "Release manager" -> "release-manager"
    pub fn steps(&self) -> Vec<String>;   // one per non-empty line, without a leading "1." "1)" "-" "*"
    pub fn problem(&self) -> Option<(String, String)>; // message and suggestion for check_team, through tr/tr!
}
```

`CustomRole::problem`, first match wins:
- name (trimmed): 2 to 24 characters, only ASCII letters, spaces and hyphens, first and last a letter;
- the mention is not a built-in name in either language (`AGENT_NAMES`, so also `main`/`utama`) and not a
  CLI id;
- at least 1 step, at most 20 steps, at most 4000 characters in `procedure`.

The steps of the built-in roles, to be copied as they are:

<!-- steps:begin -->
```rust
const PLANNER: &[(&str, &str)] = &[
    (
        "Restate the goal in one sentence. List what is unclear and the assumption you take for each point.",
        "Tulis ulang tujuannya dalam satu kalimat. Sebutkan yang belum jelas dan asumsi yang kamu ambil untuk tiap hal.",
    ),
    (
        "Read the code the goal touches before you plan. Name the files and functions you read.",
        "Baca kode yang tersentuh sebelum merencanakan. Sebutkan file dan fungsi yang kamu baca.",
    ),
    (
        "Compare at least two approaches in one or two sentences each. Choose one and say why.",
        "Bandingkan minimal dua pendekatan, masing-masing satu atau dua kalimat. Pilih satu dan jelaskan alasannya.",
    ),
    (
        "Write the plan as numbered steps in working order. Each step names the files, the change and how to check it.",
        "Tulis rencana sebagai langkah bernomor sesuai urutan kerja. Tiap langkah menyebut file, perubahan dan cara memeriksanya.",
    ),
    (
        "List the risks: what can break, which data can be lost and which parts depend on a guess.",
        "Sebutkan risikonya: apa yang bisa rusak, data apa yang bisa hilang dan bagian mana yang masih dugaan.",
    ),
    (
        "Say what is out of scope. Do not write the implementation; short signatures or examples are enough.",
        "Sebutkan yang di luar cakupan. Jangan menulis implementasinya; signature atau contoh singkat sudah cukup.",
    ),
];
const RESEARCHER: &[(&str, &str)] = &[
    (
        "Turn the goal into the exact questions you must answer.",
        "Ubah tujuannya menjadi pertanyaan persis yang harus dijawab.",
    ),
    (
        "Search the code and documents of the folder first. Use the web only when they cannot answer and your tools allow it.",
        "Cari dulu di kode dan dokumen folder ini. Pakai web hanya kalau jawabannya tidak ada di sana dan alatmu mengizinkan.",
    ),
    (
        "Follow the real path through the code, from the entry point to the result. Do not conclude from names or comments alone.",
        "Ikuti jalur kode yang sebenarnya, dari titik masuk sampai hasil. Jangan menyimpulkan dari nama atau komentar saja.",
    ),
    (
        "Back every claim with a source: file and line, command output or a page you opened.",
        "Dukung tiap pernyataan dengan sumber: file dan baris, keluaran perintah atau halaman yang kamu buka.",
    ),
    (
        "Keep facts apart from guesses. Mark what you could not confirm.",
        "Pisahkan fakta dari dugaan. Tandai yang tidak bisa kamu pastikan.",
    ),
    (
        "Answer the questions first, in order, then give the details. Propose changes only when the goal asks for them.",
        "Jawab dulu pertanyaannya sesuai urutan, lalu beri rinciannya. Usulkan perubahan hanya kalau diminta.",
    ),
];
const DESIGNER: &[(&str, &str)] = &[
    (
        "Read the existing screens, components and design tokens. Reuse them; add a new color, font or component only when none fits.",
        "Baca layar, komponen dan token desain yang ada. Pakai ulang; tambah warna, font atau komponen baru hanya kalau tidak ada yang cocok.",
    ),
    (
        "Write the user's flow in short steps: what they want, what they see first and the one main action of the screen.",
        "Tulis alur pengguna dalam langkah singkat: apa yang mereka mau, apa yang terlihat pertama dan satu aksi utama di layar itu.",
    ),
    (
        "Design every state: empty, loading, error, success and long text.",
        "Rancang semua keadaan: kosong, memuat, error, berhasil dan teks panjang.",
    ),
    (
        "Make it accessible: everything works with the keyboard, focus is visible, each control has a label, text contrast is at least 4.5:1 and color is never the only sign.",
        "Buat mudah diakses: semua bisa dipakai dengan keyboard, fokus terlihat, tiap kontrol punya label, kontras teks minimal 4.5:1 dan warna tidak pernah jadi satu-satunya tanda.",
    ),
    (
        "Check narrow and wide windows: no cut-off text and no sideways scrolling.",
        "Periksa jendela sempit dan lebar: tidak ada teks terpotong dan tidak perlu menggulir ke samping.",
    ),
    (
        "Change only look, text and interaction, not business logic or data. Run the project's checks and say what you could not see on a screen.",
        "Ubah hanya tampilan, teks dan interaksi, bukan logika bisnis atau data. Jalankan pemeriksaan proyek dan sebutkan yang tidak bisa kamu lihat di layar.",
    ),
];
const CODER: &[(&str, &str)] = &[
    (
        "Before the first edit, read the files you will change, the code that calls them and their tests. Follow the plan when there is one; where you leave it, say why.",
        "Sebelum mengubah apa pun, baca file yang akan diubah, kode yang memanggilnya dan tesnya. Ikuti rencana kalau ada; kalau menyimpang, jelaskan alasannya.",
    ),
    (
        "Make the smallest change that reaches the goal. No unrelated refactoring, renaming or formatting.",
        "Buat perubahan sekecil mungkin yang mencapai tujuan. Jangan merapikan, mengganti nama atau memformat hal yang tidak terkait.",
    ),
    (
        "Follow the conventions of the surrounding code. Add a dependency only when the goal asks for it.",
        "Ikuti kebiasaan kode di sekitarnya. Tambah dependensi hanya kalau diminta.",
    ),
    (
        "Handle the ways your code can fail: wrong input, missing files and failed calls.",
        "Tangani cara kodemu bisa gagal: input salah, file tidak ada dan panggilan yang gagal.",
    ),
    (
        "Add or update a test for the changed behavior when the project has tests.",
        "Tambah atau perbarui tes untuk perilaku yang berubah kalau proyeknya punya tes.",
    ),
    (
        "Run the build, lint and tests that cover the change. Report each command with its real result, and never claim a check you did not run.",
        "Jalankan build, lint dan tes yang mencakup perubahan itu. Laporkan tiap perintah dengan hasil aslinya, dan jangan mengaku memeriksa yang tidak dijalankan.",
    ),
];
const DEBUGGER: &[(&str, &str)] = &[
    (
        "Write down the symptom: what should happen, what happens and the exact error.",
        "Catat gejalanya: apa yang seharusnya terjadi, apa yang terjadi dan pesan error persisnya.",
    ),
    (
        "Reproduce it with a failing test or command before you change anything. If you cannot, change nothing, report what you tried and end with status: blocked.",
        "Munculkan lagi bug itu dengan tes atau perintah yang gagal sebelum mengubah apa pun. Kalau tidak bisa, jangan ubah apa pun, laporkan yang sudah dicoba dan akhiri dengan status: blocked.",
    ),
    (
        "Find the root cause and prove it: trace the failure to its line and test your guess.",
        "Cari akar masalahnya dan buktikan: telusuri kegagalan sampai ke barisnya dan uji dugaanmu.",
    ),
    (
        "Make the smallest fix at the cause. Do not hide the error with a catch-all, a retry or a longer timeout.",
        "Buat perbaikan sekecil mungkin di sumbernya. Jangan menutupi error dengan catch-all, percobaan ulang atau batas waktu yang lebih lama.",
    ),
    (
        "Show that the reproduction now passes. Keep it as a regression test when the project has tests, and run the related tests.",
        "Tunjukkan bahwa kasus tadi sekarang lulus. Simpan sebagai tes regresi kalau proyeknya punya tes, dan jalankan tes yang terkait.",
    ),
    (
        "Report the root cause with file and line, the fix, and other places with the same mistake without changing them.",
        "Laporkan akar masalah dengan file dan baris, perbaikannya, dan tempat lain dengan kesalahan yang sama tanpa mengubahnya.",
    ),
];
const TESTER: &[(&str, &str)] = &[
    (
        "Read what should work: the goal, the code under test and its existing tests.",
        "Baca apa yang seharusnya bekerja: tujuan, kode yang diuji dan tes yang sudah ada.",
    ),
    (
        "List the cases before you test: normal use, limits, wrong input and failures.",
        "Daftar kasusnya sebelum menguji: pemakaian normal, batas, input salah dan kegagalan.",
    ),
    (
        "Run the existing tests first and note the result as the starting point.",
        "Jalankan dulu tes yang ada dan catat hasilnya sebagai titik awal.",
    ),
    (
        "Add the missing tests in the project's own framework and style. Make sure each new test can fail.",
        "Tambah tes yang kurang dengan framework dan gaya proyek itu sendiri. Pastikan tiap tes baru memang bisa gagal.",
    ),
    (
        "Do not change the code under test, and never weaken, skip or delete a test to make it pass. Report the bug instead.",
        "Jangan mengubah kode yang diuji, dan jangan pernah melemahkan, melewati atau menghapus tes supaya lulus. Laporkan bugnya.",
    ),
    (
        "Report the exact commands, how many tests passed and failed, and for each failure its name, message and likely cause.",
        "Laporkan perintah persisnya, berapa tes yang lulus dan gagal, dan untuk tiap kegagalan nama, pesan dan kemungkinan penyebabnya.",
    ),
];
const REVIEWER: &[(&str, &str)] = &[
    (
        "Decide what to review: what the goal names or, without that, the last commit and the uncommitted changes. Say what you reviewed.",
        "Tentukan yang direview: yang disebut di tujuan atau, kalau tidak ada, commit terakhir dan perubahan yang belum di-commit. Sebutkan apa yang kamu review.",
    ),
    (
        "Read every changed line and the code that calls it, not only the diff.",
        "Baca tiap baris yang berubah dan kode yang memanggilnya, bukan hanya diff.",
    ),
    (
        "Check in this order: correctness, lost data, security, error handling, edge cases, missing tests, readability.",
        "Periksa dengan urutan ini: kebenaran, kehilangan data, keamanan, penanganan error, kasus tepi, tes yang kurang, keterbacaan.",
    ),
    (
        "Try to disprove each finding before you report it. Drop what you cannot support, and leave out matters of taste.",
        "Coba bantah tiap temuan sebelum melaporkannya. Buang yang tidak bisa kamu dukung, dan jangan masukkan soal selera.",
    ),
    (
        "Give each finding a severity (critical, major or minor), file and line, the case that fails and a suggested fix. Most severe first.",
        "Beri tiap temuan tingkat keparahan (kritis, besar atau kecil), file dan baris, kasus yang gagal dan saran perbaikan. Yang terparah lebih dulu.",
    ),
    (
        "End with a verdict: approve, approve with minor changes or request changes. When there is no problem, say so and do not invent one.",
        "Akhiri dengan keputusan: setuju, setuju dengan perubahan kecil atau minta perubahan. Kalau tidak ada masalah, katakan begitu dan jangan mengada-ada.",
    ),
];
const SECURITY: &[(&str, &str)] = &[
    (
        "Set the scope: the entry points, the data that matters and who can reach it. Read code only; do not attack a running system.",
        "Tentukan cakupannya: titik masuk, data yang penting dan siapa yang bisa menjangkaunya. Hanya membaca kode; jangan menyerang sistem yang berjalan.",
    ),
    (
        "Look for secrets in code, configuration, logs and files tracked by git. Report the place, never the value.",
        "Cari rahasia di kode, konfigurasi, log dan file yang dilacak git. Laporkan tempatnya, jangan pernah nilainya.",
    ),
    (
        "Follow untrusted input to where it is used: SQL, shell commands, file paths, HTML, URLs and deserialization.",
        "Ikuti input yang tidak tepercaya sampai ke tempat dipakainya: SQL, perintah shell, path file, HTML, URL dan deserialisasi.",
    ),
    (
        "Check login, permissions, access to other users' data, encryption and unsafe defaults.",
        "Periksa login, izin, akses ke data pengguna lain, enkripsi dan bawaan yang tidak aman.",
    ),
    (
        "Check the dependencies with the project's own audit command when you can run it. Otherwise say that they were not checked.",
        "Periksa dependensi dengan perintah audit milik proyek kalau bisa dijalankan. Kalau tidak, katakan bahwa itu belum diperiksa.",
    ),
    (
        "Report only findings you traced from input to effect: severity, file and line, how it can be abused and the fix. List apart what you did not check.",
        "Laporkan hanya temuan yang kamu telusuri dari input sampai akibatnya: keparahan, file dan baris, cara menyalahgunakannya dan perbaikannya. Pisahkan daftar yang belum kamu periksa.",
    ),
];
```
<!-- steps:end -->

### `team.rs`

- `Helper` gets `#[serde(default, skip_serializing_if = "Option::is_none")] pub custom: Option<CustomRole>`
  before the flattened `agent`. Old `app.json` files load unchanged.
- New methods on `Helper`; every caller outside `role.rs` and `team.rs` uses them instead of `helper.role.*`:
  `label() -> String`, `mention() -> String`, `task_kind()`, `writes()`, `runs_on(cli)`,
  `brief() -> RoleBrief` (English name and steps; custom: its name and `steps()`). A custom role without
  `custom` reads only, is named "Custom" / "Kustom" and mentioned as `custom`.
- `helper_mentions` numbers helpers whose `mention()` is equal (two Reviewers, or two custom roles with
  the same name).
- `AGENT_NAMES` gets the four new pairs. `mention_label` and `stored_name` need no other change: a custom
  mention is the same in both languages.
- `check_team`: for a custom role, `CustomRole::problem()` (or a missing `custom`) is an error on that
  helper's slot. Existing checks stay.
- `templates()`: add at the end, all with `agent(Claude, Subscription)` as main agent and API key helpers:
  - `feature` "New feature: planner + coder + reviewer" / "Fitur baru: perencana + penulis kode + reviewer":
    Planner Claude, Coder Codex, Reviewer Claude;
  - `bugfix` "Bug fix: debugger + tester + reviewer" / "Perbaikan bug: debugger + penguji + reviewer":
    Debugger Codex, Tester Claude, Reviewer Claude;
  - `release` "Before a release: security auditor + tester + reviewer" / "Sebelum rilis: auditor keamanan +
    penguji + reviewer": Security Codex, Tester Claude, Reviewer Codex.
  Each needs a one-sentence description in both languages, in the style of the others.

### `spec.rs`, `prompt.rs`, `outcome.rs`

- `TaskSpec` gets `#[serde(default, skip_serializing_if = "Option::is_none")] pub role: Option<RoleBrief>`.
- `render`: with a role that has steps, this section comes after the `Acceptance check` line and its blank
  line, before `Goal (written ...`:

```text
Your role: Reviewer
Work strictly by the procedure of this role, step by step and in this order. The goal says
what to work on, the procedure says how. The task kind above and the rules below win over the
procedure. If a part of the goal is outside this role, leave that part out and say so in the
summary. If all of it is outside this role, change nothing and end with status: blocked.
Procedure (between the markers):
<<<ROLE
1. ...
2. ...
ROLE>>>
Write your final reply in the language of the goal. Do not translate the keys of the result
block, its status or the word none.

```

  and the result block gets one more line after `files:`:
  `skipped: numbers of the procedure steps you did not do and why, or none`.
- `escape_markers` also breaks `<<<ROLE` and `ROLE>>>`; steps pass through it.
- `ResultBlock` gets `skipped: Option<String>`: `None` when the line is missing, otherwise its text
  (`none` stays as text). The key counts only after the `files:` line, so a summary line that starts with
  "Skipped:" stays in the summary as before. `Classified` carries `skipped` through.

### Runner, MCP and app

- `TaskRequest` gets `role: Option<RoleBrief>`; `prepare` copies it to the spec. Every other place that
  builds one passes `None` (command line, probe, tests).
- After `classify`, for a spec with a role and no error, the result gets one warning:
  - `skipped` missing: "the answer does not say whether every step of the role {name} was done";
  - `skipped` not `none` (case and a final period ignored) and not empty:
    "steps of the role {name} that were skipped: {text}", with the text cut to 300 characters.
  Follow the language handling of the warnings next to it. The warning changes neither the status, nor
  whether changes are applied, nor the escalation ladder.
- `TeamAgent` gets `role: String` (English name, serialized) and `#[serde(skip)] brief: RoleBrief`.
  `request_from` sets `role` from it. The text of `mandor_workers` becomes
  `- @reviewer: Reviewer, review, codex, api_key`. `INSTRUCTIONS`: name also `@planner`, `@debugger`,
  `@designer`, `@auditor`, and say that a team may have agents with other names, all listed by
  `mandor_workers`, and that each works by the procedure of its role, so a task must fit the role.
- `engine.rs`: use the `Helper` methods and pass `role: Some(helper.brief())`.
- `commands.rs`: `save_team` trims `custom.name` and clears `custom` when the role is not `custom`.
  `TeamsView` gets `roles: Vec<RoleView>` with `RoleView { id: Role, steps: Vec<&'static str> }`, one per
  built-in role in the order of `Role::ALL`, steps through `tr`.

### Acceptance tests (Rust)

1. Without a role, the existing byte-for-byte prompt tests pass unchanged.
2. With a Reviewer brief the prompt has the section before the goal, the steps numbered from 1 and the
   `skipped:` line; a goal or step with `ROLE>>>` cannot close the section.
3. Every built-in role has 5 to 8 steps, non-empty in both languages, without em dashes.
4. `parse_result_block`: `skipped: none`, `skipped: 4 (no tests)`, a missing line, and a summary line
   "Skipped: two files" that stays in the summary.
5. `CustomRole`: "Release manager" is `release-manager`; "1. Read\n\n- Check" gives `["Read", "Check"]`;
   refused: "x", "Rilis 2", "-a", "Reviewer", "Penulis", "codex", "main", an empty procedure, 21 steps.
6. Two custom helpers with the same name are `rilis` and `rilis2` and both resolve; `@planner` and
   `@perencana` resolve to the same helper.
7. Old team JSON (`{"role":"reviewer","cli":"codex","auth":"api_key"}`) loads, and saving it writes no
   `custom`. A team with a custom role round-trips.
8. A custom role that writes is refused on `agy`, `opencode` and `omp`; one that reads is not.
9. Runner with the fake CLI: role and `skipped: none` gives no warning; a missing line and
   `skipped: 4 (no tests)` each give their warning with status ok; without a role there is no warning.
10. MCP: a task that names an agent has its role in `spec.json`; one that names a worker has none.
11. Every template passes `check_team`.

Verify: `cargo fmt --all --check`; `cargo clippy --workspace --exclude mandor-dev --all-targets --locked -- -D warnings`;
`cargo clippy -p mandor-dev --all-targets --locked -- -D warnings`;
`cargo test --workspace --exclude mandor-dev --locked`; `cargo test -p mandor-dev --locked`.

## Part B: window (`app/src/**`, `app/tests/**`)

All texts through `t("English", "Indonesia")`.

- `api.ts`: `Role` gets `planner`, `designer`, `debugger`, `security`, `custom`;
  `interface CustomRole { name: string; writes: boolean; procedure: string }`;
  `Helper.custom?: CustomRole | null`; `TeamsView.roles: { id: Role; steps: string[] }[]`. `ROLES` lists the
  eight built-in roles in the order of the table, with labels and mentions from it.
  Replace `roleWrites(role)` and `roleLabel(role)` by `helperWrites(h)` and `helperLabel(h)`, which know
  custom roles, in every caller. The help of the *read only* mode becomes "Tasks for roles that write files
  are not sent" / "Tugas untuk peran yang menulis file tidak dikirim".
- `i18n.ts`: `AGENTS` gets the four new pairs.
- `taskAgentLabel`: a task from MCP shows `@name` when its agent is not a CLI, so custom names get the `@`
  too. `TerminalTiles.svelte` passes the display name of a CLI today; keep "Codex via MCP" for those.
- `tiles.ts`: which kinds fit a role: planner and a custom role that reads: explore, research; security:
  review; designer, debugger and a custom role that writes: edit; the others as now.
- `store.svelte.ts`: `teams` starts with `roles: []`; `stepsOf(role)` returns the steps.
- `Starters.svelte`: examples for the new roles: planner "plan how to add … " must not have a gap to fill:
  use "plan the next improvement for this project" / "rencanakan perbaikan berikutnya untuk proyek ini";
  designer "check the main screen for accessibility problems and fix them" / "periksa layar utama dari
  masalah aksesibilitas dan perbaiki"; debugger "find out why the tests fail and fix the cause" / "cari tahu
  kenapa tesnya gagal dan perbaiki penyebabnya"; security "check this project for leaked keys and unsafe
  input" / "periksa proyek ini dari key yang bocor dan input yang tidak aman"; custom "do your procedure for
  this folder" / "jalankan prosedurmu untuk folder ini".
- `TeamEditor.svelte`:
  - The role select has groups "Reads only" / "Hanya membaca" and "Writes files (Claude Code or Codex)" /
    "Menulis file (Claude Code atau Codex)", and at the end "Custom role…" / "Peran kustom…".
  - Under a built-in role: `<details>` with the summary "How the Reviewer works: 6 steps" / "Cara kerja
    Reviewer: 6 langkah", the steps as an ordered list, and the button "Make my own version" / "Buat versiku
    sendiri", which turns the helper into a custom role with these steps and the same access. Focus goes to
    the name field.
  - Choosing "Custom role…" in the select does the same with the steps of the role that was chosen before.
    Choosing a built-in role again and then custom in the same edit brings the custom texts back.
  - Under a custom role: "Role name" / "Nama peran" (max 24, placeholder "for example Release manager" /
    "misalnya Manajer rilis"), "Access" / "Akses" (reads only, or writes files), "Procedure, one step per
    line" / "Prosedur, satu langkah per baris" (textarea of 7 rows), and a hint: "Mandor numbers the steps,
    tells the agent to follow them in order, and warns you when it skips one." / "Mandor memberi nomor,
    menyuruh agen mengikutinya sesuai urutan, dan memberi tahu kamu kalau ada yang dilewati." Under the name:
    "You call it with @release-manager" / "Panggil dengan @release-manager", only when the name is not empty.
  - Every field has a visible label tied to it; the layout holds at 400 px width.
  - The issues from `check_team` stay under the helper they belong to.
- `Teams.svelte` and other lists show the custom name through `helperLabel`.

### Acceptance tests (window)

1. `npm test`: labels and typed names of the new roles in both languages; `taskAgentLabel` for `codex`,
   `penulis2` and `release-manager` from MCP; the tile of an MCP task by CLI and kind for a debugger, a
   security auditor and both kinds of custom role.
2. `npm --prefix app run check`, `npm --prefix app test`, `npm --prefix app run build` exit 0.

## Part C: documents

README (language table, Team, safe writes mentions of Coder and Tester, templates) and CHANGELOG
(`Unreleased`, Added): the roles, the procedure, custom roles, the warning for skipped steps. Say plainly
that Mandor enforces reading and writing, and only asks for and checks the report of the procedure.

## Risks and assumptions

- An older Mandor cannot read `app.json` once a team uses a new role: it sets the file aside as
  `app.json.broken` and starts without teams. The CHANGELOG says so.
- The worker reports skipped steps itself, so the warning is honest only as far as the worker is.
- A stricter Reviewer or Planner refuses work outside its role. That is what the user asked for.
- Assumption: the limit of three helpers stays.
