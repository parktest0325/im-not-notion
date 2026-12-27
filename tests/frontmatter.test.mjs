// B43, CMS-06/08. Load the webview's TypeScript without starting a listener.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { EditorSelection, EditorState } from "@codemirror/state";
import { createServer } from "vite";

const vite = await createServer({
  configFile: false,
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
  optimizeDeps: { noDiscovery: true },
  appType: "custom",
});
after(() => vite.close());
const { fields, header, updateField, valueOf, bodyStart, imageChange, publication, togglePublication, protection, setProtection } = await vite.ssrLoadModule("/src/workspace/frontmatter.ts");
// B54. Match the field keys sent by the engine integration tests.
const hugo = ["title", "timestamp", "draft", "tags"];
const project = ["title", "date", "visibility", "protected", "tags", "description", "cover_image", "pinned", "id"];
const post = [...project, "category", "series", "series_order"];
const field = (key, profile = "innk") => fields(profile === "hugo" ? hugo : post).find(item => item.key === key);
const edit = (text, key, value, profile) => updateField(header(text), field(key, profile), value);

test("a first attachment and a selection crossing the YAML header preserve all properties", () => {
  const metadata = "---\nid: 26de4429-4134-42da-8ae3-37efcc34b058\ntitle: A\nvisibility: draft\n---\n";
  for (const tail of ["", "\n", "본문\n"]) {
    const doc = metadata + tail;
    assert.equal(bodyStart(doc), metadata.length);
    for (const from of [0, 4, metadata.length]) {
      const change = imageChange(doc, from, from, "note.assets/1.png");
      const updated = doc.slice(0, change.from) + change.insert + doc.slice(change.to);
      assert.equal(header(updated).yaml, header(doc).yaml);
      assert.ok(updated.startsWith(metadata + "![](note.assets/1.png)"));
      assert.ok(updated.endsWith(tail));
    }
  }
  const doc = metadata + "keep";
  assert.equal(imageChange(doc, 3, doc.length, "x").to, metadata.length);
  assert.equal(imageChange(metadata.trimEnd(), 0, 0, "x").insert, "\n\n![](x)");
  assert.equal(bodyStart("\uFEFF+++\r\ntitle = 'A'\r\n+++\r\n본문"), "\uFEFF+++\r\ntitle = 'A'\r\n+++\r\n".length);
  assert.deepEqual(imageChange("plain", 2, 4, "x"), { from: 2, to: 4, insert: "![](x)" });
});

test("B192 folder preview retains the saved counts, nested restrictions and unknown states", async () => {
  const { appliedCounts, folderScope } = await vite.ssrLoadModule("/src/workspace/folderProperties.ts");
  const posts = Object.freeze({public: 7, private: 1, draft: 1, unknown: 2});
  const nested = Object.freeze({public: 3, private: 3, draft: 3, unknown: 2});
  const range = {folders: 6, posts, nested};
  assert.deepEqual(appliedCounts(range, "public"), nested);
  assert.deepEqual(appliedCounts(range, folderScope("private", "public")),
                   {public: 0, private: 6, draft: 3, unknown: 2});
  assert.deepEqual(appliedCounts(range, folderScope("draft", "private")),
                   {public: 0, private: 0, draft: 9, unknown: 2});
  assert.equal(posts.public, 7);
});

test("B88 multiple clipboard images keep order and use a single undoable insertion", () => {
  const text = "---\ntitle: A\n---\noriginal";
  const change = imageChange(text, 1, 3, ["a.assets/1.png", "a.assets/2.webp"]);
  assert.equal(change.from, bodyStart(text));
  assert.equal(change.to, change.from);
  assert.equal(change.insert, "![](a.assets/1.png)\n\n![](a.assets/2.webp)\n\n");
});

test("Hugo JSON and TOML keep their full headers on the first image", () => {
  const meta = { title: 'A "}" and \\', params: { images: [{ alt: "{" }] } };
  for (const prefix of [JSON.stringify(meta), JSON.stringify(meta, null, 2), "+++\ntitle = 'Title'\n+++"]) {
    const text = "\uFEFF" + prefix + "\r\nFirst line";
    const change = imageChange(text, 0, 2, "/example.png");
    assert.equal(change.from, text.indexOf("First line"));
    assert.equal(change.to, change.from);
    assert.equal(change.insert, "![](/example.png)\n\n");
  }
  for (const body of ['{{< figure src="image.png" >}}', '{"a":1} inline', '{broken}', '{"unfinished": {']) {
    assert.equal(bodyStart(body), 0);
  }
});

