// B46/B47, CMS-13/14. The actual sidebar model with a disposable in-memory workspace API.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "vite";
import { writable, get } from "svelte/store";

const vite = await createServer({
  configFile: false,
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
  optimizeDeps: { noDiscovery: true },
  appType: "custom",
});
after(() => vite.close());
const { createContentTree, pathsWithParents, filterTree, childPath, relocate } =
  await vite.ssrLoadModule("/src/workspace/contentTree.ts");
const { relativeFilePath, selectedCursor, openTabs, openDocumentTab, setTabTitle, renameOpenTabs, closeTabsUnder, pushClosedTab, popClosedTab, clearClosedTabs } = await vite.ssrLoadModule("/src/stores.ts");

const { folderSections, hugoSections, hugoPaths, splitLayout } = await vite.ssrLoadModule("/src/workspace/explorerSections.ts");
const { documentLabels } = await vite.ssrLoadModule("/src/topbar/tabLabels.ts");
const { newPost } = await vite.ssrLoadModule("/src/workspace/newPost.ts");

const { TabDocument, modifiedTabs } = await vite.ssrLoadModule("/src/content/tabDocument.ts");
const { ChangeSet, EditorState } = await import("@codemirror/state");

function editTab(tab, text) {
  tab.change(ChangeSet.of({from:tab.text.length, insert:text}, tab.text.length), tab.text + text);
}

test("B196 each pending diff belongs to a single revision, including input during a failed request", async () => {
  const tab = new TabDocument({path:"a.md", revision:"a", text:"첫 줄\r\n"});
  editTab(tab, "A");
  let reject;
  const offline = tab.save({save: () => new Promise((_, fail) => { reject = fail; })}, false, assert.fail);
  editTab(tab, "B");
  reject(new Error("offline"));
  assert.equal(await offline, "save_failed");
  assert.equal(tab.error, "offline");
  assert.equal(tab.doc.revision, "a");
  const retry = tab.save({save: async (doc, changes, manual) => {
    assert.equal(doc.path, "a.md");
    assert.equal(doc.revision, "a");
    assert.equal(manual, false);
    assert.deepEqual(changes.edits, [[9, 9, "AB"]]);
    assert.equal(changes.input, "첫 줄\r\nAB");
    return {document:{...doc, revision:"b", text:changes.input}, synced:true};
  }}, false, assert.fail);
  editTab(tab, "C");
  assert.equal(await retry, "ok");
  assert.equal(tab.text, "첫 줄\nABC");
  assert.equal(tab.error, "");
  assert.ok(tab.dirty);
  await tab.save({save:async(doc, changes) => {
    assert.equal(doc.revision, "b");
    assert.deepEqual(changes.edits, [[11, 11, "C"]]);
    return {document:{...doc, revision:"c", text:changes.input}, synced:true};
  }}, true, assert.fail);
  assert.ok(!tab.dirty && tab.pending.empty);
});

test("B196 undo returns to clean unless an upload or unconfirmed write is pending", async () => {
  const tab = new TabDocument({path:"a.md", revision:"old", text:"body"});
  const undo = () => tab.change(ChangeSet.of({from:4, to:5}, 5), "body");
  editTab(tab, "A");
  undo();
  assert.ok(!tab.dirty && tab.pending.empty);
  tab.uploads = true;
  editTab(tab, "A");
  undo();
  assert.ok(tab.dirty);
  const success = {save:async(doc, changes) => ({document:{...doc, text:changes.input}, synced:true})};
  await tab.save(success, false, assert.fail);
  assert.ok(!tab.uploads && !tab.dirty);
  editTab(tab, "A");
  const write = tab.save(success, false, assert.fail);
  undo();
  assert.ok(tab.dirty);
  await write;
  assert.ok(tab.dirty);
  assert.equal(tab.doc.text, "bodyA");
  assert.equal(tab.text, "body");
  await tab.save(success, false, assert.fail);
  assert.ok(!tab.dirty);
  assert.equal(tab.doc.text, "body");
});

test("B196 a generated ID maps through a suspended editor without losing later body edits", async () => {
  const text = "---\ntitle: Old\n---\nbody";
  const tab = new TabDocument({path:"entry.md", revision:"a", text});
  editTab(tab, "A");
  const submit = tab.save({save: async (doc, changes) => ({
    document:{...doc, revision:"b", text:changes.input.replace("title:", "id: generated\ntitle:")}, synced:true
  })}, false, assert.fail);
  editTab(tab, "B");
  tab.suspended = {state:EditorState.create({doc:tab.text, selection:{anchor:tab.text.length}})};
  assert.equal(await submit, "ok");
  assert.equal(tab.text, "---\nid: generated\ntitle: Old\n---\nbodyAB");
  assert.equal(tab.suspended.state.doc.toString(), tab.text);
  assert.equal(tab.suspended.state.selection.main.head, tab.text.length);
  assert.ok(tab.dirty);
  await tab.save({save:async(doc, changes) => {
    assert.deepEqual(changes.edits, [[doc.text.length, doc.text.length, "B"]]);
    return {document:{...doc, revision:"c", text:changes.input}, synced:true};
  }}, false, assert.fail);
  assert.ok(!tab.dirty);
});

test("B197 close targets include hidden tabs, conflicts and incomplete synchronization", async () => {
  const a = new TabDocument({path:"a.md", text:"a"});
  const b = new TabDocument({path:"b.md", text:"b"});
  const tabs = new Map([["/a.md",{buffer:a}], ["/b.md",{buffer:b}], ["/clean.md",{}]]);
  assert.deepEqual(modifiedTabs(tabs), []);
  editTab(a, "1");
  editTab(b, "2");
  assert.deepEqual(modifiedTabs(tabs, "/b.md"), [b]);
  assert.deepEqual(modifiedTabs(tabs, "/clean.md"), []);
  assert.equal(await a.save({save:async() => { throw {conflict:true,message:"changed"}; }}, true, assert.fail), "save_failed");
  assert.equal(a.conflict, "changed");
  assert.equal(a.text, "a1");
  assert.equal(a.doc.text, "a");
  const incomplete = {save:async(doc, changes) => ({document:{...doc, text:changes.input}, synced:false})};
  assert.equal(await b.save(incomplete, true, assert.fail), "sync_failed");
  assert.ok(b.needsSync);
  assert.deepEqual(modifiedTabs(tabs), [a, b]);
});

