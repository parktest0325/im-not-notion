// B46/B47, CMS-13/14. One sidebar and one set of actions for each opened connection.
import { invoke } from "@tauri-apps/api/core";
import { get, writable, type Writable } from "svelte/store";
import { addToast, isConnected, openTabs, relativeFilePath, renameOpenTabs, selectedCursor } from "../stores";
import { NodeType, type FileSystemNode, type WorkspaceDocument, type WorkspaceInfo, type WorkspaceMatch } from "../types/generated";
import { describe, relative, type WorkspaceApi } from "./api";

export type SearchMatch = WorkspaceMatch;
export const childPath = (parent: string, name: string) => (parent === "/" ? "" : parent) + "/" + name;
export const parentPath = (path: string) => path.slice(0, path.lastIndexOf("/")) || "/";
export const below = (path: string, dir: string) => path === dir || path.startsWith(childPath(dir, ""));
export const relocate = (path: string, from: string, to: string) => below(path, from) ? to + path.slice(from.length) : path;

function walk(nodes: FileSystemNode[], parent: string, visit: (node: FileSystemNode, path: string) => void) {
  for (const node of nodes) {
    const path = childPath(parent, node.name);
    visit(node, path);
    if (node.type_ === NodeType.Directory) walk(node.children, path, visit);
  }
}

// A match in a collapsed folder must keep every ancestor visible without loading the whole tree.
export function filterTree(nodes: FileSystemNode[], parent: string, keep: Set<string>): FileSystemNode[] {
  return nodes.flatMap(node => {
    const path = childPath(parent, node.name);
    if (node.type_ === NodeType.File) return keep.has(path) ? [node] : [];
    if (!keep.has(path)) return [];
    return [{ ...node, children: filterTree(node.children, path, keep) }];
  });
}

export function pathsWithParents(matches: SearchMatch[]) {
  const paths = new Set<string>();
  for (const match of matches) {
    let path = match.file_path;
    while (path !== "/" && !paths.has(path)) {
      paths.add(path);
      path = parentPath(path);
    }
  }
  return paths;
}