test("B54 the form follows the document field order and keeps ID read-only", () => {
  assert.deepEqual(fields([]), []);
  assert.deepEqual(fields(hugo).map(f => f.key), ["title", "date", "draft", "tags"]);
  assert.equal(field("date", "hugo").kind, "text");
  assert.equal(field("date").kind, "date");
  assert.deepEqual(fields(["series", "id", "title"]).map(f => f.key), ["series", "title"]);
  assert.ok(field("visibility") && field("protected") && field("series_order"));
  assert.ok(!field("id") && !field("password_hash"));
  assert.ok(!fields(project).some(f => f.key === "series"));
});

test("editing one Hugo key preserves the BOM, CRLF, custom fields, comments and body", () => {
  const original = "\uFEFF---\r\ntitle: 'Hugo'  # title\r\nbookHidden: true\r\ncustom:\r\n  slug: abc\r\ndraft: false\r\n---\r\n본문\r\n---\r\n";
  const named = edit(original, "title", "한 글: #1", "hugo");
  assert.equal(named, original.replace("'Hugo'", '"한 글: #1"'));
  assert.equal(edit(named, "draft", true, "hugo"), named.replace("draft: false", "draft: true"));
  assert.equal(edit(original, "title", "Hugo", "hugo"), original);
});

test("inline and block tags retain the surrounding text and newline style", () => {
  const original = "---\r\ntitle: 가\r\ntags:\r\n  - rust\r\n  - other\r\ncustom: k\r\n---\r\n본문";
  assert.equal(valueOf(header(original), field("tags")), "rust, other");
  assert.equal(edit(original, "tags", "기술,  rust ,"), original.replace('  - rust\r\n  - other', '  - "기술"\r\n  - "rust"'));
  const inline = "---\ntitle: 가\ntags: [rust, tests] # tags\n---\n";
  assert.equal(edit(inline, "tags", ""), inline.replace("[rust, tests]", "[]"));
});

test("empty optional keys are removed without changing innk identity or visibility", () => {
  const original = "---\nid: 6af28ed3-006f-4cc5-99fa-798f3a105424\ntitle: 가\nvisibility: private\nseries: 강좌\nseries_order: 1\n---\n기록";
  assert.equal(edit(original, "series_order", ""), original.replace("series_order: 1\n", ""));
  assert.equal(edit(original, "series_order", "3"), original.replace("order: 1", "order: 3"));
  assert.equal(edit(original, "protected", true), original.replace("\n---\n기록", "\nprotected: true\n---\n기록"));
  for (const invalid of ["0", "-1", "3.5", "4294967296"]) {
    assert.throws(() => edit(original, "series_order", invalid));
  }
});

test("unsupported headers and ambiguous YAML values stay in source editing mode", () => {
  for (const text of ["# Plain", "+++\ntitle='A'\n+++", "---\ntitle: a\ntitle: b\n---", "---\ntitle: [broken\n---", "---\ntitle: a"]) {
    assert.equal(header(text), null);
  }
  for (const block of ["title: |\n  A\n  B", "title: &key A\ncopy: *key", "title:\n  nested: key"]) {
    assert.throws(() => edit("---\n" + block + "\n---\ntext", "title", "replacement"));
  }
  for (const list of ["\n  - a # keep\n  - b", " [a, {title: b}]", " [&label item, *label]"]) {
    assert.throws(() => edit("---\ntitle: a\ntags:" + list + "\n---\n", "tags", "new"));
  }
});

// B39/B43. A valid innk size belongs to the inline image, never to the next visual row.
const { inlineImages, imageMarkdown, imageLength, coverOptions } = await vite.ssrLoadModule("/src/content/inlineImages.ts");
test("preview and editor use the same image ranges without consuming adjoining text", () => {
  const source = '앞 ![A](assets/a.png "제목"){width=50% max-width=300px} 뒤 ![B](b.jpg){width=80}\n다음 줄';
  const [a, b] = inlineImages(source, "attributes");
  assert.deepEqual([a.width, a.maxWidth, b.width], ["50%", "300px", "80px"]);
  assert.equal(source.slice(a.from + a.raw.length, b.from), " 뒤 ");
  assert.equal(source.slice(b.from + b.raw.length), "\n다음 줄");
  assert.equal([...inlineImages(source, "markdown")][0].raw, '![A](assets/a.png "제목")');
  for (const attr of ["width=0", "max-width=101%", "width=20px style=x", "width=4.5%", "width=4294967296", "unknown"]) {
    assert.equal([...inlineImages("![](note.png){" + attr + "}", "attributes")][0].raw, "![](note.png)");
  }
  assert.equal([...inlineImages("![caption\ncontinued](x.jpg)", "attributes")].length, 0);
});

