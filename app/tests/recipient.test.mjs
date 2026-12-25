import { test } from "node:test";
import assert from "node:assert/strict";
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
} from "../src/lib/recipient.ts";

const TEAM = ["penulis", "reviewer"];
const e = (agent, created, origin) => ({ task_id: `t-${agent}-${created}`, agent, goal: `tugas ${created}`, created, origin });

test("a line: agent, goal and a leading path", () => {
  assert.deepStrictEqual(parseLine("@penulis perbaiki login", TEAM), { agent: "penulis", goal: "perbaiki login", unknown: null });
  assert.deepStrictEqual(parseLine("@utama cek", TEAM), { agent: "utama", goal: "cek", unknown: null });
  assert.deepStrictEqual(parseLine("@src/auth fix login", TEAM), { agent: null, goal: "@src/auth fix login", unknown: null });
  assert.deepStrictEqual(parseLine("cek src", TEAM), { agent: null, goal: "cek src", unknown: null });
});

test("the receiver: pick, newest window task after the mark, one helper", () => {
  assert.equal(receiver({ pick: "reviewer", entries: [e("penulis", 1)], mark: 0, team: TEAM }), "reviewer");
  // A pick that is no longer in the Tim is skipped.
  assert.equal(receiver({ pick: "lama", entries: [e("penulis", 1)], mark: 0, team: TEAM }), "penulis");
  // The newest entry from MCP does not count.
  assert.equal(receiver({ pick: null, entries: [e("penulis", 1), e("reviewer", 2, "mcp")], mark: 0, team: TEAM }), "penulis");
  // An entry before the mark does not count.
  assert.equal(receiver({ pick: null, entries: [e("penulis", 5)], mark: 10, team: TEAM }), null);
  assert.equal(receiver({ pick: null, entries: [e("penulis", 5)], mark: 10, team: ["penulis"] }), "penulis");
  // One helper only.
  assert.equal(receiver({ pick: null, entries: [], mark: 0, team: ["penulis"] }), "penulis");
  // No receiver.
  assert.equal(receiver({ pick: null, entries: [], mark: 0, team: TEAM }), null);
});

test("the context: newest 10 window tasks after the mark, oldest first", () => {
  const list = [e("penulis", 1), e("reviewer", 2, "mcp")];
  for (let i = 3; i <= 14; i++) list.push(e("penulis", i));
  const refs = contextRefs(list, 0);
  assert.equal(refs.length, 10);
  assert.equal(refs[0].task_id, "t-penulis-5");
  assert.equal(refs[9].task_id, "t-penulis-14");
  assert.deepStrictEqual(Object.keys(refs[0]), ["task_id", "agent", "goal"]);
  assert.equal(contextRefs(list, 10).length, 4);
});

test("the word under the caret", () => {
  assert.deepStrictEqual(wordAt("tolong @rev cek", 11), { start: 7, end: 11, text: "@rev" });
  // The caret in the middle of the word.
  assert.deepStrictEqual(wordAt("tolong @reviewer cek", 10), { start: 7, end: 16, text: "@reviewer" });
  assert.equal(wordAt("tolong @rev cek", 14), null);
  assert.equal(wordAt("foo@bar", 7), null);
});

test("the text and caret after a pick", () => {
  const t = "tolong @rev cek";
  assert.deepStrictEqual(applyPick(t, wordAt(t, 11), "reviewer"), { text: "tolong @reviewer cek", caret: 16 });
  assert.deepStrictEqual(applyPick("@pen", wordAt("@pen", 4), "penulis"), { text: "@penulis ", caret: 9 });
});

test("the limits: whole minutes 1 to 600, budget above 0", () => {
  assert.equal(parseMinutes("90"), 90);
  assert.equal(parseMinutes("601"), null);
  assert.equal(parseMinutes("1,5"), null);
  assert.equal(parseBudget("2"), 2);
  assert.equal(parseBudget("0,5"), 0.5);
  assert.equal(parseBudget("0"), null);
  assert.equal(parseBudget("abc"), null);
});

test("the scope: punctuation after a path is not part of it", () => {
  assert.deepStrictEqual(scopeOf("perbaiki @src/auth.rs, lalu @test/x.", TEAM), ["src/auth.rs", "test/x"]);
  assert.deepStrictEqual(scopeOf("@a; @b! @c? @d) @e] @f\" @g' @h:", TEAM), ["a", "b", "c", "d", "e", "f", "g", "h"]);
});

test("the scope: no duplicates, no agents, utama is never a path", () => {
  assert.deepStrictEqual(scopeOf("@a @a, @src/x", TEAM), ["a", "src/x"]);
  assert.deepStrictEqual(scopeOf("@penulis @utama @Reviewer @src/x", TEAM), ["src/x"]);
});

test("the scope: a name that starts with a dot stays whole", () => {
  assert.deepStrictEqual(scopeOf("cek @.github/workflows.", TEAM), [".github/workflows"]);
});

const line = (agent, goal, unknown = null) => ({ agent, goal, unknown });

test("punctuation after the agent's name does not count", () => {
  assert.deepStrictEqual(parseLine("@reviewer, cek", TEAM), line("reviewer", "cek"));
  assert.deepStrictEqual(parseLine("@Reviewer: cek", TEAM), line("reviewer", "cek"));
});

test("a CLI names the helper only when exactly one uses it", () => {
  const one = cliMentions([{ cli: "codex" }, { cli: "claude" }], TEAM);
  assert.deepStrictEqual(parseLine("@codex cek", TEAM, one), line("penulis", "cek"));
  const two = cliMentions([{ cli: "codex" }, { cli: "codex" }], TEAM);
  assert.deepStrictEqual(parseLine("@codex cek", TEAM, two), line(null, "@codex cek", "codex"));
});

test("an unknown word, a path and a picked file", () => {
  assert.deepStrictEqual(parseLine("@revewer cek", TEAM), line(null, "@revewer cek", "revewer"));
  assert.deepStrictEqual(parseLine("@revewer, cek", TEAM), line(null, "@revewer, cek", "revewer"));
  assert.deepStrictEqual(parseLine("@src/auth cek", TEAM), line(null, "@src/auth cek"));
  assert.deepStrictEqual(parseLine("@Makefile cek", TEAM), line(null, "@Makefile cek", "Makefile"));
  const picked = new Set(["Makefile"]);
  assert.deepStrictEqual(parseLine("@Makefile cek", TEAM, new Map(), picked), line(null, "@Makefile cek"));
});

test("an old file list is cut to the current word", () => {
  const files = ["src/auth/", "src/api.ts", "README.md"];
  assert.deepStrictEqual(matchingFiles(files, "SRC\\au"), ["src/auth/"]);
  assert.deepStrictEqual(matchingFiles(files, "revewer"), []);
});
