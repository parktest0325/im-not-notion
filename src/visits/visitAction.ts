// B169. Links stay inert until activation. Right-click belongs to filterAction.
import { onDestroy } from "svelte";
import { get } from "svelte/store";
import { open } from "@tauri-apps/plugin-shell";
import { addToast, gotoLine, relativeFilePath, selectedCursor } from "../stores";
import { session } from "../workspace/session";
import type { VisitRow } from "../types/generated";

type Target = string | VisitRow | undefined;

export function createVisitAction() {
  const { tabs, busy, tree, tools } = session();
  let version = 0;
  const unsubscribe = tabs.active.subscribe(() => version++);
  onDestroy(() => { version++; unsubscribe(); });

  async function follow(target: Target) {
    if (!target || get(tabs.active) !== "visits") return;
    const request = ++version;
    if (typeof target === "string") {
      try { await open(target); }
      catch { if (version === request) addToast("기본 브라우저를 열 수 없습니다."); }
      return;
    }
    if (!target.path || get(busy)) return;
    try {
      const path = "/" + await tools.visitPost(target.path, target.post_id);
      // A slow remote result cannot steal focus from another tab or connection.
      if (version !== request || get(busy)) return;
      tabs.select(null);
      selectedCursor.set(tree.cursorFor(path));
      gotoLine.set(null);
      // Match the explorer's unsaved-change prompt, including an already-open tab.
      relativeFilePath.set(path);
      tree.reveal(path);
      void tree.refreshList(false, false, tree.sectionOf(path));
    } catch (e) {
      if (version === request) addToast(e instanceof Error ? e.message : "글을 열 수 없습니다.");
    }
  }

  return (button: HTMLButtonElement, target: Target) => {
    function update(value: Target) {
      target = value;
      button.toggleAttribute("data-visit-link", !!target);
    }
    function activate() { void follow(target); }
    update(target);
    button.addEventListener("click", activate);
    return { update, destroy() { button.removeEventListener("click", activate); } };
  };
}
