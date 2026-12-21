// B146. Geocoding never happens in the renderer. Work only on the recorded points.
import type { VisitPoint } from "../types/generated";
import { HOME, HEIGHT, WIDTH, MAX_ZOOM, pan, project, clamp, arc,
  type Arc, type Coordinates, type Point, type View } from "./mapGeometry";

export type Cluster = Coordinates & { members: VisitPoint[]; views: number; country: string };
export type Marker = Point & { edge: boolean; angle: number };
export type Location = { country: string; region?: string; city?: string };

// Include actual visits in the fit. A far-away server must not shrink a country to a dot.
export function fit(bounds: number[], points: Coordinates[], limit = MAX_ZOOM): View {
  let [minX, minY, maxX, maxY] = bounds.length === 4 ? bounds : [Infinity, Infinity, -Infinity, -Infinity];
  for (const point of points) {
    const { x, y } = project(point);
    minX = Math.min(x, minX);
    maxX = Math.max(x, maxX);
    minY = Math.min(y, minY);
    maxY = Math.max(y, maxY);
  }
  if (!Number.isFinite(minX)) return HOME;
  const zoom = clamp(Math.min(WIDTH * .76 / Math.max(1, maxX-minX),
    HEIGHT * .75 / Math.max(1, maxY-minY)), 1, limit);
  return pan((minX + maxX - WIDTH / zoom) / 2, (minY + maxY - HEIGHT / zoom) / 2, zoom);
}

// A country can have an entire day's traffic in just one metropolitan area.
// Show that area if the national extent would hide the differences between cities.
export function countryView(bounds: number[], points: Coordinates[]): View {
  const country = fit(bounds, points, 65);
  if (points.length < 2) return country;
  const first = points[0];
  if (!points.some(p => p.longitude !== first.longitude || p.latitude !== first.latitude)) return country;
  const region = fit([], points);
  return region.zoom > country.zoom * 1.65 ? region : country;
}

// B146. The report supplies a single representative for each country worldwide.
// At country level only merge identical coordinates, never two distinct nearby cities.
export function clusterPoints(points: VisitPoint[]): Cluster[] {
  const groups = new Map<string, Cluster>();
  for (const item of points) {
    const { country, latitude, longitude } = item;
    const key = JSON.stringify([country, latitude, longitude]);
    let group = groups.get(key);
    if (!group) {
      group = { country, latitude, longitude, members:[], views:0 };
      groups.set(key, group);
    }
    group.views += item.views;
    group.members.push(item);
  }
  return [...groups.values()];
}

export function relative(point: Point, view: View): Point {
  return {x:(point.x - view.x) * view.zoom / WIDTH, y:(point.y - view.y) * view.zoom / HEIGHT};
}

export function visible(point: Coordinates, view: View) {
  const {x, y} = relative(project(point), view);
  return x >= 0 && x <= 1 && y >= 0 && y <= 1;
}

export function marker(destination: Coordinates, view: View, pixels = 0): Marker {
  const p = project(destination);
  if (visible(destination, view)) return { ...p, edge:false, angle:0 };
  const w = WIDTH / view.zoom, h = HEIGHT / view.zoom;
  const x = view.x + w/2, y = view.y + h/2;
  let dx = p.x - x;
  if (Math.abs(dx) > WIDTH/2) dx -= Math.sign(dx) * WIDTH;
  const dy = p.y - y;
  let ratio = Math.min(.449*w/Math.abs(dx), .405*h/Math.abs(dy));
  if (pixels > 0) {
    // B150. Keep the direction arrow and its label on the same ray, clear of
    // zoom controls and credits. Never displace an actual server coordinate.
    const unit = w / pixels;
    if (dx < 0 && h/2 + dy*ratio < 134*unit) {
      ratio = Math.min(ratio, (w/2 - Math.min(.31*w, 86*unit)) / -dx);
    }
    if (dy > 0) {
      const bottom = (pixels < 454 ? 54 : 34)*unit;
      ratio = Math.min(ratio, (h/2 - Math.min(h*.34, bottom)) / dy);
    }
  }
  return { x: x + dx*ratio, y: y + dy*ratio, edge:true, angle:Math.atan2(dy, dx) };
}

