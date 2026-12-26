// Makes a block that scrolls reachable by keyboard. A block is a tab stop only while its content
// really overflows, so short code blocks add no stops. The observers keep this in step as content changes.
export function scrollable(label: string) {
  return (node: HTMLElement) => {
    const update = () => {
      if (node.scrollWidth > node.clientWidth || node.scrollHeight > node.clientHeight) {
        node.tabIndex = 0;
        node.setAttribute("role", "group");
        node.setAttribute("aria-label", label);
      } else if (node !== document.activeElement) {
        node.removeAttribute("tabindex");
        node.removeAttribute("role");
        node.removeAttribute("aria-label");
      }
    };
    const resize = new ResizeObserver(update);
    resize.observe(node);
    const mutations = new MutationObserver(update);
    mutations.observe(node, { childList: true, characterData: true, subtree: true });
    return () => {
      resize.disconnect();
      mutations.disconnect();
    };
  };
}