test("B196 an inactive edit protects its file and ancestors, without blocking unrelated creation", async () => {
  setTabs([]);
  const {tree, api, current, calls} = fixture({folder:{filename:"info.md", page:false}});
  try {
    await tree.refreshList();
    const tab = new TabDocument({path:"notes/part/test.md", text:"file"});
    editTab(tab, "1");
    openDocumentTab("/notes/part/test.md").buffer = tab;
    await assert.rejects(tree.move("/notes","/other"), /변경 사항/);
    await assert.rejects(tree.remove("/notes/part/test.md",false), /변경 사항/);
    await assert.rejects(tree.setHidden("/notes/part/test.md",false), /변경 사항/);
    await assert.rejects(tree.batch(["/post.md","/notes"]), /변경 사항/);
    await assert.rejects(tree.move("/post.md","/notes/part/test.md"), /변경 사항/);
    assert.ok(calls.every(([kind]) => kind === "list"));
    openDocumentTab("/notes/info.md").buffer = {dirty:true};
    await assert.rejects(tree.saveFolder("notes", "a", ""), /원문/);
    assert.equal(get(current).path, "post.md");
    api.create = async path => path;
    await tree.create("other.md", false);
    assert.equal(get(relativeFilePath), "/other.md");
    assert.equal(get(openTabs).get("/notes/part/test.md").buffer, tab);
  } finally {
    tree.dispose();
    setTabs([]);
    relativeFilePath.set("");
  }
});

test("B193 the folder is independent and only the last .md is optional", () => {
  for (const folder of ["blog/_메모/", "/blog/_메모", "blog/_메모"]) {
    for (const input of ["메모.v2", " 메모.v2.md ", "메모.v2.MD"]) {
      const result = newPost(folder, input);
      assert.equal(result.path, "blog/_메모/메모.v2.md");
      assert.equal(result.prefix, "blog/_메모/");
      assert.equal(result.stem, "메모.v2");
      assert.equal(result.appendExtension, input === "메모.v2");
    }
  }
  assert.equal(newPost("", "첫 글").path, "첫 글.md");
  assert.equal(newPost("/", "one.md.md").stem, "one.md");
  for (const name of ["", "   ", ".md", ".MD", ".secret", "..", "one/two.md", "/bad", "a\\b"]) {
    assert.equal(newPost("folder", name).path, "");
  }
  for (const folder of ["//", "one/../two", "one//two", "bad\\two", "./one"]) {
    assert.equal(newPost(folder, "valid").path, "");
  }
});

test("B185 only ambiguous titles and filenames need a qualifier", () => {
  const tabs = new Map([
    ["/docs/one.md", {title: "같은 제목"}], ["/docs/two.md", {title: "같은 제목"}],
    ["/team/notes/a.md", {title: "메모"}], ["/notes/a.md", {title: "메모"}],
    ["/a.md", {title: "메모"}], ["/etc/a.md", {title: "메모"}],
    ["/draft/post.md", {}], ["/public/post.md", {}],
    ["/guide/_index.md", {}], ["/to/index.md", {}], ["/some.md", {title: "요약"}],
  ]);
  const compact = () => documentLabels(tabs, "_index.md").map(({ name, detail }) => [name, detail]);
  assert.deepEqual(compact(), [
    ["같은 제목", "one.md"], ["같은 제목", "two.md"],
    ["메모", "team/notes"], ["메모", "/notes"], ["메모", "/"], ["메모", "etc"],
    ["post.md", "draft"], ["post.md", "public"],
    ["guide/_index.md", ""], ["to/index.md", ""], ["요약", ""],
  ]);
  tabs.delete("/docs/one.md");
  assert.deepEqual(compact()[0], ["같은 제목", ""]);
});

test("B185 middle clipping keeps the series number without splitting a glyph", () => {
  for (const title of ["긴 기술 글 👨‍👧 12편", "서버 운영과 배포 - Part 27", "짧은 제목", "áb́ćd́éf́ǵh́íj́"]) {
    const [{split}] = documentLabels(new Map([["/post.md", {title}]]));
    const segments = new Intl.Segmenter().segment(title);
    assert.ok(split === title.length || segments.containing(split).index === split);
    if (title.endsWith("12편")) assert.ok(title.slice(split).endsWith("12편"));
  }
});

function setTabs(paths) {
  openTabs.set(new Map(paths.map(path => [path, {}])));
}

test("B185 open tabs keep saved titles and positions through moves, not closes", () => {
  setTabs([]);
  const tab = openDocumentTab("/one/post.md");
  setTabTitle("/one/post.md", "메모");
  openDocumentTab("/two/post.md");
  renameOpenTabs("/one", "/moved");
  tab.position = { path: 'one/post.md', revision: "hash", scroll: 330, line: 11, top: -5 };
  assert.equal(openDocumentTab("/moved/post.md"), tab);
  assert.equal(tab.title, "메모");
  assert.equal(openDocumentTab("/two/post.md").position, undefined);
  setTabTitle("/moved/post.md", undefined);
  assert.equal(tab.title, undefined);
  closeTabsUnder("/moved");
  setTabTitle("/moved/post.md", "late response");
  assert.deepEqual(openDocumentTab("/moved/post.md"), {});
  setTabs([]);
});

function fixture(capabilities = {}, sections = [], root, foldersOnly = false) {
  const calls = [];
  const files = new Map([["", ["notes", "post.md"]], ["notes", ["part"]], ["notes/part", ["test.md"]]]);
  const api = {
    async list(dir) {
      calls.push(["list", dir]);
      return (files.get(dir) ?? []).map(name => ({ type_: name.endsWith(".md") ? "File" : "Directory", name, is_hidden: false, children: [] }));
    },
    async search(query, tags, all) {
      calls.push(["search", query, tags, all]);
      return [{file_path:"notes/part/test.md", line_num:3, line_text:"abc", is_hidden:false}];
    },
    async read(path) { calls.push(["read", path]); return {path, revision:"second"}; },
    async move(path, dest, dir, revision) { calls.push(["move", path, dest, dir, revision]); },
    async remove(path, dir, rev) { calls.push(["remove", path, dir, rev]); },
  };
  const current = writable({path:"post.md", revision:"first", text:"", hidden:false});
  const busy = writable(false);
  const dirty = writable(false);
  const tree = createContentTree({capabilities, remote:false}, api, current, busy, dirty, sections, root, foldersOnly);
  return {tree, api, current, busy, dirty, calls};
}