// Lift short trips enough to separate them from the overlapping point symbols.
// At equal coordinates, a stationary ring is more truthful than a fictitious route.
export function visibleArc(origin: Coordinates, destination: Coordinates, goal: Marker, view: View, unit: number): Arc {
  const base = arc(origin, destination);
  const { from } = base;
  const to = goal.edge ? { x:goal.x, y:goal.y } : base.to;
  const distance = Math.hypot(to.x-from.x, to.y-from.y);
  const wrap = goal.edge ? 0 : base.wrap;
  const near = distance < 32 * unit;
  const rise = near ? Math.min(42*unit, 24*unit + distance*.58) : Math.min(distance*.32, HEIGHT*.31/view.zoom);
  const mid = { x:(from.x + to.x)/2, y:(from.y + to.y)/2 };
  const above = mid.y-view.y, below = HEIGHT/view.zoom - above;
  // Send a short arc below the receiver when its name tag is above.
  const up = above > rise*.68 && (!near || below < rise*.68 || relative(to, view).y < .16);
  const side = mid.x - view.x > WIDTH / view.zoom / 2 ? -1 : 1;
  const dx = Math.abs(to.x-from.x), dy = Math.abs(to.y-from.y);
  // A purely vertical path also needs some sideways curvature.
  const skew = Math.max(0, dy - dx) * .26;
  return {from, to, wrap, via: {
    x:mid.x + side * (near ? 14 * unit : Math.min(skew, rise)),
    y:mid.y + (up ? -1 : 1) * rise,
  }};
}

// B150. Reserve the complete visit caption before positioning administrative names.
export type Label = { text: string; left: number; top: number; width: number };
export function labels(groups: Cluster[], view: View, pixels: number, marker?: Marker, creditHeight = 0) {
  const height = pixels / 2;
  const out: Label[] = [];
  const boxes = [[0, 0, 50, 111], [pixels-280, height-24, pixels, height]];
  if (creditHeight) boxes.push([0,height-creditHeight,pixels,height]);
  const pixel = (p: Point) => {
    const r = relative(p, view);
    return { x:r.x*pixels, y:r.y*height };
  };
  if (marker) {
    const p = pixel(marker);
    const w = marker.edge ? 37 : 21;
    boxes.push([p.x-w, p.y-40, p.x+w, p.y-11], [p.x-10, p.y-10, p.x+10, p.y+10]);
  }
  for (const group of groups) {
    const {x,y} = pixel(project(group));
    boxes.push([x-6, y-6, x+6, y+6]);
  }
  for (const group of groups) {
    const city = group.members[0];
    const text = city.city && city.city !== "미확인" ? city.city : city.region;
    if (!text) continue;
    const title = text + (group.members.length > 1 ? ` 외 ${group.members.length-1}` : "");
    const w = 10 + Array.from(title).reduce((n,c) => n + (c.charCodeAt(0)>127 ? 11 : 7), 0);
    const {x, y} = pixel(project(group));
    const left = [x-12-w,y-10], right = [x+12,y-10];
    const sides = marker && marker.x > project(group).x ? [left,right] : [right,left];
    for (const [l,t] of [...sides,[x-w/2,y+12],[x-w/2,y-32],
      [x+11,y+10],[x-w-11,y+10],[x+11,y-31],[x-w-11,y-31]]) {
      const r = l+w, b = t+20;
      if (l < 4 || t < 4 || r > pixels-4 || b > height-4) continue;
      if (boxes.some(([a,b1,c,d]) => r >= a && l <= c && b >= b1 && t <= d)) continue;
      boxes.push([l-3,t-2,r+3,b+2]);
      out.push({text:title, left:l, top:t, width:w});
      break;
    }
    if (out.length === 14) break;
  }
  return out;
}
