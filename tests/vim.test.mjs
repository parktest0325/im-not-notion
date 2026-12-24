// B173–B175. Load the real Svelte stores and shortcut resolver without a WebView.
import { after, test } from "node:test";
import assert from "node:assert/strict";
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
  for (const key of ["a", "c", "v", "x", "s", "z", "Shift+z", "f", "h", "u", "b", "i", ".", "o", "w", "Shift+t"])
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