// CMS-19 · B52. Real editor states, including the selection used by Ctrl+F.
const { codeFences, fenceLayout, inCodeFence, previewLine } = await vite.ssrLoadModule("/src/content/codeFences.ts");
test("B52: metadata, shorter runs and mixed delimiters cannot close a code example", () => {
  const lines = ["---", "description: |", "  ```", "---", "before", "````markdown",
    "```js", "~~~", "```", "````more", "````` ", "~~~", "~~~", "``` unfinished", "last"];
  const blocks = codeFences(lines.join("\n"));
  assert.deepEqual(blocks, [
    { start: 5, end: 10, closed: true },
    { start: 11, end: 12, closed: true },
    { start: 13, end: 14, closed: false },
  ]);
  assert.deepEqual([4, 5, 6, 10, 11, 12, 13, 14].map(i => previewLine(blocks, i)),
    [4, 6, 6, 9, 11, 11, 13, 14]);
  assert.deepEqual(codeFences("inline ```js\n  ```a`b\n끝"), []);
});

test("B52: only the primary cursor reveals markers, without changing source or expanding a range", () => {
  const doc = "첫째\n```js\ncode\n```\n중간\n~~~txt\n![예시](x.png)\n~~~\n끝";
  const state = EditorState.create({ doc, extensions: [fenceLayout, EditorState.allowMultipleSelections.of(true)] });
  function markers(state) {
    assert.equal(state.doc.toString(), doc);
    const hidden = [];
    state.field(fenceLayout).decorations.between(0, doc.length, (from, to) => {
      hidden.push(state.sliceDoc(from, to));
    });
    return hidden;
  }
  const both = ["```js", "```", "~~~txt", "~~~"];
  assert.deepEqual(markers(state), both);
  const move = (s, anchor, head = anchor) => s.update({ selection: { anchor, head } }).state;
  const inside = move(state, doc.indexOf("code"));
  assert.deepEqual(markers(inside), both.slice(2));
  assert.equal(inside.field(fenceLayout).folded, state.field(fenceLayout).folded);
  assert.equal(inside.field(fenceLayout), move(inside, doc.indexOf("code") + 1).field(fenceLayout));
  assert.deepEqual(markers(move(inside, 0, doc.length)), both);
  const image = doc.indexOf("![");
  assert.ok(inCodeFence(state, image));
  assert.ok(!inCodeFence(state, doc.indexOf("중간")));
  const match = move(inside, doc.indexOf("~~~txt"), doc.indexOf("~~~txt") + 6);
  assert.deepEqual(markers(match), both.slice(0, 2));
  const multi = EditorSelection.create([EditorSelection.cursor(inside.selection.main.head), EditorSelection.cursor(image)], 1);
  assert.deepEqual(markers(state.update({ selection: multi }).state), both.slice(0, 2));
});

test("B171: half-line gaps stay outside adjacent, empty and incomplete blocks", () => {
  const doc = "도입\n~~~js\nconst n = 1;\n~~~\n~~~\n~~~\n본문\n~~~text\n끝";
  const state = EditorState.create({ doc, extensions: [fenceLayout] });
  const gaps = state.field(fenceLayout).gaps;
  const positions = [];
  gaps.between(0, doc.length, (from, to, deco) => {
    assert.equal(from, to);
    assert.equal(deco.spec.widget.estimatedHeight, 11);
    positions.push([from, deco.spec.side]);
  });
  const line = n => state.doc.line(n);
  assert.deepEqual(positions, [
    [line(2).from, -1], [line(4).to, 1],
    [line(5).from, -1], [line(6).to, 1],
    [line(8).from, -1], [line(9).to, 1],
  ]);
  for (const n of [2, 3, 4, 5, 6, 7, 9]) {
    const moved = state.update({selection:{anchor:line(n).from}}).state;
    assert.equal(moved.field(fenceLayout).gaps, gaps);
    assert.equal(moved.doc.toString(), doc);
  }
  const edited = state.update({changes:{from:line(8).from, to:line(8).to}}).state;
  assert.equal(edited.field(fenceLayout).gaps.size, 4);
});

test("B52: incomplete fences remain visible and closing them updates the layout immediately", () => {
  const doc = "제목\n```\n본문\n``";
  const state = EditorState.create({ doc, extensions: [fenceLayout] });
  assert.equal(state.field(fenceLayout).decorations.size, 0);
  const closed = state.update({ changes: { from: doc.length, insert: "`" } }).state;
  assert.equal(closed.field(fenceLayout).decorations.size, 2);
  const reopened = closed.update({ changes: { from: doc.length, to: doc.length + 1 } }).state;
  assert.equal(reopened.field(fenceLayout).decorations.size, 0);
  assert.equal(reopened.doc.toString(), doc);
});

// B53, CMS-20. Reconstruct from bytes like the Rust receiver, never from JS offsets.
const { encodeChanges } = await vite.ssrLoadModule("/src/content/documentChanges.ts");
function patch(base, edits) {
  const original = Buffer.from(base);
  const parts = [];
  let at = 0;
  for (const [from, to, value] of edits) {
    assert.ok(at <= from && from <= to && to <= original.length);
    parts.push(original.subarray(at, from), Buffer.from(value));
    at = to;
  }
  return Buffer.concat([...parts, original.subarray(at)]).toString();
}

