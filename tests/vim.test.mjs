// B173–B175, B178. Load the real Svelte stores and shortcut resolver without a WebView.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { Text, ChangeSet } from "@codemirror/state";
import { createServer } from "vite";
import { get } from "svelte/store";

const vite = await createServer({
  configFile: false,
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
  optimizeDeps: { noDiscovery: true },
  appType: "custom",
});
after(() => vite.close());
const settings = await vite.ssrLoadModule("/src/content/vimSettings.ts");
const shortcuts = await vite.ssrLoadModule("/src/shortcut.ts");
const { motionRange, readRange, yankSource, lineHighlight } = await vite.ssrLoadModule("/src/content/vimReadSelection.ts");
const { displayColumn, indexAtColumn, yankBlock, blockPut, blockEdit } = await vite.ssrLoadModule("/src/content/vimBlock.ts");

test("B173 Vim is lazy and opt-in even if local settings are invalid", () => {
  assert.equal(settings.vimRuntime, undefined);
  assert.equal(get(settings.vimEnabled), false);
  for (const raw of [null, "broken", "null", "[]", '{"enabled":"true","keys":null}']) {
    assert.deepEqual(settings.readSettings(raw), {enabled: false, keys: {}});
  }
  const raw = JSON.stringify({enabled: true, keys: {
    "Ctrl+w": "inn", "Ctrl+f": "vim", "Alt+e": "other", "Shift+a": "vim",
    "Ctrl+ctrl+w": "inn", "Ctrl+Shift+process": "vim", i: "inn", constructor: "inn",
  }});
  assert.deepEqual(settings.readSettings(raw), {enabled: true, keys: {"Ctrl+w": "inn", "Ctrl+f": "vim"}});
});

test("B173 IME key fallback is limited to unmodified command keys before composition", () => {
  const key = {key:"Process", code:"KeyI"};
  assert.equal(settings.imeCommand(key), "i");
  assert.equal(settings.imeCommand({...key, shiftKey:true}), "I");
  assert.equal(settings.imeCommand({...key, code:"Semicolon", shiftKey:true}), ":");
  for (const event of [{altKey:true}, {metaKey:true}, {ctrlKey:true}, {isComposing:true}, {key:"a"}, {code:"Space"}])
    assert.equal(settings.imeCommand({...key, ...event}), undefined);
});

test("B174 recording accepts only normalized modified keys, never IME or lone modifiers", () => {
  for (const id of ["Ctrl+w", "Meta+Shift+t", "Ctrl+Shift+Alt+f4", "Shift+Alt+a", "Alt+space", "Ctrl++"])
    assert.equal(settings.validChord(id), true, id);
  for (const id of ["", "f", "Shift+f", "Ctrl+", "Ctrl+ctrl+w", "Ctrl+Shift", "Alt+AltGraph",
    "Ctrl+Meta+Control", "Ctrl+Unidentified", "Ctrl+Dead", "Ctrl+a b", "Meta+" + "a".repeat(72)])
    assert.equal(settings.validChord(id), false, id);
  const id = shortcuts.eventToString({key:"W", ctrlKey:true, shiftKey:true});
  assert.equal(id, "Ctrl+Shift+w");
  assert.equal(settings.keyLabel(id), "Ctrl+Shift+W");
});

test("B174 INN owns its current editor, workspace and plugin keys by default", () => {
  shortcuts.buildShortcutMap({}, [{ id:"plugin:deploy", shortcut:"Ctrl+O" }]);
  const bindings = get(shortcuts.resolvedMap);
  for (const key of ["a", "c", "x", "s", "z", "Shift+z", "f", "h", "u", "b", "i", ".", "o", "w", "Shift+t"])
    assert.equal(settings.defaultOwner("Ctrl+" + key, bindings), "inn", key);
  for (const key of ["q", "r", "p", "n", "["])
    assert.equal(settings.defaultOwner("Ctrl+" + key, bindings), "vim", key);
  const rows = settings.keyChoices(bindings, {"Ctrl+f": "vim"}, "Ctrl+Shift+k", false);
  assert.equal(new Set(rows.map(r => r.id)).size, rows.length);
  assert.equal(rows.find(r => r.id === "Ctrl+f").owner, "vim");
  assert.equal(rows.find(r => r.id === "Ctrl+w").inn, "현재 탭 닫기");
  assert.equal(rows.find(r => r.id === "Ctrl+o").inn, "deploy");
  assert.equal(rows.some(r => r.id.startsWith("Meta+")), false);
  assert.equal(settings.keyChoices(bindings, {}, "", true).find(r => r.id === "Meta+w").owner, "inn");
  assert.equal(settings.vimRuntime, undefined);
});

test("B178 Ctrl+V defaults to block selection except in insert mode or when bound", () => {
  assert.equal(settings.defaultOwner("Ctrl+v", new Map()), "vim");
  assert.equal(settings.defaultOwner("Ctrl+v", new Map(), true), "inn");
  assert.equal(settings.defaultOwner("Ctrl+v", new Map([["Ctrl+v", "plugin:custom"]])), "inn");
  assert.equal(settings.defaultOwner("Meta+v", new Map()), "inn");
  assert.equal(settings.imeCommand({key: "v", shiftKey: true}), "V");
  assert.equal(settings.imeCommand({key:"Process", code:"KeyV", shiftKey:true}), "V");
  assert.equal(settings.imeCommand({key: "v", shiftKey: true, isComposing: true}), undefined);
  assert.ok(settings.controlV({ctrlKey:true, key:"Process", code:"KeyV"}));
  assert.ok(!settings.controlV({ctrlKey:true, key:"v", shiftKey:true}));
  assert.ok(!settings.controlV({ctrlKey:true, key:"v", altKey:true}));
});