test("B46 unloaded ancestors survive a tag filter, and expansion stays lazy", async () => {
  const { tree, calls } = fixture();
  await tree.refreshList();
  assert.deepEqual(calls, [["list", ""]]);
  const keep = pathsWithParents(await tree.search("abc", ["tag"], true));
  const filtered = () => filterTree(get(tree.directoryStructure)[0].children, "/", keep);
  assert.deepEqual(filtered().map(n => n.name), ["notes"]);
  assert.deepEqual(calls.at(-1), ["search", "abc", ["tag"], true]);
  await tree.refreshList(false, true);
  assert.equal(filtered()[0].children[0].children[0].name, "test.md");
  assert.deepEqual([...get(tree.expanded)], ["/notes", "/notes/part"]);
  tree.expandAll("/", false);
  assert.equal(get(tree.expanded).size, 0);
  tree.dispose();
});

test("B189 folder type, presentation and listing mode are independent", async () => {
  const { folderFilesVisible, setFolderFilesVisible, visibleFiles } = await vite.ssrLoadModule("/src/workspace/folderFiles.ts");
  const folder = {filename:"meta.md", page:false};
  const { tree, api, current, dirty, calls } = fixture({folder, metadata_visibility:true});
  const file = name => ({name, type_:"File", children:[]});
  const rows = [{name:"notes", type_:"Directory", children:[file("meta.md"),file("_index.md")]}];
  assert.equal(tree.usesSections, false);
  assert.equal(tree.isFolderFile("meta.md"), true);
  assert.equal(tree.isPolicy("/a/meta.md"), true);
  assert.equal(tree.isFolderFile("/a/_index.md"), false);
  assert.equal(tree.folderFile(""), "/meta.md");
  assert.equal(tree.folderFile("/a"), "/a/meta.md");
  assert.equal(get(folderFilesVisible), true);
  assert.equal(visibleFiles(rows, folder.filename, true), rows);
  assert.equal(visibleFiles(rows, undefined, false), rows);
  assert.deepEqual(visibleFiles(rows, folder.filename, false)[0].children, [file("_index.md")]);
  assert.equal(rows[0].children.length, 2);
  assert.equal(documentLabels(new Map([["/chapter/meta.md", {}]]), "meta.md")[0].name,"chapter/meta.md");
  assert.equal(documentLabels(new Map([["/chapter/_index.md", {}]]))[0].name,"_index.md");
  api.search = async () => [{file_path:"notes/meta.md"}, {file_path:"notes/other.md"}];
  try {
    setFolderFilesVisible(false);
    assert.equal(tree.cursorFor("/notes/meta.md"), "/notes");
    assert.deepEqual((await tree.search("any", [], false)).map(row => row.file_path), ["/notes/other.md"]);
    setFolderFilesVisible(true);
    assert.equal(tree.cursorFor("/notes/meta.md"), "/notes/meta.md");
    assert.equal((await tree.search("any", [], false)).length, 2);
    current.set({path:"notes/meta.md", revision:"r1", text:"---\nvisibility: private\n---", hidden:false});
    dirty.set(true);
    await assert.rejects(tree.saveFolder("notes","r1",""), /원문/);
    dirty.set(false);
    await assert.rejects(tree.move("/notes/meta.md","/docs/free.md"), /폴더/);
    await assert.rejects(tree.move("/post.md","/meta.md"), /폴더/);
    await assert.rejects(tree.remove("/meta.md", false), /폴더/);
    await assert.rejects(tree.batch(["/post.md","/notes/meta.md"]), /폴더/);
    assert.deepEqual(calls, []);
    assert.equal(get(tree.changes), 0);
  } finally { setFolderFilesVisible(true); tree.dispose(); }
});

test("B189 hide rows without discarding the selected page or auto-opening it", async () => {
  const { setFolderFilesVisible } = await vite.ssrLoadModule("/src/workspace/folderFiles.ts");
  const { tree, api } = fixture({tree_mode:"sections", folder:{filename:"start.md",page:true}});
  api.list = async () => [{name:"guide", type_:"Directory", children:[
    {name:"docs", type_:"Directory", children:[{name:"start.md",type_:"File",children:[]}]},
  ]}];
  try {
    await tree.refreshList();
    setFolderFilesVisible(false);
    assert.equal(await tree.selectNode("/guide/docs", true), undefined);
    assert.equal(tree.isPolicy("/guide/docs/start.md"), false);
    assert.equal(await tree.selectNode("/guide/docs", true), undefined);
    setFolderFilesVisible(true);
    assert.equal(await tree.selectNode("/guide/docs", true), "/guide/docs/start.md");
  } finally { setFolderFilesVisible(true); tree.dispose(); }
});

test("B190 the first lazy expansion opens the folder's own file with no extra lookup", async () => {
  const { setFolderFilesVisible } = await vite.ssrLoadModule("/src/workspace/folderFiles.ts");
  for (const page of [false, true]) {
    const { tree, api, calls } = fixture({folder: {filename:"info.md", page}});
    const list = api.list;
    const folderFile = {name:"info.md", type_:"File", children:[]};
    api.list = async dir => {
      const rows = await list(dir);
      if (dir === "notes") rows.push(folderFile);
      if (dir === "notes/part") rows.push({...folderFile, type_:"Directory"});
      return rows;
    };
    try {
      await tree.refreshList();
      assert.equal(await tree.selectNode("/notes", true), "/notes/info.md");
      assert.equal(get(selectedCursor), "/notes");
      assert.equal(await tree.selectNode("/notes", true), undefined);
      assert.ok(!get(tree.expanded).has("/notes"));
      assert.equal(await tree.selectNode("/notes", true), "/notes/info.md");
      assert.deepEqual(calls, [["list", ""], ["list", "notes"]]);
      assert.equal(await tree.selectNode("/notes/part", true), undefined);
      assert.equal(await tree.selectNode("/notes", true), "/notes/info.md");
      assert.equal(await tree.selectNode("/notes", true), undefined);
      setFolderFilesVisible(false);
      assert.equal(await tree.selectNode("/notes", true), undefined);
      assert.ok(get(tree.expanded).has("/notes"));
      assert.deepEqual(calls, [["list", ""], ["list", "notes"], ["list", "notes/part"]]);
    } finally { setFolderFilesVisible(true); tree.dispose(); }
  }
});

