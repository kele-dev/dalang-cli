// Keeps keyboard focus inside a modal dialog and closes it on Escape.
export function modal(node: HTMLElement, opts: { onEscape: () => void }) {
  const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;

  const focusable = () =>
    Array.from(
      node.querySelectorAll<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((el) => !el.hasAttribute("disabled"));

  (node.querySelector<HTMLElement>("[data-autofocus]") ?? focusable()[0])?.focus();

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      opts.onEscape();
      return;
    }
    if (e.key !== "Tab") return;
    const items = focusable();
    const first = items.at(0);
    const last = items.at(-1);
    if (!first || !last) return;
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }

  node.addEventListener("keydown", onKey);
  return () => {
    node.removeEventListener("keydown", onKey);
    previous?.focus();
  };
}
