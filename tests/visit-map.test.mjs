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
  const max = scale(HOME, MAX_ZOOM*2);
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

// B146. Static geography is shared by light/dark themes and never needs an HTTP tile server.
const { clusterPoints, fit, countryView, visible, marker, visibleArc, relative, labels } =
  await vite.ssrLoadModule("/src/visits/visitGeometry.ts");
const { network } = await vite.ssrLoadModule("/src/visits/trails.ts");
const { geography, boundaries } = await vite.ssrLoadModule("/src/visits/places.ts");
const korea = [
  { ...target, country: "South Korea", city: "Seoul", views: 7 },
  { ...position(35.18,129.07), country: "South Korea", city: "Busan", views: 3 },
  { ...position(33.51,126.52), country: "South Korea", city: "Jeju", views: 2 },
];

test("B146 / country drill-down loads local outlines and separates nearby cities without moving the server", async () => {
  const kr = geography("South Korea");
  assert.equal(kr.code, "KR");
  const path = await boundaries(kr.code);
  assert.ok(path.outline.startsWith("M") && path.divisions.startsWith("M"));
  const same = clusterPoints([korea[0], {...korea[0], city:"Other"}, {...korea[0], country:"other"}]);
  assert.equal(same.length,2);
  assert.equal(same[0].views,14);
  assert.equal(same[0].members.length,2);
  const view = fit(kr.bounds, korea);
  assert.ok(view.zoom > 18 && korea.every(p => visible(p,view)));
  const groups = clusterPoints(korea);
  assert.equal(groups.length, 3);
  const nearby = [korea[0], { ...korea[0], latitude:37.42, longitude:127.12 }];
  const city = countryView(kr.bounds, nearby);
  assert.ok(city.zoom > view.zoom);
  assert.equal(clusterPoints(nearby).length, 2);
  const server = marker(target, view);
  assert.equal(server.edge, false);
  const names = labels(groups, view, 760, server);
  assert.equal(names.length, 3);
  assert.ok(names.every(item => item.left > 0 && item.top > 0));
  assert.equal((await boundaries("xx")),undefined);
  assert.equal(geography("HK").name, "홍콩");
  assert.deepEqual(fit([],[]),HOME);
});

test("B146 / all offscreen routes terminate at an inset direction indicator, including across the date line", () => {
  for (const [city, destination] of [[origin,target],[target,origin],[position(0,179),position(0,-171)],
      [position(-65,-98),position(-10,-100)]]) {
    const v = fit([], [city]);
    const end = marker(destination,v);
    const local = relative(end,v);
    assert.ok(end.edge && local.x>0 && local.x<1 && local.y>0 && local.y<1);
    const track = visibleArc(city,destination,end,v,WIDTH / v.zoom / 620);
    near(track.to.x,end.x);
    near(track.to.y,end.y);
    assert.equal(track.wrap,0);
    assert.ok(!network([track]).includes("NaN"));
  }
  assert.equal(network([arc(target,target)]),"");
  assert.equal(network([arc(origin,target)]).split("M").length-1,2);
  const close = visibleArc(position(37.565,127),target,marker(target,HOME),HOME,5);
  assert.ok(close.via.y-close.from.y >= 100);
});

test("B146 / all lines survive animation rotation at the 600 point cap", () => {
  const inputs = Array.from({length:600},(_,i)=>({...position(-80+Math.floor(i/30)*8,-170+(i%30)*11),
    views:1,country:"sample",city:String(i)}));
  assert.equal(clusterPoints(inputs).length,600);
  const paths = inputs.map(p => visibleArc(p,target,marker(target,HOME),HOME,5));
  assert.ok(network(paths).split("M").length-1>=600);
  assert.ok(!/Infinity|NaN/.test(network(paths)));
  assert.equal(flights(600,1111).length,5);
});

// B150. Country and city/dong geometry is entirely local to the editor.
const koreanMap = await vite.ssrLoadModule("/src/visits/korea.ts");
const { regionKey, zoomLimit, detailLevel, readRegions, readNeighborhoods, districtsInView,
  districtView, townsInView, KR_CITY_ZOOM, KR_MAX_ZOOM, mapNames } = koreanMap;

