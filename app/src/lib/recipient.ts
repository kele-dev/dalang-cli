// Who gets a message, which earlier tasks it carries, and the message box's text helpers.
// Pure functions: no Svelte, no DOM, so node can test them (tests/recipient.test.mjs).
// Typed names and commands, in either language, become the stored ones here.
import { isAgentName, mentionId, mentionLabel, t } from "./i18n.ts";

/** A slash command: the name the code uses (the English one), then the Indonesian one. */
const COMMAND_NAMES = [
  ["help", "help"],
  ["use", "pakai"],
  ["new", "baru"],
  ["limit", "batas"],
  ["budget", "anggaran"],
  ["mode", "mode"],
  ["tasks", "tasks"],
  ["cancel", "cancel"],
  ["workers", "workers"],
  ["team", "tim"],
  ["config", "config"],
  ["clear", "clear"],
  ["undo", "undo"],
  ["diff", "diff"],
  ["check", "cek"],
  ["setup", "setup"],
  ["permissions", "izin"],
  ["usage", "usage"],
] as const;

export type CommandId = (typeof COMMAND_NAMES)[number][0];

/** The command a typed name means, in either language; null when unknown. */
export function commandId(name: string): CommandId | null {
  const n = name.toLowerCase();
  return COMMAND_NAMES.find(([en, id]) => en === n || id === n)?.[0] ?? null;
}

/** The name shown in the chosen language. */
export function commandName(command: CommandId): string {
  const names = COMMAND_NAMES.find(([en]) => en === command)!;
  return t(names[0], names[1]);
}

/** The argument that takes a setting away: "/limit remove", "/batas hapus". */
export function isRemoveWord(arg: string): boolean {
  return ["remove", "hapus"].includes(arg.toLowerCase());
}

export interface RecipEntry {
  task_id: string;
  agent: string;
  goal: string;
  created: number;
  origin?: "app" | "mcp";
}

export interface ContextRef {
  task_id: string;
  agent: string;
  goal: string;
}

export interface Word {
  start: number;
  end: number;
  /** Includes the "@". */
  text: string;
}

/**
 * CLI ids that exactly one helper uses, each with that helper's mention. `@codex` names
 * the helper this way, as `resolve_mention` in mandor-core does. `mentions` is in the
 * order of `helpers`.
 */
export function cliMentions(helpers: { cli: string }[], mentions: string[]): Map<string, string> {
  const out = new Map<string, string>();
  helpers.forEach((h, i) => {
    const mention = mentions[i];
    if (mention && helpers.filter((x) => x.cli === h.cli).length === 1) out.set(h.cli, mention);
  });
  return out;
}

/**
 * Splits a line into agent and goal. A first "@word" that is neither an agent nor a path
 * comes back as `unknown`, so that the message is not sent to another agent by itself.
 * `picked` holds the paths chosen from the list.
 */
export function parseLine(
  line: string,
  team: string[],
  byCli: ReadonlyMap<string, string> = new Map(),
  picked: ReadonlySet<string> = new Set(),
): { agent: string | null; goal: string; unknown: string | null } {
  const m = /^@(\S+)\s*([\s\S]*)$/.exec(line);
  if (!m) return { agent: null, goal: line, unknown: null };
  const raw = m[1] ?? "";
  const word = raw.replace(/[,;:!?.]+$/, "");
  const name = word.toLowerCase();
  const id = mentionId(name);
  const agent = id === "utama" || team.includes(id) ? id : byCli.get(name);
  if (agent) return { agent, goal: m[2] ?? "", unknown: null };
  // A path stays part of the goal.
  if (/[/\\.]/.test(word) || picked.has(raw) || picked.has(word)) return { agent: null, goal: line, unknown: null };
  return { agent: null, goal: line, unknown: word || raw };
}

/**
 * History lines (oldest first) with a leading agent name shown in the chosen language, then
 * without duplicates: the newest one stays. Paths and unknown words stay as they are.
 */