export function createContentTree(site: WorkspaceInfo, api: WorkspaceApi,
  current: Writable<WorkspaceDocument | null>, busy: Writable<boolean>, dirty: Writable<boolean>) {
  const directoryStructure = writable<FileSystemNode[]>([]);
  const expanded = writable(new Set<string>());
  const loading = writable(false);
  const changes = writable(0);
  const sections = site.hugo_tools;
  let closed = false;
  let generation = 0;
  const cache = new Map<string, FileSystemNode[]>();

  // Load only opened folders over SFTP. Each connection owns its cache and outstanding responses.
  async function load(dir: string, version: number, all = false): Promise<void> {
    if (closed || version !== generation) return;
    let children = cache.get(dir);
    if (!children) {
      const entries = await api.list(relative(dir));
      if (closed || version !== generation) return;
      children = entries.map(item => ({
        name: item.name, is_hidden: false, children: [],
        type_: item.directory ? NodeType.Directory : NodeType.File,
      }));
      cache.set(dir, children);
    }
    for (const child of children) {
      if (child.type_ !== NodeType.Directory) continue;
      const path = childPath(dir, child.name);
      if (all) get(expanded).add(path);
      if (get(expanded).has(path)) {
        await load(path, version, all);
        if (closed || version !== generation) return;
        child.children = cache.get(path) ?? [];
      }
    }
  }

  async function refreshList(reset: boolean | Event = true, all = false) {
    if (closed) return;
    const version = ++generation;
    loading.set(true);
    try {
      if (sections) {
        const data = await invoke<FileSystemNode[]>("get_file_tree", { id: site.id });
        if (version !== generation) return;
        const valid = new Set<string>();
        walk(data, "/", (node, path) => { if (node.type_ === NodeType.File) valid.add(path); });
        openTabs.update(tabs => tabs.filter(tab => valid.has(tab)));
        directoryStructure.set(data);
      } else {
        if (reset) cache.clear();
        await load("/", version, all);
        if (version !== generation) return;
        directoryStructure.set([{ name: "", type_: NodeType.Directory, is_hidden: false, children: cache.get("/") ?? [] }]);
        expanded.update(value => value);
      }
      isConnected.set(true);
      if (reset) changes.update(n => n + 1);
    } catch (error) {
      if (version !== generation) return;
      if (site.remote) {
        const connected = await invoke<boolean>("check_connection").catch(() => false);
        if (version !== generation) return;
        isConnected.set(connected);
      }
      addToast("목록을 읽을 수 없습니다. " + describe(error));
    } finally {
      if (version === generation) loading.set(false);
    }
  }

  function expand(path: string, open: boolean) {
    expanded.update(set => { if (open) set.add(path); else set.delete(path); return set; });
    if (!sections && open) void refreshList(false);
  }

  function expandAll(path: string, open: boolean) {
    if (!open) {
      expanded.update(set => new Set([...set].filter(dir => !below(dir, path))));
      if (!sections) void refreshList(false);
    } else if (!sections) {
      void refreshList(false, true);
    } else {
      const section = get(directoryStructure).find(node => "/" + node.name === path);
      if (section) expanded.update(set => {
        walk(section.children, path, (node, child) => { if (node.type_ === NodeType.Directory) set.add(child); });
        return set;
      });
    }
  }

  function reveal(path: string) {
    expanded.update(set => {
      let dir = parentPath(path);
      while (dir !== "/") { set.add(dir); dir = parentPath(dir); }
      return set;
    });
  }

  function canChange() {
    if (closed || get(busy)) return false;
    if (!get(dirty)) return true;
    addToast("열린 글을 저장한 뒤 다시 시도하세요.", "info");
    return false;
  }

  async function write<T>(action: () => Promise<T>): Promise<T> {
    if (!canChange()) throw new Error("현재 작업을 마친 뒤 다시 시도하세요.");
    busy.set(true);
    try { return await action(); }
    finally { busy.set(false); }
  }

  async function document(path: string) {
    const opened = get(current);
    return opened?.path === relative(path) ? opened : api.read(relative(path));
  }

  function isDirectory(path: string) {
    const parts = relative(path).split("/");
    let nodes = get(directoryStructure);
    if (!sections) nodes = nodes[0]?.children ?? [];
    for (const [i, part] of parts.entries()) {
      const node = nodes.find(n => n.name === part);
      if (!node) throw new Error("항목이 변경되었습니다. 목록을 새로고침하세요.");
      if (i === parts.length - 1) return node.type_ === NodeType.Directory;
      nodes = node.children;
    }
    return false;
  }

  async function move(src: string, dst: string) {
    if (src === dst) return;
    const folder = get(current)?.path === relative(src) ? false : isDirectory(src);
    if (below(dst, src)) throw new Error("자기 폴더 아래로 이동할 수 없습니다.");
    await write(async () => {
      if (sections) await invoke("move_file_or_folder", { id: site.id, src, dst });
      else if (folder) await api.moveFolder(relative(src), relative(dst));
      else await api.move(await document(src), relative(dst));
    });
    // MainContent rejects navigation while a save/move is in progress. Publish
    // both path and tab changes together after releasing that lock.
    renameOpenTabs(src, dst);
    expanded.update(set => new Set([...set].map(path => relocate(path, src, dst))));
    reveal(dst);
    const old = get(relativeFilePath);
    if (below(old, src)) relativeFilePath.set(relocate(old, src, dst));
    else if (!folder) relativeFilePath.set(dst);
    selectedCursor.set(folder && below(old, src) ? relocate(old, src, dst) : dst);
    await refreshList();
  }

  async function remove(path: string, directory: boolean) {
    await write(async () => {
      if (sections) await invoke("remove_file", { id: site.id, path });
      else await api.remove(relative(path), directory, directory ? undefined : (await document(path)).revision);
      expanded.update(set => new Set([...set].filter(dir => !below(dir, path))));
    });
  }

  async function search(query: string, tags: string[], matchAll: boolean): Promise<SearchMatch[]> {
    return (await api.search(query, tags, matchAll)).map(m => ({ ...m, file_path: "/" + m.file_path }));
  }

  function dispose() {
    closed = true;
    generation++;
    cache.clear();
  }

  return { directoryStructure, expanded, loading, changes, refreshList, expand, expandAll, reveal, canChange,
    write, move, remove, search, dispose,
    createHugo: (filePath: string) => write(() => invoke<string>("new_content_for_hugo", { id: site.id, filePath })),
    // B48. A legacy Hugo hide/show moves the backing file without changing its tab path.
    setHidden: (path: string, state: boolean) => write(async () => {
      await invoke<void>("toggle_hidden_file", { id: site.id, path, state });
      const doc = get(current);
      if (doc?.path !== relative(path)) return;
      const moved = { ...doc, hidden: !state, page_url: undefined };
      current.set(moved);
      const updated = await api.read(doc.path);
      // Keep the original revision so an external edit still triggers a save conflict.
      if (get(current) === moved) current.set({ ...doc, hidden: updated.hidden, page_url: updated.page_url });
    }),
  };
}
