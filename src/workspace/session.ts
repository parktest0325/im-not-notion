import { getContext, setContext, onDestroy } from "svelte";
import { writable } from "svelte/store";
import { workspaceApi } from "./api";
import { serverTools } from "./serverTools";
import { createToolTabs } from "./toolTabs";
import { relativeFilePath, setTabTitle } from "../stores";
import { createContentTree } from "./contentTree";
import { hugoSections } from "./explorerSections";
import type { Rule } from "../activity/filters";
import type { WorkspaceDocument, OpenedWorkspace } from "../types/generated";

const key = Symbol("workspace");

// CMS-04. A tab, a save result, a pending upload and a tree all belong to one opened site.
export function provideSession(opened: OpenedWorkspace) {
  const { site, plugin_local_path, explorer_sections, explorer_root, registered_paths } = opened;
  const busy = writable(false);
  const dirty = writable(false);
  const api = workspaceApi(site);
  const current = writable<WorkspaceDocument | null>(null);
  // B185. Pending edits never change the title until the write succeeds.
  onDestroy(current.subscribe(doc => { if (doc) setTabTitle("/" + doc.path, doc.title); }));
  // B186. Overlapping Hugo roots are scanned once but remain separate views.
  const rows = registered_paths ? hugoSections(registered_paths, explorer_sections) : explorer_sections;
  const tree = createContentTree(site, api, current, busy, dirty, rows, explorer_root, opened.explorer_folders_only);
  onDestroy(() => tree.dispose());
  const tabs = createToolTabs();
  onDestroy(relativeFilePath.subscribe(path => { if (path) tabs.select(null); }));
  const session = {
    tabs,
    // B154. Only an explicit click transfers these five filters between panels.
    visitRule: writable<Rule|null>(null),
    site,
    tree,
    pluginPath: plugin_local_path,
    tools: serverTools(site.id),
    api,
    current,
    dirty,
    busy,
    properties: writable(false),
    // B189. An empty directory is the content root. Null closes the dialog.
    folderDialog: writable<string | null>(null),
    cursor: writable<{ line: number; column: number } | null>(null),
  };
  setContext(key, session);
  return session;
}

export function session() {
  return getContext<ReturnType<typeof provideSession>>(key);
}