test("B190 a pending disclosure and a folder click share a listing, stale responses never open files", async () => {
  const { setFolderFilesVisible } = await vite.ssrLoadModule("/src/workspace/folderFiles.ts");
  for (const action of ["wait", "collapse", "switch", "hide", "busy", "dispose", "refresh"]) {
    const { tree, api, calls, busy } = fixture({folder:{filename:"info.md", page:false}});
    let release;
    try {
      await tree.refreshList();
      api.list = dir => {
        calls.push(["list", dir]);
        return new Promise(resolve => { release = resolve; });
      };
      selectedCursor.set("/post.md");
      tree.expand("/notes", true);
      const pending = tree.selectNode("/notes", true);
      assert.deepEqual(calls, [["list", ""], ["list", "notes"]]);
      if (action === "collapse") assert.equal(await tree.selectNode("/notes", true), undefined);
      if (action === "switch") assert.equal(await tree.selectNode("/post.md", false), "/post.md");
      if (action === "hide") setFolderFilesVisible(false);
      if (action === "busy") busy.set(true);
      if (action === "dispose") tree.dispose();
      if (action === "refresh") {
        api.list = async () => [];
        await tree.refreshList();
      }
      release([{name:"info.md", type_:"File", children:[]}]);
      assert.equal(await pending, action === "wait" ? "/notes/info.md" : undefined, action);
    } finally { setFolderFilesVisible(true); tree.dispose(); }
  }
});

test("B168 saving folder properties refreshes only siblings and keeps open descendants", async () => {
  const { tree, api, current, calls } = fixture({
    folder_navigation: true,
    content_sections: [{ id: "blog", label: "글", folder: "" }, { id: "lab", label: "연구", folder: "lab" }],
  });
  const list = api.list;
  let saved = false;
  api.list = async path => {
    const entries = await list(path);
    if (path === "notes") {
      entries.unshift({ type_: "Directory", name: "extra", children: [] });
      if (saved) entries.reverse();
    }
    return entries;
  };
  api.saveFolder = async (_dir, revision) => {
    if (revision !== "current") throw new Error("conflict");
    saved = true;
  };
  await tree.showSection("");
  await tree.refreshList(false, true, "");
  const siblings = () => get(tree.directoryStructure)[0].children[0].children;
  const before = get(current);
  calls.length = 0;
  assert.deepEqual(siblings().map(node => node.name), ["extra", "part"]);
  await assert.rejects(tree.saveFolder("notes/part", "stale", ""), /conflict/);
  assert.deepEqual(calls, []);
  await tree.saveFolder("notes/part", "current", "---\nweight: 1\n---\n");
  assert.deepEqual(siblings().map(node => node.name), ["part", "extra"]);
  assert.equal(siblings()[0].children[0].name, "test.md");
  assert.ok(get(tree.expanded).has("/notes/part"));
  assert.equal(get(current), before);
  await tree.saveFolder("lab/folder", "current", "");
  assert.deepEqual(calls, [["list", "notes"]]);
  calls.length = 0;
  await tree.saveFolder("notes", "current", "");
  assert.deepEqual(calls, [["list", ""]]);
  assert.equal(siblings()[0].children[0].name, "test.md");
  tree.dispose();
});

test("B47 root drop, prefix-safe folder moves, revision checks and tab updates", async () => {
  const { tree, calls, dirty, busy } = fixture();
  await tree.refreshList();
  assert.equal(childPath("/", "post.md"), "/post.md");
  assert.equal(relocate("/old-two/a.md", "/old", "/new"), "/old-two/a.md");
  relativeFilePath.set("/post.md");
  setTabs(["/post.md", "/notes/part/test.md", "/notes2/other.md"]);
  const navigationLocks = [];
  const off = relativeFilePath.subscribe(() => navigationLocks.push(get(busy)));
  await tree.move("/post.md", "/notes/post.md");
  off();
  assert.deepEqual(navigationLocks, [false, false]);
  assert.deepEqual(calls[1], ["move", "post.md", "notes/post.md", false, "first"]);
  assert.equal(get(relativeFilePath), "/notes/post.md");
  assert.equal(get(selectedCursor), "/notes/post.md");
  await assert.rejects(tree.move("/notes", "/notes/part/new"));
  dirty.set(true);
  await assert.rejects(tree.move("/notes", "/renamed"));
  dirty.set(false);
  await tree.move("/notes", "/renamed");
  assert.ok(calls.some(call => call[0] === "move" && call[2] === "renamed" && call[3] === true));
  assert.deepEqual([...get(openTabs).keys()], ["/renamed/post.md", "/renamed/part/test.md", "/notes2/other.md"]);
  assert.equal(get(relativeFilePath), "/renamed/post.md");
  await tree.remove("/post.md", false);
  assert.deepEqual(calls.at(-1), ["remove", "post.md", false, "first"]);
  tree.dispose();
});

test("B47 late list responses cannot populate a closed workspace", async () => {
  const { tree, api } = fixture();
  let resolve;
  api.list = () => new Promise(done => { resolve = done; });
  const pending = tree.refreshList();
  tree.dispose();
  resolve([{name:"wrong.md", directory:false}]);
  await pending;
  assert.deepEqual(get(tree.directoryStructure), []);
});

test("B47 reopening a closed tab follows a moved folder but skips removed descendants", () => {
  clearClosedTabs();
  pushClosedTab("/notes/guide.md");
  pushClosedTab("/notes/old/first.md");
  renameOpenTabs("/notes", "/published");
  closeTabsUnder("/published/old");
  assert.equal(popClosedTab([]), "/published/guide.md");
  assert.equal(popClosedTab([]), undefined);
});

// B46. The sidebar renders the literal query returned by the workspace, not a pattern.
const { groupByFile } = await vite.ssrLoadModule("/src/sidebar/searchResults.ts");

