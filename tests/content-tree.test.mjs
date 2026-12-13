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
const { relativeFilePath, selectedCursor, openTabs, renameOpenTabs, closeTabsUnder, pushClosedTab, popClosedTab, clearClosedTabs } = await vite.ssrLoadModule("/src/stores.ts");

function fixture() {
  const calls = [];
  const files = new Map([["", ["notes", "post.md"]], ["notes", ["part"]], ["notes/part", ["test.md"]]]);
  const api = {
    async list(dir) {
      calls.push(["list", dir]);
      return (files.get(dir) ?? []).map(name => ({ directory: !name.endsWith(".md"), name }));
    },
    async search(query, tags, all) {
      calls.push(["search", query, tags, all]);
      return [{file_path:"notes/part/test.md", line_num:3, line_text:"abc", is_hidden:false}];
    },
    async read(path) { calls.push(["read", path]); return {path, revision:"second"}; },
    async move(doc, dest) { calls.push(["move", doc.revision, dest]); },
    async moveFolder(path, dest) { calls.push(["moveFolder", path, dest]); },
    async remove(path, dir, rev) { calls.push(["remove", path, dir, rev]); },
  };
  const current = writable({path:"post.md", revision:"first"});
  const busy = writable(false);
  const dirty = writable(false);
  const tree = createContentTree({hugo_tools:false, remote:false}, api, current, busy, dirty);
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

test("B47 root drop, prefix-safe folder moves, revision checks and tab updates", async () => {
  const { tree, calls, dirty, busy } = fixture();
  await tree.refreshList();
  assert.equal(childPath("/", "post.md"), "/post.md");
  assert.equal(relocate("/old-two/a.md", "/old", "/new"), "/old-two/a.md");
  relativeFilePath.set("/post.md");
  openTabs.set(["/post.md", "/notes/part/test.md", "/notes2/other.md"]);
  const navigationLocks = [];
  const off = relativeFilePath.subscribe(() => navigationLocks.push(get(busy)));
  await tree.move("/post.md", "/notes/post.md");
  off();
  assert.deepEqual(navigationLocks, [false, false]);
  assert.deepEqual(calls[1], ["move", "first", "notes/post.md"]);
  assert.equal(get(relativeFilePath), "/notes/post.md");
  assert.equal(get(selectedCursor), "/notes/post.md");
  await assert.rejects(tree.move("/notes", "/notes/part/new"));
  dirty.set(true);
  await assert.rejects(tree.move("/notes", "/renamed"));
  dirty.set(false);
  await tree.move("/notes", "/renamed");
  assert.ok(calls.some(call => call[0] === "moveFolder" && call[2] === "renamed"));
  assert.deepEqual(get(openTabs), ["/renamed/post.md", "/renamed/part/test.md", "/notes2/other.md"]);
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
    { file_path: "/example.md", line_num: 2, line_text: "C++[1]", is_hidden: true },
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
  assert.equal(root.directory, "");
  assert.deepEqual(groupByFile([], ""), []);
});
