import { tick } from "svelte";

// Keeps keyboard focus inside a modal dialog and closes it on Escape.
export function modal(node: HTMLElement, opts: { onEscape: () => void }) {
  const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  if (!node.hasAttribute("tabindex")) node.tabIndex = -1;

  const focusable = () =>
    Array.from(
      node.querySelectorAll<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((el) => !el.hasAttribute("disabled"));

  const firstFocus = () =>
    node.querySelector<HTMLElement>("[data-autofocus]") ?? focusable()[0] ?? node;

  firstFocus().focus();

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      opts.onEscape();
      return;
    }
    if (e.key !== "Tab") return;
    const items = focusable();
    const first = items.at(0);
    const last = items.at(-1);
    if (!first || !last) {
      e.preventDefault();
      node.focus();
      return;
    }
    if (!node.contains(document.activeElement)) {
      e.preventDefault();
      (e.shiftKey ? last : first).focus();
      return;
    }
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }

  function onFocusIn(e: FocusEvent) {
    if (e.target instanceof Node && node.contains(e.target)) return;
    firstFocus().focus();
  }

  function onPointerDown(e: PointerEvent) {
    if (e.target instanceof Node && node.contains(e.target)) return;
    // A click on the backdrop must not move focus to the body.
    e.preventDefault();
    firstFocus().focus();
  }

  // Listen on the document, not only the dialog: a click on the backdrop can move focus
  // to the body, and Tab must still stay inside the dialog.
  document.addEventListener("keydown", onKey, true);
  document.addEventListener("focusin", onFocusIn);
  document.addEventListener("pointerdown", onPointerDown, true);
  return () => {
    document.removeEventListener("keydown", onKey, true);
    document.removeEventListener("focusin", onFocusIn);
    document.removeEventListener("pointerdown", onPointerDown, true);
    // The page behind stays inert until this update ends, and an inert element refuses focus.
    void tick().then(() => {
      if (previous?.isConnected && document.activeElement === document.body) previous.focus();
    });
  };
}
