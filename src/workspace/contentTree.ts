import { header, protection, publicationOf } from "./frontmatter";
// B46/B47, CMS-13/14. One sidebar and one set of actions for each opened connection.
import { get, writable, type Writable } from "svelte/store";
import { addToast, isConnected, openTabs, relativeFilePath, renameOpenTabs, selectedCursor } from "../stores";
import { NodeType, PostLock, type FileSystemNode, type WorkspaceDocument, type WorkspaceInfo, type WorkspaceMatch } from "../types/generated";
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
  // B54. Only the presentation of the result depends on the tree layout.
  const index = site.capabilities.section_index;
  const sections = !!index;
  const sectionOf = (path: string) => sections ? relative(path).split("/")[0] : "";
  const cursorFor = (path: string) => index && path.endsWith("/" + index)
    ? parentPath(path) : path;
  let closed = false;
  let generation = 0;
  const cache = new Map<string, FileSystemNode[]>();
  // B77. Keep the unfiltered section paths so a tag filter cannot hide an existing index.
  const sectionFiles = new Set<string>();

  // Load only opened folders over SFTP. Each connection owns its cache and outstanding responses.
  async function load(dir: string, version: number, all = false): Promise<void> {
    if (closed || version !== generation) return;
    let children = cache.get(dir);
    if (!children) {
      children = await api.list(relative(dir));
      if (closed || version !== generation) return;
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
        const data = await api.list("");
        if (version !== generation) return;
        sectionFiles.clear();
        walk(data, "/", (node, path) => { if (node.type_ === NodeType.File) sectionFiles.add(path); });
        openTabs.update(tabs => tabs.filter(tab => sectionFiles.has(tab)));
        directoryStructure.set(data);
      } else {
        if (reset) cache.clear();
        await load("/", version, all);
        if (version !== generation) return;
        directoryStructure.set([{ name: "", type_: NodeType.Directory, is_hidden: false, is_draft: false, children: cache.get("/") ?? [] }]);
        expanded.update(value => value);
      }
      isConnected.set(true);
      if (reset) changes.update(n => n + 1);
    } catch (error) {
      if (version !== generation) return;
      if (site.remote) {
        const connected = await api.connected().catch(() => false);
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

  // B77. Only a second activation of the selected, expanded folder collapses it.
  function selectNode(path: string, directory: boolean): string | undefined {
    const wasSelected = get(selectedCursor) === path;
    selectedCursor.set(path);
    if (!directory) return path;

    const opened = get(expanded).has(path);
    if (wasSelected && opened) {
      expand(path, false);
      return;
    }
    if (!opened) expand(path, true);
    if (!index) return;
    const target = childPath(path, index);
    return sectionFiles.has(target) ? target : undefined;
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

  async function revisionFor(path: string, directory: boolean) {
    // Folder and section operations work on paths. Direct post operations
    // also need the original revision, including when the post is not open.
    if (directory || sections) return undefined;
    const opened = get(current);
    const name = relative(path);
    return opened?.path === name ? opened.revision : (await api.read(name)).revision;
  }

  async function create(path: string, directory: boolean, title?: string) {
    const result = await write(() => api.create(path, directory, title));
    const next = "/" + result;
    reveal(next);
    selectedCursor.set(cursorFor(next));
    if (!directory || index) relativeFilePath.set(next);
    await refreshList();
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
      await api.move(relative(src), relative(dst), folder, await revisionFor(src, folder));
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
      await api.remove(relative(path), directory, await revisionFor(path, directory));
      expanded.update(set => new Set([...set].filter(dir => !below(dir, path))));
    });
  }

  async function search(query: string, tags: string[], matchAll: boolean): Promise<SearchMatch[]> {
    return (await api.search(query, tags, matchAll)).map(m => ({ ...m, file_path: "/" + m.file_path }));
  }

  // B69/B83. A document opened via search can be in a folder that has never been listed.
  // Remember just its last saved flags so the next save can invalidate matching results too.
  type Flags = Pick<FileSystemNode, "is_hidden" | "is_draft" | "lock">;
  let previous: { path: string; flags: Flags } | undefined;
  const stopPublication = current.subscribe(doc => {
    if (!site.capabilities.metadata_visibility || !doc) { previous = undefined; return; }
    const path = "/" + doc.path;
    const dir = parentPath(path);
    const item = cache.get(dir)?.find(node => childPath(dir, node.name) === path);
    const old = item ?? (previous?.path === path ? previous.flags : undefined);
    const front = header(doc.text);
    const mode = protection(front);
    const flags: Flags = {
      is_hidden: doc.hidden,
      is_draft: publicationOf(front) === "draft",
      lock: mode === "individual" ? PostLock.Individual : mode === "shared" ? PostLock.Shared : undefined,
    };
    previous = { path, flags };
    if (!old || (old.is_hidden === flags.is_hidden && old.is_draft === flags.is_draft && old.lock === flags.lock)) return;
    if (item) {
      Object.assign(item, flags);
      directoryStructure.update(value => value);
    }
    changes.update(n => n + 1);
  });

  function dispose() {
    stopPublication();
    closed = true;
    generation++;
    cache.clear();
    sectionFiles.clear();
  }

  return { directoryStructure, expanded, loading, changes, refreshList, expand, selectNode, expandAll, reveal, canChange,
    create, move, remove, search, dispose, sections, sectionOf, cursorFor,
    // B48. A legacy Hugo hide/show moves the backing file without changing its tab path.
    setHidden: (path: string, state: boolean) => write(async () => {
      await api.setHidden(relative(path), state);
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
