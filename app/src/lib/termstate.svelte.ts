// What the window shows about the terminal panel, without loading the terminal itself
// (xterm.js loads the first time a terminal opens).

export type TermState = "starting" | "running" | "exited" | "failed";

export interface TermStatus {
  state: TermState;
  cliName: string | null;
  auth: string | null;
  /** Why it could not start. */
  message: string | null;
  /** How it ended: its exit code, null when unknown. */
  code: number | null;
}

/** Shown state per project folder. */
export const termStatus: Record<string, TermStatus> = $state({});

/** True while the folder's program runs. */
export function termRunning(project: string | null): boolean {
  return !!project && termStatus[project]?.state === "running";
}

/** True when a key event comes from inside a terminal, so the window's shortcuts leave it alone. */
export function fromTerminal(e: Event): boolean {
  const t = e.target;
  return t instanceof Element && !!t.closest(".xterm");
}
