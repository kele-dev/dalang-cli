// Typed wrappers around the commands in app/src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";

export type CliId = "claude" | "codex" | "agy" | "opencode" | "omp";
export type AuthMode = "api_key" | "subscription";

export interface AppInfo {
  version: string;
  data_dir: string | null;
  policy_checked_on: string;
  store_warning: string | null;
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

export const appInfo = () => invoke<AppInfo>("app_info");
export const workersReport = () => invoke<WorkersReport>("workers_report");

export const authLabel = (m: AuthMode) => (m === "api_key" ? "API key" : "Langganan");
