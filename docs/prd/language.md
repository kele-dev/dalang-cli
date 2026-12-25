# Language: English and Indonesian

## Goal

Every text of the app is available in English and in Indonesian, and the user picks the language. The
user asked for this on 2026-12-25: "all terms in English, or better, a choice of Indonesian and
English".

## Non-goals

- Other languages, and translating what a worker, a CLI or git says.
- The `mandor` command and `mandor mcp`: they are English and stay English.
- Translating records that are already stored (the note of an old task keeps its language).

## Decisions

1. **Default English**, for new and existing installations. The choice is in Settings (first item,
   `Language / Bahasa`: `English`, `Bahasa Indonesia`) and in the first-run window. It works at once,
   without a restart, and a running terminal or task is not touched.
2. **Both texts stand side by side in the code**: `t("Cancel", "Batalkan")` in the window and
   `tr!("Task done", "Tugas selesai")` in Rust. No key files: a text cannot be missing in one
   language, and a reader sees what is shown.
3. **Internal names do not change.** The stored name of an agent stays `peneliti`, `reviewer`,
   `penguji`, `penulis` (with its number) and `utama`, so old tasks, picks and Tim files keep working.
   Only what is shown and typed follows the language:

| Stored | English | Indonesian |
|---|---|---|
| `peneliti` | `@researcher` | `@peneliti` |
| `reviewer` | `@reviewer` | `@reviewer` |
| `penguji` | `@tester` | `@penguji` |
| `penulis`, `penulis2` | `@coder`, `@coder2` | `@penulis`, `@penulis2` |
| `utama` | `@main` | `@utama` |

   Both sets are understood in both languages, in the window and in `resolve_mention`.
4. **Slash commands** have a name in each language, and both always work: `/use` `/pakai`, `/new`
   `/baru`, `/limit` `/batas`, `/budget` `/anggaran`, `/team` `/tim`, `/check` `/cek`,
   `/permissions` `/izin`. The list and `/help` show the names of the chosen language. The others
   (`/help`, `/mode`, `/tasks`, `/cancel`, `/workers`, `/usage`, `/config`, `/clear`, `/undo`,
   `/diff`, `/setup`) are the same in both.
5. **Numbers, dates and durations** follow the language: `en-US` or `id-ID`; `45s 3m 2h 4d` in
   English, `45d 3m 2j 4h` in Indonesian.
6. **Words** (English / Indonesian): Team / Tim, Worker / Pekerja, Other workers / Pekerja lain,
   Conversation / Percakapan, Usage / Pemakaian, Settings / Pengaturan, Apply / Terapkan, Discard /
   Buang, Undo / Undo, Cancel / Batalkan, Researcher / Peneliti, Tester / Penguji, Coder / Penulis kode,
   Main agent / Agen utama, Helper / Agen pembantu, Subscription / Langganan, Write automatically with
   undo / Tulis otomatis dengan undo, Write with approval / Tulis dengan persetujuan, Read only / Baca
   saja, Allow once / Izinkan sekali, Allow for this task / Izinkan untuk tugas ini, Deny / Tolak.
   English texts are short, plain and in sentence case, and address the user as "you".

## Tasks

The rules of docs/prd/daily-use.md hold, except that window texts are now in two languages.

### L1 Rust

Files: `crates/mandor-core/src/{lang.rs (new), lib.rs, team.rs, write.rs, project_file.rs}`,
`crates/mandor-adapters/src/codex_app.rs`, `crates/mandor-term/src/{lib, plan}.rs`,
`app/src-tauri/src/*.rs`, and tests that expect a changed text.

- `lang.rs`: `enum Lang { En, Id }` (serde `en`, `id`; default `En`), `set_lang(Lang)` and `lang()`
  on an atomic, `tr!(en, id)` that gives a `String` and takes format arguments, `tr(en, id)` for
  `&'static str`. The process starts in English; only the app calls `set_lang`.
- App settings get `language` (default `en`, an unknown value counts as `en`); it is set at start and
  in `save_settings`, which also redraws the tray menu.
- Every Indonesian text that can reach a person goes through it, notifications, tray, dialogs and update
  notices too. A text that is computed once and kept (statics, `const` tables) must become a function.
- `resolve_mention` takes the English names too; `Role::mention()` stays the stored name, and
  `mention_label(&str) -> String` gives the shown one.
- Tests that expect an Indonesian text now expect the English one; a separate integration test (its own
  process) sets Indonesian and checks some texts from each place. No other assertion changes.

### L2 Window

Files: `app/src/**`, `app/index.html`, `app/tests/*`.

- `lib/i18n.ts` (pure, for node tests): `t(en, id)`, `lang()`, `setReader(fn)`, `mentionLabel`,
  `mentionId`, `number`, `date`. `lib/i18n.svelte.ts` holds the `$state` and registers the reader, so
  that every text changes at once. The language comes from the app settings; until they are loaded it is
  the last one from localStorage. `<html lang>` follows.
- Every text goes through `t`, also `title`, `aria-label`, `placeholder` and errors. A text in a module
  constant becomes a getter or a function: a constant would keep the language of the start.
- Typed names and commands are translated to the stored ones in one place (`recipient.ts`), and stored
  names to shown ones where they are drawn.
- Tests: mentions and commands in both languages, durations and numbers, a change of language at run
  time, and a check over `app/src` that finds Indonesian words outside the second argument of `t`.

### L3 Docs and check

README and CHANGELOG with the English labels and a line on the setting. The window check in both
languages with pictures of every page; no cut or overlapping text at 1120 and 820 px.

## Risks

- **A text that stays in the old language after a change**: a constant or a cached value. The check of
  L2 and one run that changes the language on every page look for it.
- **An agent's name in a message**: `@coder` typed in English must reach `penulis`, and a file or
  folder called `coder` still needs a `/`, as today.
