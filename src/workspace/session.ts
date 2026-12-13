import { getContext, setContext, onDestroy } from "svelte";
import { writable } from "svelte/store";
import { workspaceApi } from "./api";
import { createContentTree } from "./contentTree";
import type { WorkspaceDocument, OpenedWorkspace } from "../types/generated";

const key = Symbol("workspace");

// CMS-04. A tab, a save result, a pending upload and a tree all belong to one opened site.
export function provideSession({ site, plugin_local_path }: OpenedWorkspace) {
  const busy = writable(false);
  const dirty = writable(false);
  const api = workspaceApi(site);
  const current = writable<WorkspaceDocument | null>(null);
  const tree = createContentTree(site, api, current, busy, dirty);
  onDestroy(() => tree.dispose());
  const session = {
    site,
    tree,
    pluginPath: plugin_local_path,
    api,
    current,
    dirty,
    busy,
    properties: writable(false),
    cursor: writable<{ line: number; column: number } | null>(null),
  };
  setContext(key, session);
  return session;
}

export function session() {
  return getContext<ReturnType<typeof provideSession>>(key);
}

export function hugoTree() {
  const { site, tree } = session();
  if (!site.hugo_tools) throw new Error("등록된 Hugo 사이트에만 섹션 트리가 있습니다.");
  return tree;
}
