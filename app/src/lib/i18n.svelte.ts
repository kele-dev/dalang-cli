// The chosen language as Svelte state, so that every text changes at once. Until the app
// settings are loaded it is the last one, kept in localStorage.
import { setReader, type Lang } from "./i18n";

const KEY = "mandor.lang";

const state: { lang: Lang } = $state({ lang: localStorage.getItem(KEY) === "id" ? "id" : "en" });
setReader(() => state.lang);
document.documentElement.lang = state.lang;

/** Shows the language of the settings; an unknown value counts as English. */
export function applyLang(value: string | undefined): void {
  state.lang = value === "id" ? "id" : "en";
  localStorage.setItem(KEY, state.lang);
  document.documentElement.lang = state.lang;
}
