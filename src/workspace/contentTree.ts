import { header, protection, publicationOf } from "./frontmatter";
// B46/B47, CMS-13/14. One sidebar and one set of actions for each opened connection.
import { get, writable, type Writable } from "svelte/store";
import { addToast, isConnected, openTabs, keepOpenTabs, closeTabsUnder, relativeFilePath, renameOpenTabs, selectedCursor } from "../stores";
import { folderFilesVisible } from "./folderFiles";
import { NodeType, PostLock, TreeMode, type ExplorerRoot, type ExplorerSection, type FileSystemNode, type WorkspaceDocument, type WorkspaceInfo, type WorkspaceMatch } from "../types/generated";
import { describe, relative, type WorkspaceApi } from "./api";
import { folderSections, hugoSections, ROOT_VIEW } from "./explorerSections";

export type SearchMatch = WorkspaceMatch;
export const childPath = (parent: string, name: string) => (parent === "/" ? "" : parent) + "/" + name;
export const parentPath = (path: string) => path.slice(0, path.lastIndexOf("/")) || "/";
export const below = (path: string, dir: string) => path === dir || path.startsWith(childPath(dir, ""));
export const relocate = (path: string, from: string, to: string) => below(path, from) ? to + path.slice(from.length) : path;

// B90. A selected folder already owns its descendants, even after a reorder.
export function roots(paths: string[]) {
  const set = new Set(paths);
  return [...set].filter(path => {
    if (!path || path === "/") return false;
    for (let dir = parentPath(path); dir !== "/"; dir = parentPath(dir)) {
      if (set.has(dir)) return false;
    }
    return true;
  });
}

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
  current: Writable<WorkspaceDocument | null>, busy: Writable<boolean>, dirty: Writable<boolean>,
  explorer: ExplorerSection[] = [], explorerRoot?: ExplorerRoot, foldersOnly = false) {
  const directoryStructure = writable<FileSystemNode[]>([]);
  const expanded = writable(new Set<string>());
  const loading = writable(false);
  const changes = writable(0);
  // B189. The listing strategy and a folder's optional file are independent.
  const spec = site.capabilities.folder;
  const usesSections = site.capabilities.tree_mode === TreeMode.Sections;
  const isFolderFile = (path: string) => !!spec && path.slice(path.lastIndexOf("/") + 1) === spec.filename;
  const isPolicy = (path: string) => isFolderFile(path) && !spec?.page;
  function folderFile(directory: string) {
    if (!spec) throw new Error("폴더 파일이 없는 연결입니다.");
    return childPath("/" + relative(directory), spec.filename);
  }
  // B180. A view may split a nested folder without changing its URL, post
  // properties or the engine's rules for moving between public collections.
  const published = site.capabilities.content_sections ?? [];
  const publicRoots = new Set(published.map(item => item.folder));
  const blogRoots = new Set(published.filter(item => item.blog ?? item.id === "blog").map(item => item.folder));
  // B186. Use the same ordered list as the settings editor. Public roots
  // still govern the engine's URL and move rules, even as ordinary folders.
  const rootName = site.content_dir || "Markdown";
  const views = usesSections ? explorer
    : folderSections({ content_dir: site.content_dir, content_sections: published }, explorer, explorerRoot, foldersOnly);
  // B187. Even one named directory must be loaded lazily at its real path.
  const grouped = views.length > 1 || views.some(item => usesSections
    ? item.folder.includes("/") : item.folder !== ROOT_VIEW);
  const labels = new Map(views.map(item => [item.folder === ROOT_VIEW ? "" : item.folder, item.label]));
  const owner = (folders: Set<string>, path: string) => {
    for (let p = "/" + relative(path); p !== "/"; p = parentPath(p)) {
      if (folders.has(relative(p))) return relative(p);
    }
    return "";
  };
  const inBlog = (path: string) => !published.length || blogRoots.has(owner(publicRoots, path));
  const viewRoots = new Set(labels.keys());
  const ancestors = new Set<string>();
  for (const folder of viewRoots) {
    for (let dir = parentPath("/" + folder); dir !== "/"; dir = parentPath(dir)) ancestors.add(dir);
  }
  const sectionOf = (path: string) => owner(viewRoots, path)
    || (usesSections ? relative(path).split("/", 1)[0] : "");
  const label = (folder: string) => labels.get(folder) ?? (folder || rootName);
  const createLabel = (folder: string) => grouped && folder && !blogRoots.has(folder) ? "새 " + label(folder) : "새 글";
  function protectRoots(sources: string[]) {
    if (sources.some(isFolderFile)) throw new Error("폴더 설정 파일은 폴더와 함께 이동하거나 삭제하세요.");
    if (sources.some(path => views.some(({folder}) => folder !== ROOT_VIEW && below("/" + folder, path))))
      throw new Error("이 폴더에는 탐색기 섹션이 있습니다. 사이트 설정에서 섹션을 먼저 제거하세요.");
  }
  function checkMove(sources: string[], destination: string) {
    protectRoots(sources);
    if (sources.some(path => owner(publicRoots, path) !== owner(publicRoots, destination)))
      throw new Error("같은 콘텐츠 영역 안에서만 이동할 수 있습니다.");
  }

  // Keep each path exactly once. Reuse file objects so visibility changes are
  // reflected immediately, and don't mutate an unfiltered directory cache.
  function project(nodes: FileSystemNode[]) {
    const folders = new Map<string, FileSystemNode[]>();
    function split(nodes: FileSystemNode[], parent: string): FileSystemNode[] {
      const result: FileSystemNode[] = [];
      for (const node of nodes) {
        if (node.type_ !== NodeType.Directory) { result.push(node); continue; }
        const path = childPath(parent, node.name);
        const name = relative(path);
        const children = node.children.length && ancestors.has(path) ? split(node.children, path) : node.children;
        if ((usesSections && parent === "/") || viewRoots.has(name)) folders.set(name, children);
        else result.push(node.children === children ? node : { ...node, children });
      }
      return result;
    }
    const rest = split(nodes, "/");
    if (!usesSections && viewRoots.has("")) folders.set("", rest);
    const order = usesSections
      ? hugoSections(nodes.map(node => node.name), views).map(item => item.folder)
      : labels.keys();
    return Array.from(order, name => ({
      name, type_: NodeType.Directory, is_hidden: false, is_draft: false,
      children: folders.get(name) ?? [],
    }));
  }
  // Explicitly opening a visible source selects its row. A folder activation
  // keeps the cursor on the folder so a second click can collapse it.
  const cursorFor = (path: string) => isFolderFile(path) && !get(folderFilesVisible) ? parentPath(path) : path;
  let closed = false;
  let generation = 0;
  const cache = new Map<string, FileSystemNode[]>();
  // B77. Keep the unfiltered section paths so a tag filter cannot hide an existing index.
  const sectionFiles = new Set<string>();
  let visibleRoot: string | null = null;

  // B156. Retain expansion state across sections, but don't walk hidden
  // subtrees over SFTP when a save invalidates the directory cache.
  async function showSection(folder: string | null) {
    if (!grouped || usesSections || folder === visibleRoot) return;
    visibleRoot = folder;
    if (folder === null) return;
    if (folder) expanded.update(set => set.add("/" + folder));
    await refreshList(false);
  }

  // Load only opened folders over SFTP. Each connection owns its cache and outstanding responses.
  async function load(dir: string, version: number, all: boolean, scope: string | null): Promise<void> {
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
      // Only descend through the active section's ancestors and its own open rows.
      const ancestor = !!scope && below("/" + scope, path);
      if (grouped && !ancestor && sectionOf(path) !== scope) continue;
      if (all || ancestor) get(expanded).add(path);
      if (get(expanded).has(path)) {
        await load(path, version, all, scope);
        if (closed || version !== generation) return;
        child.children = cache.get(path) ?? [];
      }
    }
  }

  // B190. A folder name can be clicked while a disclosure arrow is still
  // loading the same directory. Share that listing instead of probing a file.
  let listing: Promise<void> | undefined;
  function refreshList(reset: boolean | Event = true, all = false, scope: string | null = visibleRoot) {
    listing = updateList(reset, all, scope);
    return listing;
  }

  async function updateList(reset: boolean | Event, all: boolean, scope: string | null) {
    if (closed) return;
    const version = ++generation;
    loading.set(true);
    try {
      if (usesSections) {
        const data = await api.list("");
        if (version !== generation) return;
        sectionFiles.clear();
        walk(data, "/", (node, path) => { if (node.type_ === NodeType.File) sectionFiles.add(path); });
        // B196. A file deleted externally still owns its unsaved local draft.
        const opened = get(openTabs);
        keepOpenTabs(tab => sectionFiles.has(tab) || !!opened.get(tab)?.buffer?.dirty);
        directoryStructure.set(grouped ? project(data) : data);
      } else {
        if (reset) cache.clear();
        await load("/", version, all, scope);
        if (version !== generation) return;
        directoryStructure.set(project(cache.get("/") ?? []));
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
    if (!usesSections && open) void refreshList(false);
  }

  // B77. Only a second activation of the selected, expanded folder collapses it.
  async function selectNode(path: string, directory: boolean): Promise<string | undefined> {
    const wasSelected = get(selectedCursor) === path;
    selectedCursor.set(path);
    if (!directory) return path;

    const opened = get(expanded).has(path);
    if (wasSelected && opened) {
      expand(path, false);
      return;
    }
    if (!opened) expand(path, true);
    if (!spec || !get(folderFilesVisible)) return;
    const target = folderFile(path);
    if (usesSections) return sectionFiles.has(target) ? target : undefined;

    // B190. Use only the immediate, unfiltered children. A slow directory
    // response must not replace a newer selection, a tool, or a different site.
    if (!cache.has(path)) {
      const pending = listing;
      const active = get(relativeFilePath);
      await pending;
      if (closed || pending !== listing || get(busy) || !get(folderFilesVisible) ||
          get(selectedCursor) !== path || !get(expanded).has(path) || get(relativeFilePath) !== active) return;
    }
    return cache.get(path)?.some(node => node.type_ === NodeType.File && node.name === spec.filename)
      ? target : undefined;
  }

  function expandAll(path: string, open: boolean) {
    if (!open) {
      expanded.update(set => new Set([...set].filter(dir => grouped
        ? dir === "/" + sectionOf(dir) || sectionOf(dir) !== sectionOf(path) : !below(dir, path))));
      if (!usesSections) void refreshList(false);
    } else if (!usesSections) {
      const scope = sectionOf(path);
      if (grouped) visibleRoot = scope;
      void refreshList(false, true, scope);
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

  // B168/B189. Refresh the sibling order, plus the folder itself only when
  // creating its first file. Never walk a collapsed subtree for this.
  async function refreshFolder(directory: string) {
    if (closed) return;
    const path = "/" + directory;
    const createsRow = spec && cache.has(path) && !cache.get(path)!.some(node => node.name === spec.filename);
    const ordersSiblings = site.capabilities.folder_navigation && inBlog(path) || spec?.page;
    if (createsRow) cache.delete(path);
    if (ordersSiblings && directory) cache.delete(parentPath(path));
    if (usesSections || createsRow || ordersSiblings) await refreshList(false);
    if (spec?.page) changes.update(n => n + 1);
  }

  async function saveFolder(directory: string, revision: string, text: string) {
    if (closed || get(busy)) throw new Error("현재 작업을 마친 뒤 다시 시도하세요.");
    if (spec && (get(openTabs).get(folderFile(directory))?.buffer?.dirty ||
        (get(dirty) && get(current)?.path === relative(folderFile(directory)))))
      throw new Error("먼저 편집 중인 폴더 원문을 저장하세요.");
    busy.set(true);
    try {
      await api.saveFolder(directory, revision, text);
      await refreshFolder(directory);
    } finally { busy.set(false); }
  }

  function canCreate() { return !closed && !get(busy); }

  function canChange() {
    if (!canCreate()) return false;
    if (!get(dirty)) return true;
    addToast("열린 글을 저장한 뒤 다시 시도하세요.", "info");
    return false;
  }

  // B196. A move, removal or replacement may affect a whole subtree.
  // Check every source and destination before the first write in a batch.
  async function write<T>(paths: string[], action: () => Promise<T>, creating = false): Promise<T> {
    if (!(creating ? canCreate() : canChange())) throw new Error("현재 작업을 마친 뒤 다시 시도하세요.");
    for (const [path, tab] of get(openTabs)) {
      if (tab.buffer?.dirty && paths.some(parent => below(path, parent)))
        throw new Error(path + "의 변경 사항을 먼저 저장하세요.");
    }
    busy.set(true);
    try { return await action(); }
    finally { busy.set(false); }
  }

  async function revisionFor(path: string, directory: boolean) {
    // Folder and section operations work on paths. Direct post operations
    // also need the original revision, including when the post is not open.
    if (directory || usesSections) return undefined;
    const opened = get(current);
    const name = relative(path);
    return opened?.path === name ? opened.revision : (await api.read(name)).revision;
  }

  async function create(path: string, directory: boolean, title?: string) {
    const result = await write(["/" + relative(path)], () => api.create(path, directory, title), true);
    const next = "/" + result;
    reveal(next);
    selectedCursor.set(directory && isFolderFile(next) ? parentPath(next) : next);
    if (!directory || (isFolderFile(next) && get(folderFilesVisible))) relativeFilePath.set(next);
    await refreshList();
  }

  function isDirectory(path: string) {
    const parts = relative(path).split("/");
    let nodes = get(directoryStructure);
    if (!usesSections || grouped) {
      const folder = sectionOf(path);
      nodes = nodes.find(item => item.name === folder)?.children ?? [];
      if (folder) parts.splice(0, folder.split("/").length);
    }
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
    checkMove([src], dst);
    if (isFolderFile(dst)) throw new Error("폴더 설정 파일 이름은 사용할 수 없습니다.");
    const folder = get(current)?.path === relative(src) ? false : isDirectory(src);
    if (below(dst, src)) throw new Error("자기 폴더 아래로 이동할 수 없습니다.");
    await write([src, dst], async () => {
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

  // B90. Keep the existing backend policies, revisions and hooks for every entry.
  const progress = writable("");
  async function batch(paths: string[], destination?: string) {
    const moving = destination !== undefined;
    const sources = roots(paths);
    if (moving) checkMove(sources, destination);
    else protectRoots(sources);
    if (moving && sources.some(src => below(destination, src)))
      throw new Error("선택한 폴더 안으로 이동할 수 없습니다.");
    if (moving && usesSections && destination === "/") throw new Error("이동할 섹션이나 하위 폴더를 지정하세요.");
    const plan = sources.filter(src => parentPath(src) !== destination).map(src => ({
      src, folder: isDirectory(src),
      dst: moving ? childPath(destination, src.slice(src.lastIndexOf("/") + 1)) : "",
    }));
    if (!plan.length) throw new Error("이동할 항목이 없습니다.");
    const done: typeof plan = [];
    let failure = "";
    try {
      await write(plan.flatMap(({src, dst}) => dst ? [src, dst] : [src]), async () => {
        if (moving) {
          const names = new Set<string>();
          const key = (path: string) => !site.remote && typeof navigator !== "undefined" &&
            /Win/.test(navigator.platform) ? path.toLowerCase() : path;
          if (usesSections) {
            walk(await api.list(""), "/", (_, path) => names.add(key(path)));
          } else {
            for (const node of await api.list(relative(destination))) names.add(key(childPath(destination, node.name)));
          }
          for (const {dst} of plan) {
            if (names.has(key(dst))) throw new Error("같은 이름의 항목이 있습니다. " + dst);
            names.add(key(dst));
          }
        }
        for (const item of plan) {
          const {src, dst, folder} = item;
          progress.set((moving ? "이동 " : "삭제 ") + (done.length + 1) + "/" + plan.length);
          try {
            const rev = await revisionFor(src, folder);
            if (moving) await api.move(relative(src), relative(dst), folder, rev);
            else await api.remove(relative(src), folder, rev);
            done.push(item);
          } catch (error) {
            failure = done.length + "/" + plan.length + "개 완료. 작업 중단 · " + src + " · " + describe(error);
            break;
          }
        }
      });
    } finally { progress.set(""); }
    if (done.length) {
      let active = get(relativeFilePath), cursor = get(selectedCursor);
      for (const {src, dst} of done) {
        if (dst) renameOpenTabs(src, dst);
        else closeTabsUnder(src);
        if (below(active, src)) active = dst ? relocate(active, src, dst) : "";
        if (below(cursor, src)) cursor = dst ? relocate(cursor, src, dst) : "";
      }
      expanded.update(set => {
        const next = new Set<string>();
        for (const dir of set) {
          const change = done.find(item => below(dir, item.src));
          if (!change) next.add(dir);
          else if (change.dst) next.add(relocate(dir, change.src, change.dst));
        }
        return next;
      });
      if (moving) reveal(done[0].dst);
      selectedCursor.set(cursor);
      relativeFilePath.set(active);
      await refreshList();
    }
    if (failure) throw new Error(failure);
    return done.length;
  }

  async function remove(path: string, directory: boolean) {
    protectRoots([path]);
    await write([path], async () => {
      await api.remove(relative(path), directory, await revisionFor(path, directory));
      expanded.update(set => new Set([...set].filter(dir => !below(dir, path))));
    });
  }

  async function search(query: string, tags: string[], matchAll: boolean): Promise<SearchMatch[]> {
    const matches = await api.search(query, tags, matchAll);
    const show = get(folderFilesVisible);
    return matches.filter(m => (show || !isFolderFile(m.file_path)) && (usesSections || viewRoots.has(sectionOf("/" + m.file_path))))
      .map(m => ({ ...m, file_path: "/" + m.file_path }));
  }

  // B69/B83. A document opened via search can be in a folder that has never been listed.
  // Remember just its last saved flags so the next save can invalidate matching results too.
  type Flags = Pick<FileSystemNode, "is_hidden" | "is_draft" | "lock">;
  let previous: { path: string; flags: Flags } | undefined;
  function publicationFlags(doc: WorkspaceDocument): Flags {
    const front = header(doc.text);
    const mode = protection(front);
    return {
      is_hidden: doc.hidden,
      is_draft: publicationOf(front) === "draft",
      lock: mode === "individual" ? PostLock.Individual : mode === "shared" ? PostLock.Shared : undefined,
    };
  }

  function updatePublication(doc: WorkspaceDocument | null, inactiveBefore?: WorkspaceDocument) {
    if (!site.capabilities.metadata_visibility || !doc || isFolderFile(doc.path)) {
      if (!inactiveBefore) previous = undefined;
      return;
    }
    const path = "/" + doc.path;
    const dir = parentPath(path);
    const item = cache.get(dir)?.find(node => childPath(dir, node.name) === path);
    const old = item ?? (inactiveBefore ? publicationFlags(inactiveBefore) : previous?.path === path ? previous.flags : undefined);
    const flags = publicationFlags(doc);
    if (!inactiveBefore) previous = { path, flags };
    if (!old || (old.is_hidden === flags.is_hidden && old.is_draft === flags.is_draft && old.lock === flags.lock)) return;
    if (item) {
      Object.assign(item, flags);
      directoryStructure.update(value => value);
    }
    changes.update(n => n + 1);
  }
  const stopPublication = current.subscribe(doc => updatePublication(doc));

  function dispose() {
    stopPublication();
    closed = true;
    generation++;
    cache.clear();
    sectionFiles.clear();
  }

  return { directoryStructure, expanded, loading, changes, refreshList, expand, selectNode, expandAll, reveal, canChange, canCreate, updatePublication,
    create, move, remove, batch, progress, search, dispose, usesSections, sectionOf, inBlog, cursorFor, label, createLabel, grouped, showSection, saveFolder,
    isFolderFile, isPolicy, folderFile, refreshFolder,
    // B48. A legacy Hugo hide/show moves the backing file without changing its tab path.
    setHidden: (path: string, state: boolean) => write([path], async () => {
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