test("B53 distant edits omit 100 KiB between them and keep BOM, CRLF, emoji and mixed lines", () => {
  const large = "a".repeat(102400);
  const base = "\uFEFF가🚀\r\n" + large + "\n끝\r\n";
  const state = EditorState.create({ doc: base });
  const change = state.update({ changes: [
    { from: 2, to: 4, insert: "🚁" },
    { from: state.doc.length - 2, to: state.doc.length - 1, insert: "한글\n추가" },
  ] });
  const { edits, input } = encodeChanges(base, change.changes, change.newDoc.toString());
  assert.equal(input, "\uFEFF가🚁\r\n" + large + "\n한글\r\n추가\r\n");
  assert.equal(patch(base, edits), input);
  assert.equal(edits.length, 2);
  assert.deepEqual(edits[0], [6, 10, "🚁"]);
  assert.ok(Buffer.byteLength(JSON.stringify(edits)) < 90);
});

test("B53 typing in flight can follow success or be composed back on failure", () => {
  const base = "start\r\n원본\r\nlast";
  const state = EditorState.create({ doc: base });
  const sent = state.update({ changes: { from: 6, to: 8, insert: "중간\n💡" } });
  const pending = sent.state.update({ changes: [{ from: 0, to: 5 }, { from: sent.newDoc.length, insert: "!" }] });
  const a = encodeChanges(base, sent.changes, sent.newDoc.toString());
  const b = encodeChanges(a.input, pending.changes, pending.newDoc.toString());
  const retry = encodeChanges(base, sent.changes.compose(pending.changes), pending.newDoc.toString());
  assert.equal(b.input, "\r\n중간\r\n💡\r\nlast!");
  assert.equal(patch(patch(base, a.edits), b.edits), b.input);
  assert.equal(patch(base, retry.edits), b.input);
  const undo = sent.changes.compose(sent.changes.invert(state.doc));
  assert.deepEqual(encodeChanges(base, undo, state.doc.toString()), { edits: [], input: base });
  assert.throws(() => encodeChanges(base, sent.changes, "unrelated"));
});

test("B53 generated replacements and UTF-16 boundaries stay valid", () => {
  const base = "🚀" + "한글".repeat(20000);
  const state = EditorState.create({ doc: base });
  for (const changes of [
    { from: 1, to: 2, insert: "🚁"[1] },
    { from: 0, to: base.length, insert: base.replace("🚀", "🚁") },
    { from: base.length, insert: "\n" },
    { from: 2, to: base.length },
  ]) {
    const t = state.update({ changes });
    const result = encodeChanges(base, t.changes, t.newDoc.toString());
    assert.equal(patch(base, result.edits), t.newDoc.toString());
    assert.ok(Buffer.byteLength(JSON.stringify(result.edits)) < 35);
  }
});

// B59. The editor must modify exactly one usage of a file and keep other Markdown literal.
test("B59 edits preserve original URL escapes, query, title and adjacent text", () => {
  const raw = String.raw`![a \] b](<folder/x (y).png?v=2#center-w60>  'old title')`;
  const text = "왼쪽 " + raw + " 오른쪽 " + raw;
  const images = inlineImages(text, "fragment");
  assert.equal(images.length, 2);
  const item = images[1];
  assert.equal(item.src, "folder/x (y).png?v=2");
  assert.equal(item.alt, "a ] b");
  assert.equal(item.title, "old title");
  assert.equal(item.maxWidth, "60%");
  assert.equal(imageMarkdown(item, item), raw);
  const next = { ...item, alt: "다시 [둘]\\", title: 'A "quote" & \\', width: "75%", maxWidth: "480px", align: "right" };
  const changed = imageMarkdown(item, next);
  assert.equal(changed, String.raw`![다시 \[둘\]\\](<folder/x (y).png?v=2#right-size75-w480px> "A \"quote\" & \\")`);
  assert.equal(text.slice(0, item.from), "왼쪽 " + raw + " 오른쪽 ");
  const [updated] = inlineImages(changed, "fragment");
  for (const key of ["alt", "title", "width", "maxWidth", "align"]) assert.equal(updated[key], next[key]);
  assert.equal(imageMarkdown(item, item, "/new.png"), raw.replace("folder/x (y).png?v=2", "/new.png"));
  assert.equal(imageMarkdown(item, {alt: "", title: ""}), "![](<folder/x (y).png?v=2>)");
});

