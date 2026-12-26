// Pure functions about roles: no Svelte, no DOM, so node can test them.

/**
 * A preview of the name a custom role is called with: "Release manager" is "release-manager".
 * The stored mention comes from mandor-core (`CustomRole::mention`), which also numbers equal ones.
 */
export function customMention(name: string): string {
  return name.trim().toLowerCase().split(/\s+/).join("-");
}
