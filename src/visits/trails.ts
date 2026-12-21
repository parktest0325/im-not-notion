// B75, B146. Draw the route network once per view change, animate only five lights.
import { along, type Arc, type View, WIDTH } from "./mapGeometry";

const MAX_ACTIVE = 5;
const INTERVAL = 1950;

export function flights(count: number, elapsed: number) {
  if (!count) return [];
  const slots = Math.min(count, MAX_ACTIVE);
  const clock = elapsed / INTERVAL;
  return Array.from({ length: slots }, (_, i) => {
    const t = clock + i / slots;
    const cycle = Math.floor(t);
    return { index: (cycle * slots + slots - 1 - i) % count, phase: t - cycle };
  });
}

export function network(routes: Arc[]) {
  const paths: string[] = [];
  for (const {from, via, to, wrap} of routes) {
    if (Math.hypot(to.x-from.x, to.y-from.y) < 1e-6) continue;
    for (const x of wrap ? [0, wrap] : [0]) {
      paths.push(`M${from.x+x},${from.y}Q${via.x+x},${via.y} ${to.x+x},${to.y}`);
    }
  }
  return paths.join("");
}

function route(ctx: CanvasRenderingContext2D, curve: Arc, progress: number, unit: number,
               color: string, still: boolean) {
  const { from, via, to } = curve;
  const length = (Math.hypot(from.x - via.x, from.y - via.y) + Math.hypot(via.x - to.x, via.y - to.y)) / unit;
  const same = Math.hypot(to.x-from.x, to.y-from.y) < 1e-6;
  const t = progress / .9;
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineCap = "round";
  if (still || same || t >= 1) {
    // Stable glints for reduced motion. Never invent a position for a coincident visit.
    const age = still ? .26 : same ? progress : (progress - .9) * 10;
    const p = still && !same ? along(curve,.55) : to;
    ctx.globalAlpha = (1-age) * .9;
    ctx.lineWidth = unit;
    ctx.beginPath();
    if (still && !same) {
      ctx.arc(p.x,p.y,1.55*unit,0,2*Math.PI);
      ctx.fill();
    } else {
      ctx.arc(p.x,p.y,(6+age*14)*unit,0,2*Math.PI);
      ctx.stroke();
    }
    return;
  }

  const head = along(curve, t);
  const tail = Math.min(t, .29, 60 / length);
  let previous = along(curve, t - tail);
  for (let i = 1; i <= 14; i++) {
    const weight = i / 14;
    const next = along(curve, t - tail * (1 - weight));
    ctx.beginPath();
    ctx.moveTo(previous.x, previous.y);
    ctx.lineTo(next.x, next.y);
    ctx.globalAlpha = weight * weight;
    ctx.lineWidth = (.45 + 1.15 * weight) * unit;
    ctx.stroke();
    previous = next;
  }
  const glow = ctx.createRadialGradient(head.x, head.y, 0, head.x, head.y, 7 * unit);
  glow.addColorStop(0, color);
  glow.addColorStop(1, color + "00");
  ctx.fillStyle = glow;
  ctx.fillRect(head.x - unit * 7, head.y - unit * 7, 14 * unit, 14 * unit);
  ctx.fillStyle = "white";
  ctx.beginPath();
  ctx.arc(head.x, head.y, 1.45 * unit, 0, Math.PI * 2);
  ctx.fill();
}

export function drawTrails(ctx: CanvasRenderingContext2D, view: View, routes: Arc[], elapsed: number,
                           pixels: number, color: string, still: boolean) {
  const canvas = ctx.canvas;
  ctx.resetTransform();
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  const scale = canvas.width / WIDTH * view.zoom;
  const unit = WIDTH / (pixels * view.zoom);
  const lights = still ? routes.map((_, index) => ({index, phase:.5})) : flights(routes.length, elapsed);
  for (const { index, phase } of lights) {
    const curve = routes[index];
    for (const offset of curve.wrap ? [0, curve.wrap] : [0]) {
      ctx.setTransform(scale, 0, 0, scale, scale * (offset - view.x), -scale * view.y);
      route(ctx, curve, phase, unit, color, still);
    }
  }
}