test("B59 preserves unsupported layout and distinguishes code, metadata and plain Markdown", () => {
  for (const fragment of ["#icon", "#center-w101", "#center-size0", "#left-size9999999999px", "#right-size1px-w0"]) {
    const [img] = inlineImages("![a](foo(x).png" + fragment + ")", "fragment");
    assert.equal(img.layout, undefined);
    assert.equal(imageMarkdown(img, {...img, alt: "b"}), "![b](foo(x).png" + fragment + ")");
  }
  for (const syntax of ["fragment", "attributes", "markdown"]) {
    const [image, ...other] = inlineImages("`![eg](x)` ![alt](photo) ![ref][id]\n\n~~~md\n![](x)\n~~~\n", syntax);
    assert.equal(image.raw, "![alt](photo)");
    assert.equal(other.length, 0);
  }
  const [plain] = inlineImages("![a](b#center-w60){width=50%}", "markdown");
  assert.equal(plain.layout, undefined);
  assert.equal(imageMarkdown(plain, {...plain, title:"메모", width:"100%"}), '![a](b#center-w60 "메모")');
  const [attr] = inlineImages("![a](b){width=25 max-width=44% align=left}", "attributes");
  assert.equal(imageMarkdown(attr, {...attr, title:"test"}), '![a](b "test"){width=25 max-width=44% align=left}');
  assert.equal(imageMarkdown(attr, {...attr, align:"right"}), "![a](b){width=25px max-width=44% align=right}");
  assert.equal(imageMarkdown(attr, {alt:"a",title:""}), "![a](b)");
  assert.equal(imageLength("100%"), "100%");
  assert.equal(imageLength("101%"), undefined);
  assert.equal(imageLength("150.5px"), undefined);
});

// B60. Use actual CodeMirror states, including nested Markdown and a not-yet-closed fence.
const { characters, searchCharacters, rememberCharacter, toggleFavorite, characterList, characterHistory, initialCharacterCategory } =
  await vite.ssrLoadModule("/src/content/characters.ts");
const { shortcodeAt, characterCompletions, characterPreview, previewCharacter, insertCharacter } =
  await vite.ssrLoadModule("/src/content/characterCompletion.ts");
const { history, undoDepth } = await import("@codemirror/commands");
const { markdown } = await import("@codemirror/lang-markdown");

test("B60 palette searches names, aliases, literal values and keeps local ordered lists", () => {
  assert.equal(new Set(characters.map(item => item.code)).size, characters.length);
  const [rocket] = searchCharacters("로켓");
  assert.equal(rocket.value, "🚀");
  for (const query of ["ROCKET", ":rocket:", "배포", "🚀", "개발 로켓"]) assert.equal(searchCharacters(query)[0], rocket);
  assert.equal(searchCharacters("tree_last")[0].value, "└─");
  assert.equal(searchCharacters("수학 무한대")[0].value, "∞");
  assert.equal(searchCharacters("화살표 오른쪽")[0].value, "→");
  assert.deepEqual(searchCharacters("nothing 1234"), []);
  toggleFavorite(rocket);
  for (const item of characters.slice(0, 40)) rememberCharacter(item);
  rememberCharacter(rocket);
  rememberCharacter(rocket);
  const history = characterHistory();
  assert.equal(history.recent.length, 24);
  assert.equal(new Set(history.recent).size, 24);
  assert.equal(characterList("최근", "", history)[0], rocket);
  assert.deepEqual(characterList("즐겨찾기", "", history), [rocket]);
  assert.deepEqual(toggleFavorite(rocket).favorites, []);
});

test("B66 starts on favorites, then recent, then all", () => {
  for (const [favorites, recent, first] of [
    [[], [], "전체"], [[], ["rocket"], "최근"], [["bug"], [], "즐겨찾기"], [["bulb"], ["rocket"], "즐겨찾기"],
  ]) {
    assert.equal(initialCharacterCategory({ favorites, recent }), first);
  }
});

test("B66 candidates match every insertion range without changing text, selection, history or recents", () => {
  const doc = "ab\n다시\nend";
  const selection = EditorSelection.create([EditorSelection.cursor(1), EditorSelection.range(6, 3)], 1);
  const original = characterHistory();
  const view = {
    state: EditorState.create({ doc, selection, extensions: [
      EditorState.allowMultipleSelections.of(true), history(), characterPreview,
    ] }),
    dispatch(spec) { this.state = this.state.update(spec).state; },
  };
  for (const value of ["⚠️", "└─", null, "🚀"]) {
    view.dispatch({ effects: previewCharacter.of(value) });
    const drawn = [];
    view.state.field(characterPreview).between(0, doc.length, (from, to, item) => {
      drawn.push([from, to, item.spec.widget.value, item.spec.widget.main]);
    });
    assert.deepEqual(drawn, value ? [[1, 1, value, false], [3, 6, value, true]] : []);
    assert.equal(view.state.doc.toString(), doc);
    assert.ok(selection.eq(view.state.selection));
    assert.equal(undoDepth(view.state), 0);
    assert.equal(characterHistory(), original);
  }
  insertCharacter(view, searchCharacters("rocket")[0]);
  assert.equal(view.state.doc.toString(), "a🚀b\n🚀end");
  assert.equal(view.state.field(characterPreview).size, 0);
  assert.equal(undoDepth(view.state), 1);
  assert.equal(characterHistory().recent[0], "rocket");
});

