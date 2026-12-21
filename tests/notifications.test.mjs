// B151. Use the editor's module directly. These tests never open an external connection.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "vite";

const vite = await createServer({
  configFile: false, appType: "custom", optimizeDeps: { noDiscovery: true },
  server: { middlewareMode: true, watch: null, hmr: false, ws: false },
});
after(() => vite.close());
const { draft, preset, preview, validate } = await vite.ssrLoadModule("/src/notifications/model.ts");
const report = {
  defaults: { message: "{{event}} · {{access}}", body: '{"text":"{{message}}"}', limit: 8 },
};
const sample = {
  title: 'A"\n{{site}} & <x>', event: "보호 글 열람", event_key: "protected_read",
  site: "https://example.org/", access: "비밀번호", time: "2026-12-21T12:34:00Z", post_id: "123",
};

test("B151. A new channel is off and never reveals the title implicitly", () => {
  for (const kind of ["telegram", "webhook"]) {
    const input = draft(report, kind);
    assert.equal(input.enabled, false);
    assert.equal(input.include_title, false);
    assert.deepEqual(input.events, ["protected_read"]);
    input.message += " {{title}}";
    if (kind === "webhook") input.target.body = '{"subject":"{{title}}","message":"{{message}}"}';
    const result = preview(input, sample);
    assert.equal(result.text, "보호 글 열람 · 비밀번호");
    if (kind === "webhook") assert.deepEqual(JSON.parse(result.json), {subject:"", message:result.text});
  }
});

test("B151. JSON escapes values once while preserving nested objects, flags and numbers", () => {
  const input = draft(report, "webhook");
  input.include_title = true;
  input.message = "{{ event }}\n{{title}}";
  input.target.body = '{"data":[{"label":"{{message}}","id":"{{post_id}}"},2,false,null],"when":"{{time}}"}';
  const result = preview(input, sample);
  assert.equal(result.text, sample.event + "\n" + sample.title);
  assert.deepEqual(JSON.parse(result.json), {
    data: [{label:result.text, id:"123"}, 2, false, null], when:sample.time,
  });
});

test("B151. Unknown variables, recursion, invalid JSON and oversized payloads stop preview", () => {
  const input = draft(report, "webhook");
  for (const text of ["{{message}}", "{{unknown}}", "{{constructor}}", "{{event", "x}}", "a".repeat(4097)]) {
    input.message = text;
    assert.ok(preview(input, sample).error);
  }
  input.message = "a".repeat(4096);
  for (const body of [
    "null", "[]", "{}", '{"{{title}}":1}', '{"text":"{{ip}}"}', '{"missing":',
    JSON.stringify({x:"{{message}}".repeat(17)}), JSON.stringify({x:"한".repeat(6000)}),
    JSON.stringify({x:Array(17).fill(0).reduce(v => [v], "text")}),
  ]) {
    input.target.body = body;
    assert.ok(preview(input, sample).error);
  }
});

test("B151. Destination changes cannot carry a saved Bearer token to a new host", () => {
  const saved = {...draft(report, "webhook"), id:"1", target:{kind:"webhook", use_bearer:true, body:report.defaults.body}};
  const input = draft(report, saved);
  assert.equal(input.target.url, "");
  assert.equal(input.target.bearer, "");
  assert.equal(validate(input, saved), "");
  input.target.url = "https://example.org/next";
  assert.match(validate(input, saved), /Bearer/);
  input.target.bearer = "sample";
  assert.equal(validate(input, saved), "");
  for (const url of ["http://example.org/", "https://name@example.org", "https://example.org/#fragment"]) {
    input.target.url = url;
    assert.match(validate(input, saved), /HTTPS/);
  }
  input.events.length = 0;
  assert.deepEqual(saved.events, ["protected_read"]);
  assert.match(validate(input, saved), /이벤트/);
});

test("B151. Existing server Telegram credentials must be replaced as a pair", () => {
  const saved = {...draft(report, "telegram"), id:"1", target:{kind:"telegram", inherited:true}};
  const input = draft(report, saved);
  assert.deepEqual(input.target, {kind:"telegram", bot_token:"", chat_id:""});
  assert.equal(validate(input, saved), "");
  input.target.chat_id = "-123";
  assert.ok(validate(input, saved));
  input.target.bot_token = "123:" + "a".repeat(24);
  assert.equal(validate(input, saved), "");
});

test("B151. Webhook examples render the custom message and disable Discord mentions", () => {
  const input = draft(report, "webhook");
  input.message = "읽음 · {{event_key}}";
  for (const [name, expected] of [
    ["slack", {text:"읽음 · protected_read"}],
    ["discord", {content:"읽음 · protected_read", allowed_mentions:{parse:[]}}],
  ]) {
    input.target.body = preset(name, report.defaults);
    assert.deepEqual(JSON.parse(preview(input, sample).json), expected);
  }
  assert.equal(preset("reset", report.defaults), report.defaults.body);
});
