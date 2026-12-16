// B75, CMS-41. The same projection, bounded zoom and trail schedule as the INN tab.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "vite";

const vite = await createServer({
  configFile: false, appType: "custom", optimizeDeps: { noDiscovery: true },
  server: { middlewareMode: true, hmr: false, ws: false, watch: null },
});
after(() => vite.close());
const { arc, along, project, focusOn, validCoordinates, scale, wheelFactor, pan, HOME, WIDTH, HEIGHT, MAX_ZOOM } =
  await vite.ssrLoadModule("/src/visits/mapGeometry.ts");
const { flights } = await vite.ssrLoadModule("/src/visits/trails.ts");
const position = (latitude, longitude) => ({latitude, longitude});
const origin = position(42.36, -71.05);
const target = position(37.56, 126.98);
const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-8, a + " != " + b);

test("B75 / wheel zoom anchors line, pixel, trackpad and page deltas at the pointer", () => {
  const u = .84, v = .26;
  for (const [dy, mode] of [[-120, 0], [-3, 1], [-1, 2], [-1.2, 0]]) {
    const z = scale(HOME, wheelFactor(dy, mode), u, v);
    assert.ok(z.zoom > 1);
    near(z.x + WIDTH * u / z.zoom, WIDTH * u);
    near(z.y + HEIGHT * v / z.zoom, HEIGHT * v);
    near(scale(z, wheelFactor(-dy, mode), u, v).zoom, 1);
  }
  assert.deepEqual(scale(HOME, 2), { x: 900, y: 450, zoom: 2 });
  const max = scale(HOME, 100);
  assert.equal(max.zoom, MAX_ZOOM);
  assert.deepEqual(scale(max, 0), HOME);
  assert.deepEqual(pan(-2, 3000, 2), { x: 0, y: HEIGHT / 2, zoom: 2 });
});

test("B75 / city and server fit without hiding the arrival or wrapping the long way", () => {
  for (const [a,b] of [[origin,target], [target,origin], [position(35,139),target],
      [position(-85,179),position(90,-175)], [position(52,13),target], [target,target]]) {
    const route = arc(a,b);
    assert.deepEqual(along(route,0), project(a));
    near(along(route,1).x + route.wrap, project(b).x);
    near(along(route,1).y, project(b).y);
    assert.ok(Math.abs(route.from.x - route.to.x) <= WIDTH / 2);
    const view = focusOn(a,b);
    for (const point of [a,b].map(project)) {
      assert.ok(point.x >= view.x && point.x <= view.x + WIDTH / view.zoom);
      assert.ok(point.y >= view.y && point.y <= view.y + HEIGHT / view.zoom);
    }
  }
  assert.equal(arc(origin, target).wrap, WIDTH);
  assert.equal(arc(target, origin).wrap, -WIDTH);
  assert.equal(focusOn(target).zoom, 5);
});

test("B75 / zero is a valid explicit coordinate, blank and invalid bounds are rejected", () => {
  for (const point of [position(0,0), position(-90,180), position(90,-180)]) assert.ok(validCoordinates(point));
  for (const point of [null, {}, position(0,181), position(-91,0), position("0",1), position(0,null),
    position(Infinity,0), position(NaN,10)]) assert.equal(validCoordinates(point), false);
});

test("B75 / at most five concurrent arcs, rotating through all locations without duplicates", () => {
  for (const count of [0,1,2,5,6,7,36,600]) {
    const seen = new Set();
    for (let t = 0; t <= 3100 * (1 + count / 5); t += 300) {
      const arcs = flights(count,t);
      assert.equal(arcs.length, Math.min(count, 5));
      assert.equal(new Set(arcs.map(item => item.index)).size, arcs.length);
      for (const {index, phase} of arcs) {
        assert.ok(phase >= 0 && phase < 1 && index >= 0 && index < count);
        seen.add(index);
      }
    }
    assert.equal(seen.size, count);
  }
});