test("B60 completion excludes front matter, code and URL-like text", () => {
  function stateFor(doc) {
    const pos = doc.indexOf(":rocket") + 7;
    return EditorState.create({ doc, selection:{ anchor: pos }, extensions:[markdown(), fenceLayout] });
  }
  for (const doc of [
    "---\ntitle: :rocket\n---\n", "+++\nname=' :rocket'\n+++\n", '{"name":" :rocket"}\n',
    "```js\n:rocket\n```", "~~~\n:rocket", "    :rocket", "` :rocket `", "`` :rocket",
    "`multiline\n:rocket `", "abc:rocket", "https://test/:rocket", "\\:rocket", "12:rocket",
    "![ :rocket](pic.png)", '[link](https://example.org/ " :rocket")',
  ]) {
    const state = stateFor(doc);
    assert.equal(shortcodeAt(state, state.selection.main.head), undefined, doc);
    assert.equal(characterCompletions({ state, pos:state.selection.main.head }), null, doc);
  }
  for (const doc of [":rocket", "출발 :rocket", "`test` :rocket", "~~~\n:code\n~~~\n:rocket", "문장 (:rocket)"]) {
    const state = stateFor(doc);
    const pos = state.selection.main.head;
    assert.deepEqual(shortcodeAt(state, pos), { from:pos - 7, query:"rocket" });
    assert.equal(characterCompletions({ state, pos }).options[0].label, "🚀  :rocket:");
  }
});

const { minimapLayout, thumbTop, scrollAt } = await vite.ssrLoadModule("/src/content/minimap.ts");

test("B61 map tracks both endpoints and drag grip through a short, long or enormous document", () => {
  for (const height of [300, 760, 1400]) {
    for (const total of [height + 1, height * 3, 10000, 500000]) {
      const map = minimapLayout(100, height, 650, total, height);
      assert.equal(map.max, total - height);
      assert.ok(map.length <= height && map.thumb >= 22 && map.thumb < map.length);
      assert.equal(thumbTop(map, 0), 0);
      assert.equal(thumbTop(map, total), map.travel);
      assert.equal(scrollAt(map, -100), 0);
      assert.equal(scrollAt(map, height), total - height);
      for (const fraction of [.001, .2, .5, .99]) {
        const top = thumbTop(map, map.max * fraction);
        assert.ok(Math.abs(scrollAt(map, top) - map.max * fraction) < .001);
      }
    }
  }
});

test("B61 a small or hidden pane never creates a bogus scroll range", () => {
  for (const [w, h, total, page] of [[96, 700, 700, 700], [0, 0, 0, 0], [96, 400, 120, 400]]) {
    const map = minimapLayout(w, h, 760, total, page);
    assert.equal(map.max, 0);
    assert.equal(map.travel, 0);
    assert.equal(scrollAt(map, 200), 0);
    assert.equal(thumbTop(map, 1), 0);
    assert.ok(map.length <= h);
  }
});

test("B69/B80 change directly between all three visibility values and preserve other bytes", () => {
  for (const start of ["private", "draft", "public"]) {
    const text = "\uFEFF---\r\nid: abc\r\nvisibility: " + start + " # keep\r\nprotected: true\r\n---\r\nvisibility: public\r\n";
    for (const next of ["private", "draft", "public"]) {
      const result = togglePublication(text, next);
      assert.equal(publication(result), next);
      assert.equal(result, next === start ? text : text.replace(start + " #", '"' + next + '" #'));
    }
    assert.throws(() => togglePublication(text, "invalid"));
  }
  const missing = "---\ntitle: A\n---\nBody\n";
  assert.equal(publication(missing), "draft");
  assert.equal(publication(togglePublication(missing, "private")), "private");
  for (const field of ["visibility: invalid\n", "visibility: null\n"]) {
    assert.throws(() => togglePublication("---\ntitle: A\n" + field + "---\nbody\n", "public"));
  }
});

// B79. The live test checks the password itself. Here we check the exact source edits.
const postHash = "$argon2id$v=19$m=19456,t=2,p=1$MTIzNDU2Nzg5MGFiY2RlZg$MDEyMzQ1Njc4OUFCQ0RFRg";

