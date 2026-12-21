// B150. Offline Korean basemap. Projected geometry is independent of IP lookup and filters.
import { HEIGHT, WIDTH, MAX_ZOOM, pan, scale, project, type View } from "./mapGeometry";
import { relative, type Cluster, type Label, type Marker } from "./visitGeometry";
import index from "./korea/index.json";

interface Name { name: string; point: number[]; major?: boolean }
export interface Town extends Name { d: string; box: number[] }
export interface District extends Town { metro: boolean; code: string; title: string }
export interface Region { districts: District[]; seams: string }
export type Neighborhoods = Record<string, Town[]>;
export type Level = "시·도" | "시·군" | "시·군·구" | "읍·면·동";
export interface MapName extends Label { major: boolean }
export const KR_MAX_ZOOM = 3072;
export const KR_CITY_ZOOM = 448;
export const KR_VERSION = index.date;

// Relative to 124° E, 39° N. One stored unit is 0.00001°, or 0.0001 map units.
const offsetX = 3040, offsetY = 510, precision = 10000;
export const KR_TRANSFORM = `translate(${offsetX} ${offsetY}) scale(${1 / precision})`;

function localRect(v: View) {
  const x = (v.x - offsetX) * precision, y = (v.y - offsetY) * precision;
  return [x, y, x + WIDTH * precision / v.zoom, y + HEIGHT * precision / v.zoom];
}

function intersects(a: number[], b: number[]) {
  return a[0] <= b[2] && a[1] <= b[3] && a[2] >= b[0] && a[3] >= b[1];
}

// A plain string key keeps wheel/drag events inside one region from scheduling new imports.
export function regionKey(view: View, country?: string): string {
  if ((country && country !== "KR") || view.zoom < 18) return "";
  const bounds = localRect(view);
  return index.regions.filter(r => intersects(r.box, bounds)).map(r => r.code).join(",");
}

export function zoomLimit(view: View, country?: string) {
  return regionKey(view, country) ? KR_MAX_ZOOM : Math.max(MAX_ZOOM, view.zoom);
}

export function detailLevel(view: View, pixels: number): Level {
  // On narrow panes more zoom is needed for the same label spacing.
  const scale = view.zoom * Math.min(1.25, Math.max(.55, pixels / 730));
  if (scale >= 920) return "읍·면·동";
  if (scale >= 215) return "시·군·구";
  return scale >= 56 ? "시·군" : "시·도";
}

const shapes = import.meta.glob<Region>("./korea/regions/*.json", {import: "default"});
const blocks = import.meta.glob<Neighborhoods>("./korea/towns/*.json", {import: "default"});

export function readRegions(key: string): Promise<Region[]> {
  if (!key) return Promise.resolve([]);
  return Promise.all(key.split(",").map(async code => shapes["./korea/regions/" + code + ".json"]()));
}

export async function readNeighborhoods(key: string): Promise<Neighborhoods> {
  if (!key) return {};
  const sets = await Promise.all(key.split(",").map(async code => blocks["./korea/towns/" + code + ".json"]()));
  return Object.assign({}, ...sets);
}

export function districtsInView(regions: Region[], view: View) {
  const box = localRect(view);
  return regions.flatMap(r => r.districts.filter(d => intersects(d.box, box)));
}

// Avoid mounting distant islands and villages when only one corner of a county is visible.
export function townsInView(source: Neighborhoods, districts: District[], view: View): Neighborhoods {
  const box = localRect(view);
  const result: Neighborhoods = {};
  for (const d of districts) {
    const group = source[d.code];
    if (group) result[d.code] = group.filter(t => intersects(t.box, box));
  }
  return result;
}

// Keep surrounding districts for context at the first click. Zooming a district
// changes only the basemap, never the server's observation or its city name.
export function districtView(district: District, current: View, u = .5, v = .5): View {
  const [x,y,r,b] = district.box;
  const zoom = Math.min(KR_MAX_ZOOM, Math.max(current.zoom, Math.min(
    current.zoom * 6, WIDTH * precision * .78 / (r-x), HEIGHT * precision * .72 / (b-y))));
  // For a county already larger than the viewport, zoom toward the clicked town.
  if (zoom < current.zoom * 1.15) return scale(current, 2, u, v, KR_MAX_ZOOM);
  return pan(offsetX + (x+r) / (2*precision) - WIDTH / (2*zoom),
    offsetY + (y+b) / (2*precision) - HEIGHT / (2*zoom), zoom);
}

// Prefer observed points over base labels. A district with no observations can
// still be named, but it must never acquire a map pin, a trail or a visit count.
export function mapNames(view: View, pixels: number, level: Level,
  districts: District[], towns: Neighborhoods, visits: Cluster[], captions: Label[], target?: Marker) {
  const height = pixels / 2;
  const screen = (p: {x:number; y:number}) => {
    const pos = relative(p, view);
    return [pos.x*pixels, pos.y*height];
  };
  const busy = [[0,0,53,110], [0,height-(pixels < 454 ? 39 : 21),pixels,height]];
  for (const city of captions) {
    busy.push([city.left-4, city.top-3, city.left+city.width+4, city.top+21]);
  }
  if (target) {
    const [x,y] = screen(target);
    const above = y >= height * .16;
    busy.push([x-44,y-(above ? 42 : 12),x+44,y+(above ? 12 : 42)]);
  }
  for (const item of visits) {
    const [x,y] = screen(project(item));
    busy.push([x-10,y-10,x+10,y+10]);
  }

  let fields: Name[];
  if (level === "읍·면·동") fields = districts.flatMap(d => towns[d.code] ?? []);
  else if (level === "시·군·구") fields = [...districts];
  else fields = level === "시·도" ? [...index.regions] : [...index.cities];
  fields.sort((a,b) => Number(!!b.major)-Number(!!a.major) || b.point[2]-a.point[2]);

  const [left,top] = localRect(view);
  const k = pixels * view.zoom / WIDTH / precision;
  const placed: MapName[] = [];
  const spacing = level === "읍·면·동" ? 16 : 12;
  for (const item of fields) {
    const [cx,cy] = item.point;
    const x = (cx-left)*k, y = (cy-top)*k;
    const major = !!item.major;
    const width = item.name.length * (major ? 13 : 11) + 6;
    const h = width / 2 + spacing - 10;
    if (x < h+4 || x > pixels-h-4 || y < spacing || y > height-spacing) continue;
    if (busy.some(([a,b,r,t]) => x+h >= a && x-h <= r && y+spacing >= b && y-spacing <= t)) continue;
    busy.push([x-h,y-spacing,x+h,y+spacing]);
    placed.push({text:item.name, left:x, top:y, width, major});
  }
  return placed;
}