export function historyLines(lines: string[]): string[] {
  const shown = lines.map((line) =>
    line.replace(/^@([a-z]+\d*)(?=[,;:!?.]*(?:\s|$))/i, (whole, name: string) =>
      isAgentName(name) ? `@${mentionLabel(mentionId(name))}` : whole,
    ),
  );
  return shown.filter((line, i) => shown.lastIndexOf(line) === i);
}

/** The entries of the file list that hold `query`, so an old list never fits a newer word. */
export function matchingFiles(files: string[], query: string): string[] {
  const fold = (s: string) => s.toLowerCase().replaceAll("\\", "/");
  const q = fold(query);
  return files.filter((f) => fold(f).includes(q));
}

/** Decision 11: the pick, else the newest window task after the mark, else the only helper. */
export function receiver(o: { pick: string | null; entries: RecipEntry[]; mark: number; team: string[] }): string | null {
  if (o.pick && o.team.includes(o.pick)) return o.pick;
  const last = [...o.entries]
    .reverse()
    .find((e) => e.created > o.mark && e.origin !== "mcp" && o.team.includes(e.agent));
  if (last) return last.agent;
  return o.team.length === 1 ? (o.team[0] ?? null) : null;
}

/** The newest 10 window tasks after the mark, oldest first. The prompt takes at most 5. */
export function contextRefs(entries: RecipEntry[], mark: number): ContextRef[] {
  return entries
    .filter((e) => e.created > mark && e.origin !== "mcp")
    .slice(-10)
    .map(({ task_id, agent, goal }) => ({ task_id, agent, goal }));
}

/** The "@word" under the caret, also in the middle of a text; null otherwise. */
export function wordAt(text: string, caret: number): Word | null {
  let start = caret;
  while (start > 0 && !/\s/.test(text.charAt(start - 1))) start--;
  if (text.charAt(start) !== "@") return null;
  let end = caret;
  while (end < text.length && !/\s/.test(text.charAt(end))) end++;
  return { start, end, text: text.slice(start, end) };
}

/** Puts the pick in place of the word. A space follows unless the text already has one there. */
export function applyPick(text: string, w: Word, name: string): { text: string; caret: number } {
  const after = text.slice(w.end);
  const rep = `@${name}` + (after === "" || !/^\s/.test(after) ? " " : "");
  return { text: text.slice(0, w.start) + rep + after, caret: w.start + rep.length };
}

/** /limit: a whole number of minutes, 1 to 600. */
export function parseMinutes(s: string): number | null {
  const t = s.trim();
  if (!/^\d+$/.test(t)) return null;
  const n = Number(t);
  return n >= 1 && n <= 600 ? n : null;
}

/**
 * /budget: USD above 0; a comma is read as a decimal point. A separator before exactly three
 * digits could also mean thousands ("1.000", "1,000"), so that is refused; "0.125" is not.
 */
export function parseBudget(s: string): number | null {
  if (/^\s*[1-9]\d*[.,]\d{3}(?!\d)/.test(s)) return null;
  const t = s.trim().replace(",", ".");
  if (!/^\d+(\.\d+)?$/.test(t)) return null;
  const n = Number(t);
  return n > 0 ? n : null;
}

/**
 * The paths a writing agent's message names: each "@word" as typed, without punctuation that
 * ends a sentence after it, without duplicates, and never an agent or "utama".
 */
export function scopeOf(goal: string, team: string[]): string[] {
  const out: string[] = [];
  for (const s of goal.matchAll(/(?:^|\s)@([^\s@]+)/g)) {
    const w = (s[1] ?? "").replace(/[,;:!?)\]"'.]+$/, "");
    const low = w.toLowerCase();
    const id = mentionId(low);
    if (!w || id === "utama" || team.includes(id) || out.includes(w)) continue;
    out.push(w);
  }
  return out;
}
