// App-wide state: settings, Tim, projects, the open project's conversation and live tasks.
// Svelte 5 runes in a module, shared by every component.
import { listen } from "@tauri-apps/api/event";
import {
  api,
  errorText,
  type AgentEvent,
  type AppInfo,
  type Counts,
  type Project,
  type TaskInfo,
  type Team,
  type TeamsView,
} from "./api";

export interface Entry {
  task_id: string;
  goal: string;
  agent: string;
  created: number;
}

export interface TaskView {
  info: TaskInfo | null;
  steps: AgentEvent[];
  /** Earlier tasks only have their result. */
  state: string;
}

export type View = "conversation" | "teams" | "workers" | "settings";

const MAX_ENTRIES = 200;
const MAX_STEPS = 2000;

function convKey(project: string) {
  return `mandor.conversation.${project}`;
}
function historyKey(project: string) {
  return `mandor.history.${project}`;
}

class AppStore {
  info: AppInfo | null = $state(null);
  error: string | null = $state(null);
  view: View = $state("conversation");
  teams: TeamsView = $state({ teams: [], templates: [], mentions: [] });
  projects: Project[] = $state([]);
  current: string | null = $state(null);
  counts: Counts = $state({ running: 0, queued: 0, paused: false });
  entries: Entry[] = $state([]);
  tasks: Record<string, TaskView> = $state({});
  showFirstRun = $state(false);
  confirmQuit = $state(false);
  /** A Tim to open in the editor (id, or "new:<template>"). */
  editTeam: string | null = $state(null);

  get project(): Project | null {
    return this.projects.find((p) => p.path === this.current) ?? null;
  }

  get team(): Team | null {
    const id = this.project?.team_id;
    return id ? (this.teams.teams.find((t) => t.id === id) ?? null) : null;
  }

  mentionsOf(teamId: string): string[] {
    return this.teams.mentions.find(([id]) => id === teamId)?.[1] ?? [];
  }

  async init() {
    try {
      this.info = await api.appInfo();
      this.showFirstRun = !this.info.settings.first_run_done;
      await Promise.all([this.loadTeams(), this.loadProjects()]);
      this.counts = await api.counts();
      for (const t of await api.liveTasks()) this.onTask(t);
      if (this.projects[0]) await this.selectProject(this.projects[0].path);
    } catch (e) {
      this.error = errorText(e);
    }
    await listen<TaskInfo>("mandor://task", (e) => this.onTask(e.payload));
    await listen<{ task_id: string; event: AgentEvent }>("mandor://step", (e) =>
      this.onStep(e.payload.task_id, e.payload.event),
    );
    await listen<Counts>("mandor://counts", (e) => (this.counts = e.payload));
    await listen<Counts>("mandor://confirm-quit", (e) => {
      this.counts = e.payload;
      this.confirmQuit = true;
    });
  }

  async loadTeams() {
    this.teams = await api.listTeams();
  }

  async loadProjects() {
    this.projects = await api.listProjects();
  }

  async openFolder(path: string) {
    const p = await api.openProject(path);
    await this.loadProjects();
    await this.selectProject(p.path);
  }

  async selectProject(path: string) {
    this.current = path;
    this.view = "conversation";
    let entries: Entry[] = [];
    try {
      entries = JSON.parse(localStorage.getItem(convKey(path)) ?? "[]") as Entry[];
    } catch {
      entries = [];
    }
    this.entries = entries;
    const missing = entries.map((e) => e.task_id).filter((id) => !this.tasks[id]);
    if (missing.length) {
      try {
        for (const s of await api.taskSnapshots(missing)) {
          // A queued or running row that this app is not running belongs to a session
          // that ended (or to the mandor command); this window cannot follow it.
          const state = !s.result && (s.state === "queued" || s.state === "running") ? "detached" : s.state;
          this.tasks[s.task_id] = { info: null, steps: [], state };
          if (s.result) {
            this.tasks[s.task_id]!.state = s.result.status;
            this.tasks[s.task_id]!.info = {
              task_id: s.task_id,
              project: path,
              team_id: "",
              agent: entries.find((e) => e.task_id === s.task_id)?.agent ?? "",
              cli: s.result.cli,
              cli_name: s.result.cli,
              auth: s.result.auth_mode,
              model: s.result.model,
              kind: "",
              goal: entries.find((e) => e.task_id === s.task_id)?.goal ?? "",
              phase: "done",
              result: s.result,
            };
          }
        }
      } catch (e) {
        this.error = errorText(e);
      }
    }
  }

  async forgetProject(path: string) {
    await api.forgetProject(path);
    localStorage.removeItem(convKey(path));
    localStorage.removeItem(historyKey(path));
    if (this.current === path) {
      this.current = null;
      this.entries = [];
    }
    await this.loadProjects();
  }

  async setTeam(teamId: string | null) {
    if (!this.current) return;
    await api.setProjectTeam(this.current, teamId);
    await this.loadProjects();
  }

  async send(mention: string, goal: string) {
    if (!this.current) throw new Error("Buka folder proyek dulu");
    const info = await api.startTask(this.current, mention, goal);
    this.onTask(info);
    this.entries = [
      ...this.entries,
      { task_id: info.task_id, goal: info.goal, agent: info.agent, created: Date.now() },
    ].slice(-MAX_ENTRIES);
    localStorage.setItem(convKey(this.current), JSON.stringify(this.entries));
    this.pushHistory(`@${info.agent} ${goal}`);
  }

  cancel(taskId: string) {
    return api.cancelTask(taskId);
  }

  cancelAllRunning() {
    for (const t of this.liveForProject()) {
      void api.cancelTask(t.task_id);
    }
  }

  liveForProject(): TaskInfo[] {
    return Object.values(this.tasks)
      .map((t) => t.info)
      .filter((i): i is TaskInfo => !!i && i.phase !== "done" && i.project === this.current);
  }

  clearConversation() {
    if (!this.current) return;
    this.entries = [];
    localStorage.setItem(convKey(this.current), "[]");
  }

  history(): string[] {
    if (!this.current) return [];
    try {
      return JSON.parse(localStorage.getItem(historyKey(this.current)) ?? "[]") as string[];
    } catch {
      return [];
    }
  }

  private pushHistory(line: string) {
    if (!this.current) return;
    const h = this.history().filter((x) => x !== line);
    h.push(line);
    localStorage.setItem(historyKey(this.current), JSON.stringify(h.slice(-100)));
  }

  private onTask(info: TaskInfo) {
    const t = this.tasks[info.task_id];
    // Events can overtake the answer of start_task: never go back to an earlier phase.
    const rank = { queued: 0, running: 1, done: 2 } as const;
    if (t?.info && rank[t.info.phase] > rank[info.phase]) return;
    if (t) {
      t.info = info;
      t.state = info.result?.status ?? info.phase;
    } else {
      this.tasks[info.task_id] = { info, steps: [], state: info.result?.status ?? info.phase };
    }
  }

  private onStep(taskId: string, event: AgentEvent) {
    const t = this.tasks[taskId];
    if (!t) {
      this.tasks[taskId] = { info: null, steps: [event], state: "running" };
      return;
    }
    if (t.steps.length < MAX_STEPS) t.steps.push(event);
  }
}

export const store = new AppStore();