test("group hits by path and show matching source lines even with long Korean prefixes", () => {
  const line = "아주 긴 글 😀 ".repeat(40) + "C++[1] / c++[1] <strong>";
  const result = groupByFile([
    { file_path: "/기술/example.md", line_num: 8, line_text: line, is_hidden: false },
    { file_path: "/example.md", line_num: 2, line_text: "C++[1]", is_hidden: true, is_draft: false, lock: "individual" },
    { file_path: "/기술/example.md", line_num: 17, line_text: "C++[1]", is_hidden: false },
  ], "C++[1]");
  assert.equal(result.length, 2);
  const [post, root] = result;
  assert.equal(post.directory, "기술");
  assert.equal(post.name, "example.md");
  assert.deepEqual(post.lines.map(m => m.number), [8, 17]);
  const hit = post.lines[0];
  assert.equal(hit.text, line);
  assert.ok(hit.pieces[0].startsWith("…") && hit.pieces[0].length < 12);
  assert.deepEqual(hit.pieces.slice(1), ["C++[1]", " / ", "c++[1]", " <strong>"]);
  assert.equal(root.hidden, true);
  assert.equal(root.lock, "individual"); // B79. Both badges can be present.
  assert.equal(root.directory, "");
  assert.deepEqual(groupByFile([], ""), []);
});

test("B83 changing only the lock refreshes the cached draft and grouped search without re-listing", async () => {
  const { tree, calls, current } = fixture({metadata_visibility: true});
  await tree.refreshList();
  const row = get(tree.directoryStructure)[0].children.find(node => node.name === "post.md");
  const start = get(tree.changes);
  const hash = "$argon2id$v=19$m=19456,t=2,p=1$MTIzNDU2Nzg5MGFiY2RlZg$MDEyMzQ1Njc4OUFCQ0RFRg";
  for (const [index, [fields, kind]] of [
    ["protected: true", "shared"],
    ["protected: true\npassword_hash: " + hash, "individual"],
    ["password_hash: " + hash, "individual"],
    ["protected: false", undefined],
  ].entries()) {
    current.set({path:"post.md", hidden:false, text:"---\ntitle: t\n"+fields+"\n---\nkey\n"});
    assert.equal(row.is_draft, true);
    assert.equal(row.lock, kind);
    assert.equal(get(tree.changes), start + [1, 2, 2, 3][index]);
    const [group] = groupByFile([{...row, file_path: "/post.md", line_num: 7, line_text: "key"}], "key");
    assert.equal(group.draft, true);
    assert.equal(group.lock, kind);
  }
  assert.deepEqual(calls, [["list", ""]]);
  tree.dispose();
});

test("B83 a result in an unopened folder tracks lock and visibility without listing that folder", async () => {
  const { tree, current, calls } = fixture({metadata_visibility: true});
  await tree.refreshList();
  const start = get(tree.changes);
  const path = "notes/part/test.md";
  const save = (fields, body = "text") => current.set({ path, hidden: false, text: "---\ntitle: t\n"+fields+"\n---\n"+body });
  save("visibility: draft");
  assert.equal(get(tree.changes), start);
  save("visibility: draft\nprotected: true");
  assert.equal(get(tree.changes), start+1);
  save("visibility: draft\nprotected: true", "more");
  assert.equal(get(tree.changes), start+1);
  save("visibility: public\nprotected: true");
  assert.equal(get(tree.changes), start+2);
  assert.deepEqual(calls, [["list", ""]]);
  tree.dispose();
});

test("B77 reselecting the same folder collapses it even during the first listing", async () => {
  const { tree, calls } = fixture();
  await tree.refreshList();
  assert.equal(await tree.selectNode("/notes", true), undefined);
  assert.equal(get(selectedCursor), "/notes");
  assert.deepEqual([...get(tree.expanded)], ["/notes"]);
  tree.selectNode("/notes", true);
  assert.equal(get(tree.expanded).size, 0);
  await new Promise(done => setImmediate(done));
  assert.equal(get(tree.expanded).size, 0);
  tree.selectNode("/notes", true);
  assert.deepEqual([...get(tree.expanded)], ["/notes"]);
  assert.equal(get(tree.directoryStructure)[0].children[0].children[0].name, "part");
  assert.equal(await tree.selectNode("/post.md", false), "/post.md");
  tree.selectNode("/notes", true);
  assert.ok(get(tree.expanded).has("/notes")); // Selected from a different row.
  tree.selectNode("/notes", true);
  assert.equal(get(tree.expanded).size, 0);
  assert.deepEqual(calls, [["list", ""], ["list", "notes"]]);
  tree.dispose();
});

test("B77 a section opens its configured index only while it exists in the full listing", async () => {
  const { tree, api } = fixture({ tree_mode: "sections", folder: { filename: "start.md", page: true } });
  const chapter = { name: "chapter", type_: "Directory", children: [
    { name: "start.md", type_: "File", children: [] },
    { name: "nested", type_: "Directory", children: [] },
  ] };
  api.list = async () => [{ name: "docs", type_: "Directory", children: [chapter] }];
  await tree.refreshList();
  const path = "/docs/chapter";
  assert.equal(await tree.selectNode(path, true), path + "/start.md");
  assert.deepEqual([...get(tree.expanded)], [path]);
  assert.equal(await tree.selectNode(path, true), undefined); // Collapse without reopening the index.
  assert.equal(get(tree.expanded).has(path), false);
  assert.equal(await tree.selectNode(path, true), path + "/start.md");
  assert.equal(await tree.selectNode(path + "/nested", true), undefined);
  assert.ok(get(tree.expanded).has(path + "/nested"));
  tree.expand(path, false);
  chapter.children.shift();
  await tree.refreshList();
  assert.equal(await tree.selectNode(path, true), undefined);
  assert.ok(get(tree.expanded).has(path));
  tree.dispose();
});