test("B178 linewise yanks include both endpoints, blank lines and the last row without EOL", () => {
  const doc = Text.of(["a", "b", "", "c", "d", ""]);
  const cell = n => ({ row: n - 1, from: doc.line(n).from, to: doc.line(n).to, index: 0 });
  assert.equal(yankSource(doc, motionRange(doc, cell(2), cell(5), "ArrowDown")), "b\n\nc\nd\n");
  assert.equal(yankSource(doc, motionRange(doc, cell(5), cell(2), "k")), "b\n\nc\nd\n");
  assert.equal(yankSource(doc, readRange(doc, cell(5), cell(6), true)), "d\n\n");
  assert.equal(yankSource(doc, readRange(doc, cell(6), cell(6), true)), "\n");
  assert.equal(motionRange(doc, cell(6), cell(6), "ArrowDown"), undefined);
});

test("B178 moving either end of a large visual-line range changes only the affected rows", () => {
  let writes = 0;
  const rows = Array.from({length: 5000}, () => ({ dataset: new Proxy({}, {
    set(target, key, value) { writes++; target[key] = value; return true; },
    deleteProperty(target, key) { writes++; delete target[key]; return true; },
  }) }));
  const show = lineHighlight(rows);
  show(10, 4980);
  writes = 0;
  show(9, 4979);
  assert.equal(writes, 2);
  show(8, 8);
  assert.deepEqual(rows.flatMap((row, i) => row.dataset.vimSelected === "" ? [i] : []), [8]);
  show();
  assert.ok(rows.every(row => !Object.hasOwn(row.dataset, "vimSelected")));
});

test("B178 block yanks use display cells, including tabs, Hangul and composed emoji", () => {
  const doc = Text.of(["xabc", "\thi", "한글", "A👨‍👩‍👧‍👦B", "x"]);
  const read = n => ({source: doc.line(n + 1), text: doc.line(n + 1).text, raw: index => index});
  assert.equal(displayColumn(doc.line(4).text), 4);
  assert.equal(indexAtColumn("한글", 2), 1);
  const register = yankBlock({first: 0, last: 4, left: 1, right: 3}, read);
  assert.deepEqual(register, { text: "ab\n  \n  \n👨‍👩‍👧‍👦\n", width: 2, linewise: false, blockwise: true });
});

test("B178 repeated block puts extend horizontally and append missing rows in a single change set", () => {
  const doc = Text.of(["ABC", "D", "efg"]);
  const read = n => ({source: doc.line(n + 1), text: doc.line(n + 1).text, raw: index => index});
  const register = {text: "ab\nc\nde\nfg", width: 2, linewise: false, blockwise: true};
  const plan = blockPut(read, 3, 0, 2, register, 2, true);
  const change = ChangeSet.of(plan.changes, doc.length);
  const result = change.apply(doc);
  assert.equal(result.toString(), "ABababC\nD c c\nefdedeg\n  fgfg");
  assert.ok(change.invert(doc).apply(result).eq(doc));
});

test("B178 blank columns, insert cursors and actual Markdown tokens have different source lengths", () => {
  const token = "![사진](pic.png){width=72}";
  const doc = Text.of(["012345", "x", "xy", "", "xy" + token + "345"]);
  const read = n => {
    const source = doc.line(n + 1);
    return {source, text: source.text.replace(token, "\ufffc"), raw: at =>
      n === 4 && at > 2 ? at + token.length - 1 : at};
  };
  const area = {first:0, last:4, left:2, right:5};
  const cut = blockEdit(area, read, "c");
  assert.equal(cut.deleted.text, "234\n   \n\n   \n" + token + "34");
  const after = ChangeSet.of(cut.changes, doc.length).apply(doc);
  assert.equal(after.toString(), "015\nx\nxy\n\nxy5");
  assert.deepEqual(cut.insertAt, [2, after.line(3).to, after.line(5).from + 2]);
  const append = blockEdit(area, read, "A");
  const padded = ChangeSet.of(append.changes, doc.length).apply(doc);
  assert.equal(padded.toString(), "012345\nx    \nxy   \n     \nxy" + token + "345");
  assert.equal(append.insertAt[4], padded.line(5).to - 1);
});

test("B175 close-tab respects platform keys, repeats, composition and remapping", () => {
  shortcuts.buildShortcutMap({}, []);
  let calls = 0;
  shortcuts.registerAction("close-tab", () => ++calls);
  function send(extra = {}) {
    const event = {
      key: "w", ctrlKey: true, target: {tagName: "DIV", isContentEditable: true},
      preventDefault() { this.defaultPrevented = true; }, ...extra,
    };
    shortcuts.handleShortcutEvent(event, () => assert.fail("unexpected find"));
    return !!event.defaultPrevented;
  }
  try {
    assert.ok(send());
    assert.ok(send({ctrlKey:false, metaKey:true}));
    assert.ok(send({repeat:true}));
    assert.ok(send({isComposing:true}));
    assert.equal(calls, 2);
    shortcuts.isRecordingShortcut.set(true);
    assert.ok(!send());
    shortcuts.isRecordingShortcut.set(false);
    shortcuts.buildShortcutMap({"close-tab":["Ctrl+K"]}, []);
    const bindings = get(shortcuts.resolvedMap);
    assert.equal(settings.defaultOwner("Ctrl+w", bindings), "vim");
    assert.equal(settings.defaultOwner("Ctrl+k", bindings), "inn");
    assert.ok(!send());
    assert.ok(send({key:"k"}));
    assert.equal(calls, 3);
  } finally {
    shortcuts.isRecordingShortcut.set(false);
    shortcuts.unregisterAction("close-tab");
    shortcuts.buildShortcutMap({}, []);
  }
});
