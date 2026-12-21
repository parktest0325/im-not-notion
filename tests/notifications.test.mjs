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

const { examples, example, rulesError } = await vite.ssrLoadModule("/src/notifications/model.ts");
const { rule, ruleError, concrete, matches, fromQuery, toQuery, describeRule } =
  await vite.ssrLoadModule("/src/activity/filters.ts");
const modern = {defaults:{...report.defaults,rule_limit:8},samples:{
  password_failed:{...sample,activity:"password_failed",visibility:"공개",source:"외부 사이트",client:"브라우저"},
}};

test("B152. Rules preserve a legacy subscription and the example agrees with the first match", () => {
  const previous = {...draft(report,"telegram"), id:"42", events:["protected_read","private_read"]};
  const current = draft(modern,previous);
  assert.deepEqual(current.events,[]);
  assert.deepEqual(current.rules,[rule("protected_read"),rule("private_read")]);
  assert.deepEqual(examples(current),["password_read","shared_read","private_read"]);
  current.rules[0].when = "public_read";
  assert.deepEqual(previous.events,["protected_read","private_read"]);
  const scoped = {...rule("password_failed"),scope:"private",source:"inn",client:"bot"};
  current.rules = [scoped,rule("protected_view"),rule("password_failed")];
  assert.deepEqual(examples(current),["protected_view","password_failed"]);
  const fields=example(current,modern,"password_failed");
  assert.equal(fields.visibility,"비공개");
  assert.equal(fields.source,"INN");
  assert.equal(fields.client,"자동화 추정");
  current.message="{{activity}} · {{visibility}} · {{source}} · {{client}}";
  assert.equal(preview(current,fields).text,"password_failed · 비공개 · INN · 자동화 추정");
  assert.equal(modern.samples.password_failed.visibility,"공개");
  const stored=draft(modern,{...current,id:"77"});
  stored.rules[0].source="not_inn";
  assert.equal(current.rules[0].source,"inn");
});

test("B152. Impossible, duplicate and unsafe conditions are rejected in both editors", () => {
  for (const [when,scope] of [["public_read","private"],["shared_read","private"],
    ["password_read","unprotected"],["page_view","public"],["private_read","protected"]]) {
    assert.ok(ruleError({...rule(when),scope}));
  }
  for (const path of ["/notes/?q=x","//other","/abc#secret","relative","/a\\b","/"+"한".repeat(350)]) {
    assert.ok(ruleError({...rule(),path}));
  }
  assert.equal(rulesError([rule(),rule("protected_read")]),"");
  assert.ok(rulesError([]));
  assert.ok(rulesError([rule("private_read"),rule("private_read")]));
  assert.ok(rulesError(Array.from({length:9},(_,i)=>({...rule(),path:"/blog/"+i}))));
  for (const action of concrete) {
    assert.equal(matches(rule("any"),action),true);
    assert.equal(matches(rule("article"),action),action!=="page_view");
    assert.equal(matches(rule("read"),action),action.endsWith("_read"));
  }
});

test("B154. Moving filters to a channel keeps only the five reusable conditions", () => {
  const query = {group:"events",days:1,page:2,ip:"192.0.2.1",region:"Seoul",referrer:"https://outside.example",
    search:"private title",path:"/blog/secret/",activity:"private_read",scope:"private",source:"not_inn",
    client:"no_bots",prefix:"/blog/한글/"};
  const portable=fromQuery(query);
  assert.deepEqual(portable,{when:"private_read",scope:"private",source:"not_inn",client:"no_bots",path:"/blog/한글/"});
  assert.deepEqual(fromQuery(toQuery(portable)),portable);
  assert.equal(JSON.stringify(toQuery(rule())),"{}");
  assert.match(describeRule(portable),/INN 제외/);
});

const supportsIp = {defaults:{...modern.defaults, supports_ip:true}};
const visitor = {...sample, ip:"203.0.113.42"};