test("B150 / only Korea can zoom past the existing cap, cursor stays anchored", () => {
  const seoul = fit([], [target], KR_CITY_ZOOM);
  assert.equal(regionKey(HOME), "");
  assert.equal(zoomLimit(HOME), MAX_ZOOM);
  assert.equal(regionKey(fit([], [origin]), "US"), "");
  assert.equal(regionKey(seoul, "JP"), "");
  assert.equal(zoomLimit(seoul, "JP"), KR_CITY_ZOOM); // no further zoom when panning out
  assert.ok(regionKey(seoul).split(",").includes("11"));
  assert.equal(zoomLimit(seoul), KR_MAX_ZOOM);
  const close = scale(seoul, 4, .71, .58, zoomLimit(seoul, "KR"));
  assert.equal(detailLevel(seoul, 700), "시·군·구");
  assert.equal(detailLevel(close, 700), "읍·면·동");
  near(close.x + .71*WIDTH/close.zoom, seoul.x + .71*WIDTH/seoul.zoom);
  near(close.y + .58*HEIGHT/close.zoom, seoul.y + .58*HEIGHT/seoul.zoom);
  assert.equal(regionKey(fit([], [position(35.18,129.07)]), "KR").includes("11"),false);
});

test("B150 / nationwide coverage, separate rural and urban levels, no fabricated visitors", async () => {
  const nation = fit(geography("KR").bounds, []);
  const key = regionKey(nation, "KR");
  const regions = await readRegions(key);
  const blocks = await readNeighborhoods(key);
  const districts = regions.flatMap(r=>r.districts);
  assert.equal(districts.length,256);
  assert.equal(new Set(districts.map(d=>d.code)).size,256);
  assert.equal(districts.filter(d=>d.code.startsWith("11")).length,25);
  assert.equal(Object.values(blocks).flat().length,3559);
  for (const d of districts) {
    assert.ok(d.d.startsWith("M") && d.d.endsWith("Z"));
    const [l,t,r,b] = d.box;
    assert.ok(r>l && b>t);
    for(const {point:[x,y],name,d:path,box} of [d,...blocks[d.code]]) {
      assert.ok(path.startsWith("M") && path.endsWith("Z"), d.title + " / " + name);
      assert.ok(x>=box[0] && x<=box[2] && y>=box[1] && y<=box[3]);
      assert.ok(name.length>0 && x>=l && x<=r && y>=t && y<=b,d.title+" / "+name);
    }
  }
  assert.ok(Object.values(blocks).flat().some(x=>x.name.endsWith("면")));
  assert.ok(Object.values(blocks).flat().some(x=>x.name.endsWith("읍")));
  const view = fit([], [target], KR_CITY_ZOOM);
  const local = districtsInView(regions,view);
  assert.ok(local.length<districts.length && local.length>20);
  assert.ok(!local.some(p=>p.title.startsWith("부산")));
  const songpa=local.find(d=>d.code==="11710");
  const gangnam=local.find(d=>d.code==="11680");
  assert.equal(songpa.title,"서울특별시 송파구");
  assert.equal(songpa.metro,true);
  assert.ok(local.some(d=>!d.metro && d.title.startsWith("경기도")));
  const provinces = mapNames(nation,1100,"시·도",[],{},[],[]);
  assert.ok(provinces.some(n=>n.text==="경상북도"));
  assert.ok(!provinces.some(n=>n.text==="포항시"));
  assert.equal(gangnam.title,"서울특별시 강남구");
  const closer = districtView(songpa,view);
  assert.ok(closer.zoom>view.zoom && closer.zoom<=KR_MAX_ZOOM);
  assert.ok(visible(position(37.502,127.092),closer));
  const aim = marker(target,closer,690);
  assert.ok(aim.edge && relative(aim,closer).x*690 > 65);
  assert.deepEqual(marker(target,view,690),{...project(target), edge:false, angle:0});
  const closerAgain = districtView(songpa,closer,.32,.68);
  assert.ok(closerAgain.zoom>closer.zoom && closerAgain.zoom<=KR_MAX_ZOOM);
  near(closerAgain.x + .32*WIDTH/closerAgain.zoom, closer.x + .32*WIDTH/closer.zoom);
  near(closerAgain.y + .68*HEIGHT/closerAgain.zoom, closer.y + .68*HEIGHT/closer.zoom);
  const townShapes = townsInView(blocks,districtsInView(regions,closer),closer);
  assert.ok(townShapes[songpa.code].some(n=>n.name==="삼전동"));
  assert.ok(Object.values(townShapes).flat().length<250);
  assert.equal(townShapes["11110"],undefined); // Jongno outside this viewport
  assert.deepEqual(townsInView({},local,closer),{});
  const names = mapNames(view, 750, "시·군·구",local,{},[],[]);
  assert.ok(names.some(n=>n.text==="송파구"));
  const item=names.find(n=>n.text==="송파구");
  const overlay = {text:"방문 기록",left:item.left-20,top:item.top-9,width:40};
  const reserved = mapNames(view,750,"시·군·구",local,{},[],[overlay]);
  assert.ok(!reserved.some(n=>n.text==="송파구"));
  assert.deepEqual(clusterPoints([]),[]);
  assert.equal(await readRegions("").then(x=>x.length),0);
  assert.deepEqual(await readNeighborhoods(""),{});
});
