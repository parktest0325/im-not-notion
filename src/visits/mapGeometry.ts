// B75. Natural Earth paths use ten units per degree on a 3600 × 1800 plate carrée map.
export type Coordinates = { latitude: number; longitude: number };
export type Point = { x: number; y: number };
export type View = Point & { zoom: number };
export const WIDTH = 3600, HEIGHT = 1800, MAX_ZOOM = 192;
export const HOME: View = { x: 0, y: 0, zoom: 1 };
export const clamp = (x: number, a: number, b: number) => Math.min(b, Math.max(a, x));
export const project = (p: Coordinates) => ({ x: (180 + p.longitude) * 10, y: (90 - p.latitude) * 10 });

export function validCoordinates(p: Coordinates | null | undefined): p is Coordinates {
  return !!p && Number.isFinite(p.latitude) && Math.abs(p.latitude) <= 90
    && Number.isFinite(p.longitude) && Math.abs(p.longitude) <= 180;
}

export function pan(x: number, y: number, zoom: number): View {
  return { x: clamp(x, 0, WIDTH - WIDTH / zoom), y: clamp(y, 0, HEIGHT - HEIGHT / zoom), zoom };
}

// The same map coordinate stays under the pointer unless the view reaches an edge.
export function scale(view: View, factor: number, u = 0.5, v = 0.5, limit = MAX_ZOOM): View {
  // B150. Korean district maps support closer views. The world map keeps its usual cap.
  const zoom = clamp(view.zoom * factor, 1, limit);
  const difference = 1 / view.zoom - 1 / zoom;
  return pan(view.x + WIDTH * u * difference, view.y + HEIGHT * v * difference, zoom);
}

export function wheelFactor(delta: number, mode: number): number {
  const pixels = delta * (mode === 1 ? 16 : mode === 2 ? 240 : 1);
  return 2 ** clamp(-pixels / 240, -1, 1);
}

export function focusOn(origin: Coordinates, destination?: Coordinates): View {
  const a = project(origin);
  const b = destination ? project(destination) : a;
  const dx = Math.abs(a.x - b.x), dy = Math.abs(a.y - b.y);
  if (dx > WIDTH / 2) return HOME; // Both visible halves of a date-line crossing.
  const zoom = Math.max(1, Math.min(5, WIDTH / (dx * 1.4), HEIGHT / (dy * 1.4 + dx * .26)));
  return pan((a.x + b.x - WIDTH / zoom) / 2, (a.y + b.y - HEIGHT / zoom) / 2, zoom);
}

export type Arc = { from: Point; via: Point; to: Point; wrap: number };

// Continue at the opposite map edge when the shorter route crosses the date line.
export function arc(origin: Coordinates, destination: Coordinates): Arc {
  const from = project(origin), to = project(destination);
  const dx = to.x - from.x;
  const wrap = Math.abs(dx) > WIDTH / 2 ? Math.sign(dx) * WIDTH : 0;
  to.x -= wrap;
  const distance = Math.hypot(to.x - from.x, to.y - from.y);
  const rise = Math.min(distance * .33, (from.y + to.y) / 2 * .92, 510);
  const via = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 - rise };
  return { from, via, to, wrap };
}

export function along(a: Arc, t: number): Point {
  const s = 1 - t;
  return {
    x: s * s * a.from.x + 2 * s * t * a.via.x + t * t * a.to.x,
    y: s * s * a.from.y + 2 * s * t * a.via.y + t * t * a.to.y,
  };
}