test("B79 lock and unlock preserve the visibility, BOM, CRLF, comments, ID and body", () => {
  for (const field of ["", "visibility: draft\r\n", "visibility: private # keep\r\n", "visibility: public\r\n"]) {
    const before = "\uFEFF---\r\nid: abc\r\n" + field + "title: A\r\n---\r\nprotected: false\r\n";
    assert.equal(protection(header(before)), "open");
    const shared = setProtection(before, "shared");
    assert.equal(shared, before.replace("A\r\n", "A\r\nprotected: true\r\n"));
    assert.equal(protection(header(shared)), "shared");
    const open = setProtection(shared, "open");
    assert.equal(open, shared.replace("protected: true", "protected: false"));
    assert.equal(protection(header(open)), "open");
    const single = setProtection(before, { hash: postHash });
    assert.equal(protection(header(single)), "individual");
    assert.equal(publication(single), publication(before));
    assert.equal(setProtection(single, "open"), before);
  }
});

test("B79 individual passwords take precedence and unlocking clears both settings", () => {
  const text = "---\nvisibility: private\nprotected: true # keep\n---\nBody\n";
  const both = setProtection(text, { hash: postHash });
  assert.equal(protection(header(both)), "individual");
  const updatedHash = postHash.replace("MTI", "MTM");
  const updated = setProtection(both, { hash: updatedHash });
  assert.equal(updated, both.replace(postHash, updatedHash));
  assert.equal(setProtection(updated, "open"), text.replace("true #", "false #"));
  assert.equal(setProtection(updated, "shared"), text);
  assert.equal(protection(header(togglePublication(updated, "public"))), "individual");
});

test("B79 malformed or ambiguous metadata cannot be silently unlocked", () => {
  for (const fields of ["protected: yes", "protected: true\nprotected: false", "password_hash: []",
      "password_hash: null", "password_hash: $argon2id$bad", "password_hash: unknown\nprotected: true"]) {
    const text = "---\n" + fields + "\n---\nBody\n";
    assert.equal(protection(header(text)), null);
    assert.throws(() => setProtection(text, "open"));
    assert.throws(() => setProtection(text, { hash: postHash }));
  }
  assert.throws(() => setProtection("No header", "shared"));
  assert.throws(() => setProtection("---\ntitle: A\n---\n", { hash: "plain" }));
  assert.equal(setProtection("---\ntitle: A\npassword_hash: " + postHash + " # note\n---\n", "open"),
    "---\ntitle: A\n# note\n---\n");
});

// B95. Opening a different document creates a fresh cache boundary.
const { previewCache } = await vite.ssrLoadModule("/src/content/previewCache.ts");

test("B95 shares pending reads, returns synchronous hits, and ignores old replies", async () => {
  const waits = [];
  const cache = previewCache(() => new Promise(resolve => waits.push(resolve)));
  const get = () => cache.source("a.md", "img.png");
  const old = get();
  assert.equal(get(), old);
  cache.clear();
  const fresh = get();
  waits[0]("old");
  assert.equal(await old, "old");
  assert.equal(get(), fresh);
  waits[1]("new");
  assert.equal(await fresh, "new");
  assert.equal(get(), "new");
  assert.equal(waits.length, 2);
});

test("B95 retries failures and bounds cache by encoded length and entry count", async () => {
  let reads = 0;
  const cache = previewCache(async (_, key) => {
    if (++reads === 1) throw Error("missing");
    return key;
  }, 4, 2);
  const get = key => cache.source("a.md", key);
  await assert.rejects(get("a"), /missing/);
  await get("a");
  await get("b");
  assert.equal(get("a"), "a");
  await get("c");
  assert.equal(get("a"), "a");
  assert.ok(get("b") instanceof Promise);
  await get("b");
  await get("dddd");
  assert.ok(get("a") instanceof Promise);
  await get("a");
  await get("large");
  assert.ok(get("large") instanceof Promise);
  assert.equal(get("a"), "a");
  assert.ok(cache.source("other.md", "a") instanceof Promise);
});

// B161, B162. Folder settings have a separate schema and default visibility.
test("innk folder settings preserve aliases, comments, CRLF and notes", async () => {
  const form = await vite.ssrLoadModule("/src/workspace/folderProperties.ts");
  const fields = ["title", "description", "weight", "visibility"];
  const newFolder = form.folderSource({ fields });
  const folderValues = text => form.folderValues(text, fields);
  const saveFolderValues = (text, values) => form.saveFolderValues(text, values, fields);
  const { folderScope } = form;
  const source = "\uFEFF---\r\n# Name\r\ntitle: OS\r\naliases: [Old/Section]\r\nweight: 2 # earlier\r\n---\r\nNotes\r\n";
  const values = folderValues(source);
  assert.deepEqual(values, { title: "OS", description: "", visibility: "public", weight: 2 });
  const changed = saveFolderValues(source, { ...values, weight: -2, description: "커널과 장치", visibility: "private" });
  assert.equal(changed, source.replace("2 #", "-2 #").replace("---\r\nNotes", 'visibility: "private"\r\ndescription: "커널과 장치"\r\n---\r\nNotes'));
  assert.equal(folderValues(changed).visibility, "private");
  assert.equal(folderScope("private", "public"),"private");
  assert.equal(folderScope("draft", "private"),"draft");
  assert.equal(folderScope("public", "draft"),"draft");
  const fresh=saveFolderValues(newFolder,{ ...folderValues(newFolder), title: "개발 / Rust", weight: 0 });
  assert.deepEqual(folderValues(fresh), { title: "개발 / Rust", description: "", visibility: "public", weight: 0 });
  assert.equal(saveFolderValues(fresh, folderValues(newFolder)), newFolder);
  assert.throws(() => saveFolderValues(newFolder, { ...values, weight: 2147483648 }));
  assert.throws(() => folderValues("---\nvisibility: privat\n---\n"));
});