test("B54 section trees use the common API and take the folder index from the workspace", async () => {
  // No profile or Hugo flags. This layout deliberately has a different index name.
  const { tree, api, calls, current } = fixture({ tree_mode: "sections", folder: { filename: "start.md", page: true } });
  api.list = async (dir) => {
    calls.push(["list", dir]);
    return [{ name: "docs", type_: "Directory", children: [
      { name: "first.md", type_: "File", children: [] },
      { name: "chapter", type_: "Directory", children: [{ name:"start.md", type_: "File", children: [] }] },
    ] }];
  };
  api.create = async (name, folder) => { calls.push(["create", name, folder]); return "docs/chapter/start.md"; };
  api.setHidden = async (path, state) => calls.push(["hidden", path, state]);
  await tree.refreshList();
  await tree.create("docs/chapter", true);
  assert.equal(get(relativeFilePath), "/docs/chapter/start.md");
  assert.equal(get(selectedCursor), "/docs/chapter");
  assert.equal(tree.sectionOf("/docs/chapter/start.md"), "docs");
  assert.equal(tree.cursorFor("/docs/chapter/_index.md"), "/docs/chapter/_index.md");
  await tree.move("/docs/first.md", "/docs/second.md");
  await tree.remove("/docs/second.md", false);
  assert.deepEqual(calls.filter(row => row[0] !== "list"), [
    ["create", "docs/chapter", true],
    ["move", "docs/first.md", "docs/second.md", false, undefined],
    ["remove", "docs/second.md", false, undefined],
  ]);
  current.set({ path:"docs/visible.md", fields:["title"], text:"body", revision:"old", hidden:false });
  api.read = async () => ({ hidden:true, page_url:"https://example.test/hidden/", revision:"changed" });
  await tree.setHidden("/docs/visible.md", false);
  assert.deepEqual(calls.at(-1), ["hidden", "docs/visible.md", false]);
  assert.equal(get(current).revision, "old");
  assert.deepEqual(get(current).fields, ["title"]);
  assert.equal(get(current).hidden, true);
  tree.dispose();
});

test("B54 app commands carry the workspace which created the callback", async () => {
  const { serverTools } = await vite.ssrLoadModule("/src/workspace/serverTools.ts");
  const { workspaceApi } = await vite.ssrLoadModule("/src/workspace/api.ts");
  const calls = [];
  const original = globalThis.window;
  try {
    globalThis.window = { __TAURI_INTERNALS__: { invoke: async (name, args) => {
      calls.push([name, args]);
      if (name === "workspace_save") return { revision:"next", hidden:false, synced:true };
      if (name === "check_server") throw { message: "workspace closed" };
    } } };
    const old = serverTools("old");
    const next = serverTools("new");
    const file = workspaceApi({ id:"new" });
    await next.explorer.list("/site");
    await old.plugins.run("fixture", "{}");
    await old.terminal.stop();
    await assert.rejects(old.checkServer(), /workspace closed/);
    await file.create("note.md", false, "Title");
    await file.move("note.md", "new.md", false, "base");
    await file.remove("folder", true);
    assert.deepEqual(calls.map(([command, { id }]) => [command, id]), [
      ["list_remote_dir", "new"], ["run_plugin", "old"], ["stop_pty_cmd", "old"], ["check_server", "old"],
      ["workspace_create", "new"], ["workspace_move", "new"], ["workspace_remove", "new"],
    ]);
    const doc = { path:"note.md", revision:"v1", text:"a", fields:["title", "tags"] };
    const { document } = await file.save(doc, { edits:[[1, 1, "b"]], input:"ab" }, false);
    assert.equal(document.text, "ab");
    assert.equal(document.revision, "next");
    assert.deepEqual(document.fields, doc.fields);
    assert.deepEqual(Object.keys(calls.at(-1)[1]).sort(), ["edits", "id", "manual", "path", "revision"]);
  } finally {
    if (original === undefined) delete globalThis.window;
    else globalThis.window = original;
  }
});

test("B54 closing while a terminal connects finishes before reopening, even after an error", async () => {
  const { serverTools } = await vite.ssrLoadModule("/src/workspace/serverTools.ts");
  const calls = [];
  let deny;
  const original = globalThis.window;
  try {
    globalThis.window = { __TAURI_INTERNALS__: { invoke: async (name) => {
      calls.push(name);
      if (calls.length === 1) return new Promise((_, reject) => { deny = reject; });
    } } };
    const pty = serverTools("a").terminal;
    const opening = pty.start(80, 24, {});
    const closed = pty.stop();
    const reopened = pty.start(120, 40, {});
    await Promise.resolve();
    assert.deepEqual(calls, ["start_pty_cmd"]);
    deny("interrupted");
    await assert.rejects(opening, /interrupted/);
    await Promise.all([closed, reopened]);
    assert.deepEqual(calls, ["start_pty_cmd", "stop_pty_cmd", "start_pty_cmd"]);
  } finally {
    if (original === undefined) delete globalThis.window;
    else globalThis.window = original;
  }
});

test("B55 schedules carry only the active workspace, plugin name and fixed ID", async () => {
  const { serverTools } = await vite.ssrLoadModule("/src/workspace/serverTools.ts");
  const original = globalThis.window;
  try {
    const calls = [];
    globalThis.window = { __TAURI_INTERNALS__: { invoke: async (name, args) => calls.push([name, args]) } };
    const plugins = serverTools("workspace").plugins;
    await plugins.register("blog-backup", "weekly-backup");
    await plugins.unregister("blog-backup", "weekly-backup");
    const request = {id:"workspace", name:"blog-backup", triggerId:"weekly-backup"};
    assert.deepEqual(calls, [["register_plugin_cron",request], ["unregister_plugin_cron",request]]);
  } finally {
    if (original === undefined) delete globalThis.window;
    else globalThis.window = original;
  }
});

test("B90 selected descendants move once, active article and tabs follow", async () => {
  const { tree, calls } = fixture();
  await tree.refreshList();
  relativeFilePath.set("/notes/part/test.md");
  setTabs(["/notes/part/test.md", "/post.md"]);
  assert.equal(await tree.batch(["/notes/part/test.md", "/post.md", "/notes"], "/dst"), 2);
  assert.deepEqual(calls.filter(x => x[0] === "move"), [
    ["move", "post.md", "dst/post.md", false, "first"],
    ["move", "notes", "dst/notes", true, undefined],
  ]);
  assert.equal(get(relativeFilePath), "/dst/notes/part/test.md");
  assert.deepEqual([...get(openTabs).keys()], ["/dst/notes/part/test.md", "/dst/post.md"]);
});

