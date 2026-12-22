// Typed wrappers around the commands in app/src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";

export type CliId = "claude" | "codex" | "agy" | "opencode" | "omp";
export type AuthMode = "api_key" | "subscription";
export type Role = "researcher" | "reviewer" | "tester" | "coder";

export const CLI_NAMES: Record<CliId, string> = {
  claude: "Claude Code",
  codex: "Codex",
  agy: "Antigravity (agy)",
  opencode: "OpenCode",
  omp: "omp",
};
export const ALL_CLIS: CliId[] = ["claude", "codex", "agy", "opencode", "omp"];

export const ROLES: { id: Role; label: string; mention: string; available: boolean; since: string }[] = [
  { id: "researcher", label: "Peneliti", mention: "peneliti", available: true, since: "v0.2" },
  { id: "reviewer", label: "Reviewer", mention: "reviewer", available: true, since: "v0.2" },
  { id: "tester", label: "Penguji", mention: "penguji", available: false, since: "v0.3" },
  { id: "coder", label: "Penulis kode", mention: "penulis", available: false, since: "v0.3" },
];
export const roleLabel = (r: Role) => ROLES.find((x) => x.id === r)?.label ?? r;
export const authLabel = (m: AuthMode | string) => (m === "api_key" ? "API key" : "Langganan");

export interface Settings {
  first_run_done: boolean;
  keep_in_tray: boolean;
  experimental: CliId[];
}

export interface AppInfo {
  version: string;
  data_dir: string | null;
  policy_checked_on: string;
  warnings: string[];
  settings: Settings;
  key_store: boolean;
}

export interface ModeInfo {
  auth: AuthMode;
  usable: boolean;
  reason: string | null;
}

export interface WorkerInfo {
  cli: CliId;
  name: string;
  program: string | null;
  installed: boolean;
  path: string | null;
  supported: boolean;
  experimental: boolean;
  enabled: boolean;
  modes: ModeInfo[];
  active: number;
  tokens_today: {
    runs: number;
    input_tokens: number | null;
    output_tokens: number | null;
    cost_usd: number | null;
  } | null;
}

export interface WorkersReport {
  schema: string;
  version: string;
  policy_checked_on: string;
  in_ci: boolean;
  inside_worker: boolean;
  workers: WorkerInfo[];
}

export interface Detection {
  report: WorkersReport;
  clis: {
    cli: CliId;
    version: string | null;
    saved_login: boolean | null;
    modes: { auth: AuthMode; usable: boolean; text: string | null }[];
  }[];
}

export interface AgentSpec {
  cli: CliId;
  auth: AuthMode;
  model: string | null;
}
export interface Helper extends AgentSpec {
  role: Role;
}
export interface Team {
  schema: string;
  id: string;
  name: string;
  main: AgentSpec;
  helpers: Helper[];
}
export interface Template {
  id: string;
  name: string;
  description: string;
  team: Team;
}
export type Slot = { kind: "team" } | { kind: "main" } | { kind: "helper"; index: number };
export interface TeamIssue {
  slot: Slot;
  severity: "error" | "note";
  message: string;
  suggestion: string | null;
}
export interface TeamsView {
  teams: Team[];
  templates: Template[];
  mentions: [string, string[]][];
}

export interface Project {
  path: string;
  team_id: string | null;
  last_opened_unix: number;
}

export interface Usage {
  input_tokens: number | null;
  output_tokens: number | null;
  cache_read_tokens: number | null;
  cache_write_tokens: number | null;
  reasoning_tokens: number | null;
  cost_usd: number | null;
  cost_source: string;
}

export type RunStatus = "ok" | "failed" | "timeout" | "cancelled" | "denied" | "unavailable";

export interface WorkerResult {
  task_id: string;
  cli: CliId;
  model: string | null;
  auth_mode: AuthMode;
  status: RunStatus;
  error: { kind: string; message: string } | null;
  summary: string;
  final_text: string | null;
  files_changed: string[];
  warnings: string[];
  usage: Usage;
  duration_ms: number;
}

export type AgentEvent =
  | { type: "started"; session_id: string | null; model: string | null }
  | { type: "message"; text: string }
  | { type: "reasoning"; text: string }
  | { type: "tool_call"; name: string; detail: string | null }
  | { type: "tool_result"; ok: boolean }
  | { type: "file_change"; path: string; change: string }
  | { type: "usage"; usage: Usage; cumulative: boolean }
  | { type: "final"; text: string; is_error: boolean }
  | { type: "error"; message: string }
  | { type: "other"; raw_type: string };

export type Phase = "queued" | "running" | "done";

export interface TaskInfo {
  task_id: string;
  project: string;
  team_id: string;
  agent: string;
  cli: CliId;
  cli_name: string;
  auth: AuthMode;
  model: string | null;
  kind: string;
  goal: string;
  phase: Phase;
  result: WorkerResult | null;
}

export interface Counts {
  running: number;
  queued: number;
  paused: boolean;
}

export interface KeyStatus {
  var: string;
  used_by: string[];
  in_env: boolean;
  stored: boolean;
}

export interface Snapshot {
  task_id: string;
  state: string;
  result: WorkerResult | null;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  workersReport: () => invoke<WorkersReport>("workers_report"),
  detect: () => invoke<Detection>("detect"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  listTeams: () => invoke<TeamsView>("list_teams"),
  checkTeam: (team: Team) => invoke<TeamIssue[]>("check_team", { team }),
  saveTeam: (team: Team) => invoke<Team>("save_team", { team }),
  deleteTeam: (id: string) => invoke<void>("delete_team", { id }),
  listProjects: () => invoke<Project[]>("list_projects"),
  openProject: (path: string) => invoke<Project>("open_project", { path }),
  setProjectTeam: (path: string, teamId: string | null) =>
    invoke<void>("set_project_team", { path, teamId }),
  forgetProject: (path: string) => invoke<void>("forget_project", { path }),
  startTask: (project: string, mention: string, goal: string) =>
    invoke<TaskInfo>("start_task", { project, mention, goal }),
  cancelTask: (taskId: string) => invoke<boolean>("cancel_task", { taskId }),
  liveTasks: () => invoke<TaskInfo[]>("live_tasks"),
  counts: () => invoke<Counts>("counts"),
  setPaused: (paused: boolean) => invoke<void>("set_paused", { paused }),
  taskSnapshots: (taskIds: string[]) => invoke<Snapshot[]>("task_snapshots", { taskIds }),
  quitApp: () => invoke<void>("quit_app"),
  keyStatuses: () => invoke<KeyStatus[]>("key_statuses"),
  saveKey: (v: string, key: string) => invoke<void>("save_key", { var: v, key }),
  deleteKey: (v: string) => invoke<void>("delete_key", { var: v }),
  experimentalClis: () => invoke<[CliId, string][]>("experimental_clis"),
};

/** The last part of a folder path, for titles. */
export function folderName(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export function agentLabel(a: AgentSpec): string {
  return `${CLI_NAMES[a.cli]} · ${authLabel(a.auth)}${a.model ? ` · ${a.model}` : ""}`;
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