test("B189 folder forms use declared fields and preserve page metadata and body", async () => {
  const { folderSource, folderValues, saveFolderValues } = await vite.ssrLoadModule("/src/workspace/folderProperties.ts");
  const fields = ["title", "description", "weight", "draft"];
  const original = "\ufeff---\r\ntitle: Original\r\ncustom: [a,b]\r\nweight: 1 # order\r\nvisibility: custom\r\ndraft: false\r\n---\r\n# Keep body\r\n";
  const values = folderValues(original, fields);
  assert.equal(values.draft, false);
  assert.equal(values.visibility, "public");
  const changed = saveFolderValues(original, {...values, visibility:"private", draft:true, weight:-2}, fields);
  assert.equal(changed, original.replace("1 #", "-2 #").replace("draft: false", "draft: true"));
  const body = "\ufeff# Just body\r\n---\r\nText";
  const fresh = folderSource({ fields, text: body });
  assert.ok(fresh.startsWith("\ufeff---\r\n"));
  assert.ok(fresh.endsWith(body.slice(1)));
  assert.doesNotMatch(fresh, /visibility:|id:/);
  const policy = "---\ntitle: Saved\nweight: 3\nvisibility: private\n---\n";
  assert.equal(saveFolderValues(policy, {...values, weight:-9, visibility:"draft", draft:true}, ["visibility"]),
    policy.replace("private", '"draft"'));
  for (const text of ["+++\ntitle='ok'\n+++\nBody", '{"title":"Example"}\nBody', "---\ntitle: missing"]) {
    assert.equal(folderSource({fields, text}), text);
    assert.throws(() => folderValues(text, fields), /원문/);
  }
  assert.throws(() => folderValues("---\ndraft: perhaps\n---",fields),/true/);
});

test("B166. A pin is a portable boolean and defaults never change the source", () => {
  const text = "---\r\ntitle: Demo\r\nvisibility: public\r\n---\r\n본문\r\n";
  const pin = field("pinned");
  assert.equal(valueOf(header(text), pin), false);
  assert.equal(edit(text, "pinned", false), text);
  assert.equal(edit(text, "title", "Next"), text.replace("Demo", '"Next"'));
  const fixed = edit(text, "pinned", true);
  assert.equal(fixed, text.replace("public\r\n", "public\r\npinned: true\r\n"));
  assert.equal(edit(fixed, "pinned", false), fixed.replace("pinned: true", "pinned: false"));
  assert.ok(!fields(hugo).some(f => f.key === "pinned" || f.key === "cover_image"));
});

test("B165. Cover choices are inline attachments in body order, independent of the post filename", () => {
  const body = [
    "![one](demo.assets/first.gif){width=20%}",
    "![two](./demo.assets/sub/%ED%95%9C%20%EA%B8%80.png)",
    "![duplicate](demo.assets/first.gif)",
    "![](other.assets/invalid.png)", "![](demo.assets/%2e%2e/outside.png)",
    "![](demo.assets/bad%xx.gif)", "![](https://example.net/image.png)",
    "```", "![](demo.assets/code.png)", "```",
  ].join("\n\n");
  const choices = coverOptions(body, "projects/demo.md");
  assert.deepEqual([...choices.keys()], ["first.gif", "sub/한 글.png"]);
  assert.deepEqual(coverOptions(body.replaceAll("demo.assets/", "new.assets/"), "projects/sub/new.md"), choices);
  assert.deepEqual([...coverOptions("![](one.GIF)\n![](images/two.webp)\n![](other/skip.png)", "projects/a/index.md").keys()], ["one.GIF", "images/two.webp"]);
  const text = "---\ntitle: Test\n---\n" + body;
  const selected = edit(text, "cover_image", "sub/한 글.png");
  assert.equal(valueOf(header(selected), field("cover_image")), "sub/한 글.png");
  assert.equal(edit(selected, "cover_image", ""), text);
});
