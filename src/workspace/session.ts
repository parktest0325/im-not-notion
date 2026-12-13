import { getContext, setContext, onDestroy } from "svelte";
import { writable } from "svelte/store";
import { workspaceApi } from "./api";
import { createHugoTree } from "./hugoTree";
import type { WorkspaceDocument, OpenedWorkspace } from "../types/generated";

const key = Symbol("workspace");

// CMS-04. A tab, a save result, a pending upload and a tree all belong to one opened site.
export function provideSession({ site, plugin_local_path }: OpenedWorkspace) {
  const busy = writable(false);
  const dirty = writable(false);
  const tree = site.hugo_tools ? createHugoTree(busy, dirty) : undefined;
  onDestroy(() => tree?.dispose());
  const session = {
    site,
    tree,
    pluginPath: plugin_local_path,
    api: workspaceApi(site),
    current: writable<WorkspaceDocument | null>(null),
    dirty,
    busy,
    properties: writable(false),
  };
  setContext(key, session);
  return session;
}

export function session() {
  return getContext<ReturnType<typeof provideSession>>(key);
}

export function hugoTree() {
  const { tree } = session();
  if (!tree) throw new Error("등록된 Hugo 사이트에만 섹션 트리가 있습니다.");
  return tree;
}
