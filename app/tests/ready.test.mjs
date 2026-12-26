import { test } from "node:test";
import assert from "node:assert/strict";
import { agentState, bestTemplate, canUseLogin } from "../src/lib/ready.ts";

const agent = (cli, auth) => ({ cli, auth, model: null });
const team = (main, ...helpers) => ({ schema: "mandor.team/v0", id: "", name: "t", main, helpers });

/** Each CLI: installed, saved login, whether API key and subscription are usable for a helper. */
function detection(clis) {
  return {
    report: { workers: Object.entries(clis).map(([cli, c]) => ({ cli, installed: c.installed ?? true })) },
    clis: Object.entries(clis).map(([cli, c]) => ({
      cli,
      version: null,
      saved_login: c.login === undefined ? null : c.login,
      modes: [
        { auth: "api_key", usable: c.key ?? false, text: `${cli} key` },
        { auth: "subscription", usable: c.sub ?? false, text: `${cli} sub` },
      ],
    })),
  };
}

test("each need", () => {
  const d = detection({ claude: { installed: false }, codex: { login: false, sub: true, key: true }, agy: {} });
  assert.equal(agentState(agent("claude", "api_key"), null), null);
  assert.equal(agentState(agent("claude", "api_key"), d).need, "install");
  assert.equal(agentState(agent("omp", "api_key"), d).need, "install");
  assert.equal(agentState(agent("codex", "subscription"), d).need, "login");
  assert.deepStrictEqual(agentState(agent("codex", "api_key"), d), { need: "ready", text: "codex key" });
  assert.deepStrictEqual(agentState(agent("agy", "api_key"), d), { need: "mode", text: "agy key" });
});

test("a main Claude subscription is ready, and an unknown login is not missing", () => {
  const d = detection({ claude: { login: null } });
  assert.equal(agentState(agent("claude", "subscription"), d, true).need, "ready");
  assert.equal(agentState(agent("claude", "subscription"), d).need, "mode");
});

const TEMPLATES = [
  { id: "claude-codex", team: team(agent("claude", "subscription"), agent("codex", "api_key")) },
  { id: "codex-claude", team: team(agent("codex", "subscription"), agent("claude", "api_key")) },
];

test("the template that needs the least is suggested, the first one of equals", () => {
  const d = detection({ claude: { login: false }, codex: { login: true, sub: true } });
  assert.equal(bestTemplate(TEMPLATES, d).id, "codex-claude");
  const none = detection({ claude: { installed: false }, codex: { installed: false } });
  assert.equal(bestTemplate(TEMPLATES, none).id, "claude-codex");
  assert.equal(bestTemplate(TEMPLATES, null).id, "claude-codex");
  assert.equal(bestTemplate([], d), null);
});

test("the Codex login is offered only where the rules allow it", () => {
  const d = detection({ claude: { login: true }, codex: { login: true, sub: true } });
  const helper = agent("codex", "api_key");
  assert.equal(canUseLogin(team(agent("claude", "subscription"), helper), 0, d), true);
  assert.equal(canUseLogin(team(agent("codex", "subscription"), helper), 0, d), false);
  assert.equal(canUseLogin(team(agent("claude", "subscription"), helper, agent("codex", "subscription")), 0, d), false);
  const unknown = detection({ claude: { login: true }, codex: { login: null, sub: true } });
  assert.equal(canUseLogin(team(agent("claude", "subscription"), helper), 0, unknown), false);
});
