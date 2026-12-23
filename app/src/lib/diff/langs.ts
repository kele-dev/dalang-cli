// The languages the diff viewer highlights. vite.config.ts points `shiki/langs` here, so
// the window ships these grammars instead of Shiki's ~13 MB of them. A file in any other
// language shows as plain text (see DiffViewer.svelte).
type Loader = () => Promise<{ default: unknown }>;

const LANGS: Record<string, Loader> = {
  bat: () => import("@shikijs/langs/bat"),
  c: () => import("@shikijs/langs/c"),
  csharp: () => import("@shikijs/langs/csharp"),
  css: () => import("@shikijs/langs/css"),
  docker: () => import("@shikijs/langs/docker"),
  go: () => import("@shikijs/langs/go"),
  html: () => import("@shikijs/langs/html"),
  ini: () => import("@shikijs/langs/ini"),
  java: () => import("@shikijs/langs/java"),
  javascript: () => import("@shikijs/langs/javascript"),
  json: () => import("@shikijs/langs/json"),
  jsonc: () => import("@shikijs/langs/jsonc"),
  jsx: () => import("@shikijs/langs/jsx"),
  markdown: () => import("@shikijs/langs/markdown"),
  powershell: () => import("@shikijs/langs/powershell"),
  python: () => import("@shikijs/langs/python"),
  rust: () => import("@shikijs/langs/rust"),
  scss: () => import("@shikijs/langs/scss"),
  shellscript: () => import("@shikijs/langs/shellscript"),
  sql: () => import("@shikijs/langs/sql"),
  svelte: () => import("@shikijs/langs/svelte"),
  toml: () => import("@shikijs/langs/toml"),
  tsx: () => import("@shikijs/langs/tsx"),
  typescript: () => import("@shikijs/langs/typescript"),
  xml: () => import("@shikijs/langs/xml"),
  yaml: () => import("@shikijs/langs/yaml"),
};

// Shiki's own aliases for the languages above.
const ALIASES: Record<string, string> = {
  batch: "bat",
  cmd: "bat",
  "c#": "csharp",
  cs: "csharp",
  dockerfile: "docker",
  properties: "ini",
  js: "javascript",
  cjs: "javascript",
  mjs: "javascript",
  md: "markdown",
  ps: "powershell",
  ps1: "powershell",
  pwsh: "powershell",
  py: "python",
  rs: "rust",
  bash: "shellscript",
  sh: "shellscript",
  shell: "shellscript",
  zsh: "shellscript",
  ts: "typescript",
  cts: "typescript",
  mts: "typescript",
  yml: "yaml",
};

export const bundledLanguages: Record<string, Loader> = { ...LANGS };
for (const [alias, id] of Object.entries(ALIASES)) bundledLanguages[alias] = LANGS[id]!;

/** Whether the viewer can highlight this language id. */
export function canHighlight(lang: string): boolean {
  return Object.prototype.hasOwnProperty.call(bundledLanguages, lang);
}
