// B43, CMS-06/08. Load the webview's TypeScript without starting a listener.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "vite";

const vite = await createServer({
  configFile: false,
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
  optimizeDeps: { noDiscovery: true },
  appType: "custom",
});
after(() => vite.close());
const { fields, header, updateField, valueOf, bodyStart, imageChange } = await vite.ssrLoadModule("/src/workspace/frontmatter.ts");
const field = (key, profile = "innk") => fields(profile, "blog/note.md").find(item => item.key === key);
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

test("only the selected profile's properties are editable", () => {
  assert.deepEqual(fields("markdown", "post.md"), []);
  assert.deepEqual(fields("hugo", "post.md").map(f => f.key), ["title", "date", "draft", "tags"]);
  assert.ok(field("visibility") && field("protected") && field("series_order"));
  assert.ok(!field("id") && !field("password_hash"));
  assert.ok(!fields("innk", "projects/tool.md").some(f => f.key === "series"));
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
const { inlineImages } = await vite.ssrLoadModule("/src/content/inlineImages.ts");
test("preview and editor use the same image ranges without consuming adjoining text", () => {
  const source = '앞 ![A](assets/a.png "제목"){width=50% max-width=300px} 뒤 ![B](b.jpg){width=80}\n다음 줄';
  const [a, b] = inlineImages(source, true);
  assert.deepEqual([a.width, a.maxWidth, b.width], ["50%", "300px", "80px"]);
  assert.equal(source.slice(a.from + a.raw.length, b.from), " 뒤 ");
  assert.equal(source.slice(b.from + b.raw.length), "\n다음 줄");
  assert.equal([...inlineImages(source, false)][0].raw, '![A](assets/a.png "제목")');
  for (const attr of ["width=0", "max-width=101%", "width=20px style=x", "width=4.5%", "width=4294967296", "unknown"]) {
    assert.equal([...inlineImages("![](note.png){" + attr + "}", true)][0].raw, "![](note.png)");
  }
  assert.equal([...inlineImages("![caption\ncontinued](x.jpg)", true)].length, 0);
});