test("B90 refuse conflicts, dirty documents and self drops before changes", async () => {
  const { tree, calls, dirty, api } = fixture();
  await tree.refreshList();
  tree.reveal("/notes/part/test.md");
  await tree.refreshList(false);
  const items = ["/post.md", "/notes/part/test.md"];
  await assert.rejects(tree.batch(["/notes", "/post.md"], "/notes/part"), /선택한 폴더/);
  api.list = async () => [{name:"test.md"}];
  await assert.rejects(tree.batch(items, "/dst"), /같은 이름/);
  dirty.set(true);
  await assert.rejects(tree.batch(items));
  assert.ok(!calls.some(x => ["remove","move"].includes(x[0])));
});

test("B90 partial deletion closes only completed tabs and reports the failed path", async () => {
  const { tree, api, busy } = fixture();
  await tree.refreshList();
  relativeFilePath.set("/post.md");
  setTabs(["/notes/part/test.md", "/post.md"]);
  api.remove = async path => { if (path === "post.md") throw new Error("changed"); };
  await assert.rejects(tree.batch(["/notes", "/post.md"]), /1\/2.*post.md.*changed/);
  assert.deepEqual([...get(openTabs).keys()], ["/post.md"]);
  assert.equal(get(relativeFilePath), "/post.md");
  assert.equal(get(busy), false);
  assert.equal(get(tree.progress), "");
});

test("B186 the settings and the tree import the same initial layout only once", () => {
  const content_sections = [
    { id:"blog", folder:"", label:"글" },
    { id:"notes", folder:"notes", label:"연구" },
  ];
  const archive = {folder:"archive",label:"자료"};
  const root = {folder:".",label:"글"};
  const edited = {folder:"notes", label:"Lab"};
  assert.deepEqual(folderSections({content_sections}, [archive, edited]), [root, edited, archive]);
  assert.deepEqual(folderSections({content_dir:"articles"}, [archive]),
    [{folder:".", label:"articles"}, archive]);
  const explicit = [archive, {...root,label:"기록"}];
  const stored = splitLayout(explicit, false);
  assert.deepEqual(stored, { sections: [archive], root: {label:"기록",position:1} });
  assert.deepEqual(folderSections({content_sections}, stored.sections, stored.root), explicit);
  assert.deepEqual(folderSections({content_sections}, [], {label:"글", position:2}), [root]);
  assert.deepEqual(splitLayout([archive], false), {sections:[archive], root:undefined});
  assert.throws(() => splitLayout([], false), /하나 이상/);
  const paths = ["blog","projects"];
  const old = hugoSections(paths, [archive]);
  assert.deepEqual(old.map(r => r.folder), [...paths, "archive"]);
  const reordered = [archive, old[1], {...old[0], label:"별칭"}];
  assert.deepEqual(hugoSections(paths, reordered), reordered);
  assert.deepEqual(hugoPaths(paths, reordered, false), ["projects","blog"]);
  assert.deepEqual(hugoPaths(paths, reordered.slice(0,2), false), ["projects"]);
  assert.deepEqual(hugoPaths([], [{folder:"blog/part"}, ...reordered], true), ["archive","projects","blog"]);
});

test("B186 removing a public section from the view keeps the folder, path and engine rules", async () => {
  const capabilities = {content_sections:[
    {id:"blog", folder:"", label:"공개 글"}, {id:"notes", folder:"notes", label:"기록"}
  ]};
  const {tree, calls} = fixture(capabilities, [
    {folder:"notes/part",label:"Part"}
  ], {position:1,label:"다른 글"});
  await tree.refreshList();
  const nodes = () => get(tree.directoryStructure);
  assert.deepEqual(nodes().map(root => [root.name, tree.label(root.name)]),
    [["notes/part","Part"],["","다른 글"]]);
  assert.deepEqual(calls, [["list",""]]);
  await tree.showSection("notes/part");
  assert.deepEqual(nodes()[0].children.map(x => x.name), ["test.md"]);
  assert.deepEqual(nodes()[1].children.map(x => x.name), ["notes","post.md"]);
  assert.deepEqual(nodes()[1].children[0].children, []);
  assert.equal(tree.sectionOf("/notes"), "");
  assert.equal(tree.sectionOf("/notes/part/test.md"), "notes/part");
  assert.equal(tree.inBlog("/notes/part/test.md"), false);
  await assert.rejects(tree.move("/notes/part/test.md", "/test.md"), /같은 콘텐츠 영역/);
  tree.dispose();
  const single = fixture(capabilities,[],{position:0,label:"전부"}).tree;
  await single.refreshList(true, true);
  assert.equal(get(single.directoryStructure).length, 1);
  assert.equal(get(single.directoryStructure)[0].children[0].children[0].children[0].name,"test.md");
  assert.equal(single.sectionOf("/notes/part/test.md"), "");
  assert.equal(single.label(""),"전부");
  single.dispose();
});

test("B187 named roots have no synthetic dot and a single selected folder is still loaded", async () => {
  const content_sections = [
    {id:"blog", label:"일지", folder:"notes", url:"/blog/", blog:true},
    {id:"works", label:"작품", folder:"portfolio", url:"/work/", blog:false},
    {id:"archive", label:"보관", folder:"archive", url:"/blog/archive/", blog:true},
  ];
  const initial = folderSections({content_dir:"content",content_sections});
  assert.deepEqual(initial.map(x => x.folder), ["notes","portfolio","archive"]);
  const personal = [{folder:"notes/part", label:"일부"}];
  assert.deepEqual(folderSections({content_sections}, personal, undefined, true), personal);
  const {tree,calls} = fixture({content_sections},personal,undefined,true);
  await tree.refreshList();
  assert.equal(tree.grouped, true);
  assert.deepEqual(get(tree.directoryStructure).map(n => n.name), ["notes/part"]);
  await tree.showSection("notes/part");
  assert.deepEqual(calls, [["list",""],["list","notes"],["list","notes/part"]]);
  assert.equal(get(tree.directoryStructure)[0].children[0].name,"test.md");
  assert.equal(tree.inBlog("/notes/part/test.md"),true);
  assert.equal(tree.inBlog("/archive/web/test.md"),true);
  assert.equal(tree.inBlog("/portfolio/test.md"),false);
  assert.equal(tree.inBlog("/notes-other/test.md"),false);
  assert.equal((await tree.search("abc", [], false)).length,1);
  tree.dispose();
  const other = fixture({content_sections},[initial[1]],undefined,true).tree;
  assert.deepEqual(await other.search("abc",[],false),[]);
  other.dispose();
});

