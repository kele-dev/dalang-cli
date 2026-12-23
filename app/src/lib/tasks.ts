// Plain helpers for the task list and the "file berubah" card: a task's status in a few
// words, times, and a compact folder tree of changed files.
import type { FileDiff, WriteOutcome } from "./api";

export type Tone = "accent" | "ok" | "bad" | "warn" | "muted";

export interface Status {
  /** Short label for the sidebar and the task header. */
  label: string;
  tone: Tone;
  /** Groups the sidebar: active tasks stay on top, done ones fold away. */
  group: "needs_you" | "active" | "done";
}

/**
 * A task's status, from its run state and the record of its changes. Changes that wait
 * for Terapkan or Buang count as "Menunggu kamu", whatever the run state.
 */
export function taskStatus(
  state: string | undefined,
  write: WriteOutcome | null,
  startedAt?: number,
  now = Date.now(),
  waitingApproval = false,
): Status {
  if (waitingApproval && state === "running") return { label: "Butuh izin", tone: "warn", group: "needs_you" };
  if (write && (write.state === "pending" || write.state === "conflict")) {
    return { label: write.state === "conflict" ? "Bentrok" : "Menunggu kamu", tone: "warn", group: "needs_you" };
  }
  switch (state) {
    case "running":
      return { label: startedAt ? `Jalan ${shortDuration(now - startedAt)}` : "Jalan", tone: "accent", group: "active" };
    case "queued":
      return { label: "Antre", tone: "muted", group: "active" };
    case "ok":
      return { label: "Selesai", tone: "ok", group: "done" };
    case "cancelled":
      return { label: "Dibatalkan", tone: "muted", group: "done" };
    case "failed":
    case "timeout":
    case "denied":
    case "unavailable":
      return { label: "Gagal", tone: "bad", group: "done" };
    case "detached":
      return { label: "Tidak diikuti", tone: "muted", group: "done" };
    default:
      return { label: "?", tone: "muted", group: "done" };
  }
}

/** "45d", "3m", "2j", "4h": a duration in its largest whole unit. */
export function shortDuration(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  if (s < 60) return `${s}d`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h}j`;
  return `${Math.floor(h / 24)}h`;
}

/** "45d", "2m 14d", "1j 5m": a duration in its two largest units. */
export function clockDuration(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  if (s < 60) return `${s}d`;
  const m = Math.floor(s / 60);
  if (m < 60) return s % 60 ? `${m}m ${s % 60}d` : `${m}m`;
  const h = Math.floor(m / 60);
  return m % 60 ? `${h}j ${m % 60}m` : `${h}j`;
}

/** "baru saja", "5m lalu", "2j lalu", "3h lalu". */
export function ago(at: number, now = Date.now()): string {
  const ms = now - at;
  return ms < 60_000 ? "baru saja" : `${shortDuration(ms)} lalu`;
}

export interface DiffStat {
  files: number;
  additions: number;
  deletions: number;
  /** Files without line counts (binary). */
  binary: number;
}

export function diffStat(files: FileDiff[]): DiffStat {
  let additions = 0;
  let deletions = 0;
  let binary = 0;
  for (const f of files) {
    if (f.additions == null) binary += 1;
    additions += f.additions ?? 0;
    deletions += f.deletions ?? 0;
  }
  return { files: files.length, additions, deletions, binary };
}

export interface TreeRow {
  /** Folder rows have no file. */
  file: FileDiff | null;
  /** The name shown: a folder path ("src/lib") or a file name. */
  name: string;
  depth: number;
}

/**
 * Changed files as a compact tree: folders that hold only one folder are joined
 * ("src/lib"), folders come before files, and both are sorted by name.
 */
export function fileTree(files: FileDiff[]): TreeRow[] {
  interface Node {
    dirs: Map<string, Node>;
    files: FileDiff[];
  }
  const root: Node = { dirs: new Map(), files: [] };
  for (const f of files) {
    const parts = f.path.split("/");
    parts.pop();
    let node = root;
    for (const p of parts) {
      let next = node.dirs.get(p);
      if (!next) {
        next = { dirs: new Map(), files: [] };
        node.dirs.set(p, next);
      }
      node = next;
    }
    node.files.push(f);
  }
  const rows: TreeRow[] = [];
  const walk = (node: Node, depth: number) => {
    for (const name of [...node.dirs.keys()].sort()) {
      let label = name;
      let child = node.dirs.get(name)!;
      while (child.files.length === 0 && child.dirs.size === 1) {
        const [only, next] = [...child.dirs.entries()][0]!;
        label = `${label}/${only}`;
        child = next;
      }
      rows.push({ file: null, name: label, depth });
      walk(child, depth + 1);
    }
    for (const f of [...node.files].sort((a, b) => a.path.localeCompare(b.path))) {
      rows.push({ file: f, name: f.path.split("/").pop() ?? f.path, depth });
    }
  };
  walk(root, 0);
  return rows;
}
