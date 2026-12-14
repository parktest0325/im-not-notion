// B65. Keep a single notification stack above nested native dialogs.
import { derived, writable } from "svelte/store";

const stack = writable<HTMLDialogElement[]>([]);
export const frontDialog = derived(stack, dialogs => dialogs.at(-1));

export function present(node: HTMLDialogElement) {
  const previous = document.activeElement;
  node.showModal();
  stack.update(dialogs => [...dialogs, node]);
  node.querySelector<HTMLElement>("[data-initial-focus]:not(:disabled)")?.focus({ preventScroll: true });
  return {
    destroy() {
      node.close();
      stack.update(dialogs => dialogs.filter(dialog => dialog !== node));
      if (previous instanceof HTMLElement && previous.isConnected && document.activeElement === document.body) {
        previous.focus({ preventScroll: true });
      }
    },
  };
}

// B65. Both explorers can have long names and a different number of actions per item.
export function positionMenu(node: HTMLElement, point: { x: number; y: number }) {
  function place() {
    node.style.left = Math.max(4, Math.min(point.x, innerWidth - node.offsetWidth - 4)) + "px";
    node.style.top = Math.max(4, Math.min(point.y, innerHeight - node.offsetHeight - 4)) + "px";
  }
  place();
  const observer = new ResizeObserver(place);
  observer.observe(node);
  window.addEventListener("resize", place);
  return {
    update(next: typeof point) { point = next; place(); },
    destroy() { observer.disconnect(); window.removeEventListener("resize", place); },
  };
}