test("B180 nested explorer sections have real paths and never alter publication or duplicate rows", async () => {
  const {tree, calls} = fixture({content_sections:[
    {id:"blog", folder:"", label:"글"}, {id:"projects", folder:"projects", label:"프로젝트"}
  ]}, [{folder:"notes/part",label:"참고 자료"},{folder:"projects",label:"작품"}]);
  await tree.refreshList();
  const nodes = () => get(tree.directoryStructure);
  assert.deepEqual(nodes().map(item => tree.label(item.name)), ["글", "작품", "참고 자료"]);
  assert.equal(tree.sectionOf("/notes/part/test.md"), "notes/part");
  assert.equal(tree.sectionOf("/notes/partial/file.md"), "");
  assert.equal(tree.inBlog("/notes/part"), true);
  assert.equal(tree.inBlog("/projects/test.md"), false);
  await tree.showSection("");
  await tree.refreshList(false, true, "");
  assert.deepEqual(calls, [["list",""], ["list","notes"]]);
  assert.equal(nodes()[0].children[0].children.length,0);
  await tree.showSection("notes/part");
  assert.deepEqual(calls.at(-1), ["list","notes/part"]);
  assert.equal(nodes()[2].children[0].name, "test.md");
  assert.equal(nodes()[0].children[0].children.length,0);
  await assert.rejects(tree.batch(["/notes"]), /탐색기 섹션/);
  await assert.rejects(tree.remove("/notes",true), /탐색기 섹션/);
  await assert.rejects(tree.move("/notes", "/renamed"), /탐색기 섹션/);
  await assert.rejects(tree.move("/notes/part/test.md","/projects/demo.md"), /같은 콘텐츠 영역/);
  await tree.move("/notes/part/test.md","/test.md");
  assert.deepEqual(calls.find(row=>row[0]==="move"),["move","notes/part/test.md","test.md",false,"second"]);
  tree.dispose();
});

test("B180 Markdown and Hugo views use the same nested section mapping", async () => {
  for (const capabilities of [{}, {tree_mode:"sections",folder:{filename:"_index.md",page:true}}]) {
    const {tree,api}=fixture(capabilities,[{folder:"notes/part",label:"모음"}]);
    if (capabilities.tree_mode === "sections") {
      const list=api.list;
      api.list=async () => [{...(await list(""))[0], children:[{...(await list("notes"))[0],children:await list("notes/part")}]}];
    }
    await tree.refreshList();
    await tree.showSection("notes/part");
    const roots = get(tree.directoryStructure);
    assert.equal(roots[1].name, "notes/part");
    assert.deepEqual(roots[1].children.map(x => x.name), ["test.md"]);
    assert.equal(tree.sectionOf("/notes/part/test.md"), "notes/part");
    assert.equal(tree.label("notes/part"),"모음");
    tree.dispose();
  }
});

test("B156 configured roots retain their order, labels and real paths with lazy loads", async () => {
  const { tree, calls } = fixture({ content_sections: [
    { id:"empty", folder:"empty", label:"준비 중" },
    { id:"blog", folder:"", label:"기술 일지" },
    { id:"notes", folder:"notes", label:"연구 기록" },
  ]});
  await tree.refreshList();
  const nodes = () => get(tree.directoryStructure);
  assert.deepEqual(nodes().map(root => tree.label(root.name)), ["준비 중", "기술 일지", "연구 기록"]);
  assert.deepEqual(nodes().map(root => root.children.map(child => child.name)), [[], ["post.md"], []]);
  assert.equal(tree.sectionOf("/notes/part/test.md"), "notes");
  assert.equal(tree.sectionOf("/other/notes/test.md"), "");
  assert.equal(tree.sectionOf("/notes-extra"), "");
  assert.equal(tree.sectionOf("/projects/old.md"), "");
  assert.equal(tree.createLabel("notes"), "새 연구 기록");
  assert.equal(tree.createLabel(""), "새 글");
  await tree.refreshList(false, true, "empty");
  assert.deepEqual(calls, [["list", ""]]);
  await tree.refreshList(false, true, "notes");
  assert.deepEqual(calls, [["list", ""], ["list", "notes"], ["list", "notes/part"]]);
  assert.equal(nodes()[2].children[0].children[0].name, "test.md");
  tree.expandAll("/", false);
  assert.ok(get(tree.expanded).has("/notes/part"));
  tree.expandAll("/notes", false);
  assert.deepEqual([...get(tree.expanded)], ["/notes"]);
  await assert.rejects(tree.move("/notes/part", "/empty/part"), /같은 콘텐츠 영역/);
  await assert.rejects(tree.batch(["/notes/part", "/post.md"], "/notes"), /같은 콘텐츠 영역/);
  assert.ok(!calls.some(([op]) => op !== "list"));
  tree.dispose();
});

test("B156 refresh reads the root and only the selected section, preserving expansion", async () => {
  const {tree, calls} = fixture({content_sections:[
    {id:"blog", label:"글", folder:""}, {id:"notes", label:"연구", folder:"notes"},
    {id:"talks", label:"발표", folder:"talks"},
  ]});
  await tree.refreshList();
  await tree.showSection("notes");
  await tree.refreshList(false, true, "notes");
  assert.deepEqual(calls, [["list", ""], ["list", "notes"], ["list", "notes/part"]]);
  calls.length = 0;
  await tree.showSection("");
  await tree.refreshList();
  assert.deepEqual(calls, [["list", ""]]);
  await tree.showSection("talks");
  assert.deepEqual(calls, [["list", ""]]);
  assert.ok(get(tree.expanded).has("/notes/part"));
  await tree.showSection("notes");
  assert.deepEqual(calls, [["list", ""], ["list", "notes"], ["list", "notes/part"]]);
  assert.equal(get(tree.directoryStructure)[1].children[0].children[0].name, "test.md");
  tree.dispose();
});