test("B155. IP remains opt-in, survives refresh and is absent from requests to older servers", () => {
  for (const kind of ["telegram", "webhook"]) {
    const older=draft(modern,kind);
    assert.ok(!("include_ip" in JSON.parse(JSON.stringify(older))));
    const input=draft(supportsIp,kind);
    assert.equal(input.include_ip,false);
    assert.doesNotMatch(preview(input,visitor).text,/203\.0\.113/);
    input.include_ip=true;
    const enabled=draft(supportsIp,{...input,id:"1"});
    assert.equal(enabled.include_ip,true);
    assert.equal(preview(enabled,visitor).text,"보호 글 열람 · 비밀번호\nIP 203.0.113.42");
    enabled.include_title=true;
    enabled.message="{{  ip  }} · {{title}}";
    const title="{{ip}} is data";
    assert.equal(preview(enabled,{...visitor,title}).text,"203.0.113.42 · {{ip}} is data");
    enabled.include_ip=false;
    assert.equal(preview(enabled,visitor).text,"· "+sample.title);
    assert.equal(visitor.ip,"203.0.113.42");
    enabled.include_ip=true;
    enabled.message="a".repeat(4096);
    assert.ok(preview(enabled,visitor).error);
  }
});

test("B155. Webhook IP placement uses decoded JSON values without inserting a second copy", () => {
  const input=draft(supportsIp,"webhook");
  input.include_ip=true;
  input.message="{{event}}";
  input.target.body='{"origin":[{"value":"\\u007b{ ip }}"}],"body":"{{ message }}"}';
  assert.deepEqual(JSON.parse(preview(input,visitor).json), {origin:[{value:visitor.ip}],body:sample.event});
  input.include_ip=false;
  assert.deepEqual(JSON.parse(preview(input,visitor).json), {origin:[{value:""}],body:sample.event});
  input.include_ip=true;
  input.target.body='{"event":"{{event}}"}';
  assert.match(preview(input,visitor).error,/접속 IP/);
  input.target.body='{"body":"{{ message }}"}';
  input.include_title=true;
  input.message="{{title}}";
  assert.deepEqual(JSON.parse(preview(input,{...visitor,title:"{{ip}}"}).json), {body:"{{ip}}\nIP "+visitor.ip});
  input.target.body='{"address":"{{ip}}"}';
  assert.deepEqual(JSON.parse(preview(input,visitor).json), {address:visitor.ip});
  input.target.body='{"{{ip}}":"{{message}}"}';
  assert.ok(preview(input,visitor).error);
});

const allFields = {defaults:{...supportsIp.defaults,supports_location:true}};
const area = {...visitor,country:"South Korea",region:"Gyeonggi-do",city:"Seongnam",location:"South Korea · Gyeonggi-do · Seongnam"};

test("B155. Country, region and city can be selected independently of the original address", () => {
  assert.ok(!("include_location" in JSON.parse(JSON.stringify(draft(modern,"telegram")))));
  const input=draft(allFields,"telegram");
  assert.equal(input.include_location,false);
  input.message="{{event}} {{ip}} {{location}} {{country}} {{region}} {{city}}";
  assert.equal(preview(input,area).text,sample.event);
  input.include_location=true;
  for (const key of ["country","region","city","location"]) {
    input.message="{{ "+key+" }}";
    assert.equal(preview(input,area).text,area[key]);
  }
  input.message="{{event}}";
  assert.equal(preview(input,area).text,sample.event+"\n지역 "+area.location);
  input.include_ip=true;
  assert.equal(preview(input,area).text,sample.event+"\nIP "+area.ip+"\n지역 "+area.location);
  const restored=draft(allFields,{...input,id:"123"});
  assert.equal(restored.include_location,true);
  restored.include_location=false;
  assert.equal(preview(restored,area).text,sample.event+"\nIP "+area.ip);
});

test("B155. Split webhook fields suppress the automatic location and respect channel consent", () => {
  const input=draft(allFields,"webhook");
  input.message="{{activity}} · {{event}}";
  const data={...area,activity:"private_read"};
  input.target.body='{"text":"{{message}}","units":["{{country}}","{{ region }}","\\u007b{city}}"],"address":"{{ip}}"}';
  const text=data.activity+" · "+data.event;
  for (const enabled of [true,false]) {
    input.include_location=enabled;
    input.include_ip=!enabled;
    assert.deepEqual(JSON.parse(preview(input,data).json),{
      text,units:enabled ? [area.country,area.region,area.city] : ["","",""],address:enabled ? "" : area.ip,
    });
  }
  input.include_location=true;
  input.include_ip=false;
  input.target.body='{"type":"{{activity}}"}';
  assert.match(preview(input,data).error,/접속 지역/);
  input.target.body='{"place":"{{city}}"}';
  assert.deepEqual(JSON.parse(preview(input,data).json),{place:area.city});
});
