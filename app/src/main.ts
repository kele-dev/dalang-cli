import { mount } from "svelte";
// First: the texts read the language from here.
import "./lib/i18n.svelte";
import "./app.css";
import App from "./App.svelte";

const target = document.getElementById("app");
if (!target) throw new Error("missing #app");

export default mount(App, { target });
