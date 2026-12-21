// B160. Use the same query builders as the INN visit panel.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "vite";

const vite = await createServer({
  configFile: false, appType: "custom", optimizeDeps: { noDiscovery: true },
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
});
after(() => vite.close());
const { changeFilters, excludeValue, filterItem, describeFilter } =
  await vite.ssrLoadModule("/src/visits/visitFilters.ts");
const { originFilter } = await vite.ssrLoadModule("/src/visits/places.ts");
const initial = { group:"addresses", days:7, page:4 };
const omit = (query, filter) => changeFilters(query, excludeValue(query, filterItem(filter)));

test("B160. Keep other controls, remove the opposite direction and reset paging", () => {
  const program = {client_name:"Facebook 미리보기"};
  const ip = {ip:"192.0.2.5"};
  const first = omit({...initial, ...program, client:"bot", search:"DB"}, program);
  assert.equal(first.client_name, undefined);
  assert.equal(first.client, "bot");
  assert.equal(first.page, 0);
  assert.equal(first.group, initial.group);
  assert.equal(first.search, "DB");
  assert.equal(describeFilter(first.exclude[0]), "프로그램 · Facebook 미리보기");
  const two = omit(omit(first, ip), program);
  assert.equal(two.exclude.length, 2);
  const next = changeFilters(two, {days:1, group:"events"});
  assert.deepEqual(next.exclude, two.exclude);
  const restored = changeFilters(next, ip);
  assert.deepEqual(restored.exclude, first.exclude);
  assert.equal(changeFilters(restored, program).exclude, undefined);
  assert.equal(omit({...initial, ...program}, {client:"bot", client_name:undefined}).client_name, undefined);
  assert.equal(first.exclude.length, 1);
});

test("B160. A domain ignores scheme and port but not subdomains or source categories", () => {
  const origin = referrer => originFilter({source_kind:"external",referrer,referrer_url:referrer + "/q?a=b"});
  const first = omit(initial, origin("http://search.example:8080"));
  const second = omit(first, origin("https://search.example"));
  assert.deepEqual(second.exclude, first.exclude);
  assert.equal(describeFilter(first.exclude[0]), "유입 · search.example");
  const third = omit(second, origin("https://news.search.example"));
  assert.equal(third.exclude.length, 2);
  assert.deepEqual(changeFilters(third, origin("http://news.search.example")).exclude, first.exclude);
  const direct = originFilter({referrer:"direct",source_kind:"missing"});
  assert.deepEqual(filterItem(direct), {field:"source",value:"missing"});
  assert.deepEqual(filterItem({referrer:undefined, source:"inn"}), {field:"source",value:"inn"});
  assert.equal(filterItem({referrer:null}), undefined);
  assert.equal(changeFilters(omit(initial, {referrer:"internal"}), {source:"internal"}).exclude, undefined);
  assert.equal(omit({...initial, source:"internal"}, {referrer:"internal"}).source, undefined);
});

test("B160. Address searches and exclusions recognize equivalent IPv6 spellings", () => {
  const ip = omit(initial, {ip:"2001:db8::4"});
  assert.equal(changeFilters(ip, {ip:"2001:0db8:0:0:0:0:0:4"}).exclude, undefined);
  assert.equal(changeFilters(ip, {ip:"2001:db8::5"}).exclude.length, 1);
  assert.equal(changeFilters(omit(initial, {ip:"192.0.2.5"}), {ip:"::ffff:192.0.2.5"}).exclude, undefined);
});

test("B160. Cities with the same name belong to their own regions", () => {
  const city = {country:"United States",city:"Portland"};
  const one = {...city, region:"Maine"};
  const two = {...city, region:"Oregon"};
  const q = omit(omit(initial, one), two);
  assert.equal(q.exclude.length, 2);
  assert.deepEqual(changeFilters(q, one).exclude, [filterItem(two)]);
  assert.deepEqual(changeFilters(q, {country:city.country}).exclude, q.exclude);
  const flipped = omit({...initial,...one}, one);
  for (const key of ["country","region","city"]) assert.equal(flipped[key], undefined);
  assert.equal(describeFilter(filterItem({path:"/blog/%ED%95%9C/"})), "페이지 · /blog/한/");
});
