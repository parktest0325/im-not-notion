// B75. Replay the selected origins, never simulate an arrival from a missing coordinate.
import { along, type Arc, type View, WIDTH } from "./mapGeometry";

const MAX_ACTIVE = 5;
const INTERVAL = 3100;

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

function route(ctx: CanvasRenderingContext2D, curve: Arc, progress: number, unit: number,
               color: string, still: boolean) {
  const { from, via, to } = curve;
  const length = Math.hypot(from.x - to.x, from.y - to.y) / unit;
  const t = progress / .80;
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineCap = "round";
  if (length >= 3) {
    ctx.beginPath();
    ctx.moveTo(from.x, from.y);
    ctx.quadraticCurveTo(via.x, via.y, to.x, to.y);
    ctx.lineWidth = (still ? 1.6 : 1) * unit;
    ctx.globalAlpha = still ? .78 : .38;
    ctx.stroke();
  }
  if (still) return;

  if (t <= 1 && length >= 3) {
    const head = along(curve, t);
    const tail = Math.min(t, .38, 94 / length);
    // Short line segments retain the curvature and taper even on a tight zoom.
    let previous = along(curve, t - tail);
    for (let i = 1; i <= 18; i++) {
      const weight = i / 18;
      const next = along(curve, t - tail * (1 - weight));
      ctx.beginPath();
      ctx.moveTo(previous.x, previous.y);
      ctx.lineTo(next.x, next.y);
      ctx.globalAlpha = weight * weight;
      ctx.lineWidth = (.6 + 2.1 * weight) * unit;
      ctx.stroke();
      previous = next;
    }
    const glow = ctx.createRadialGradient(head.x, head.y, 0, head.x, head.y, 10 * unit);
    glow.addColorStop(0, color);
    glow.addColorStop(1, color + "00");
    ctx.fillStyle = glow;
    ctx.fillRect(head.x - unit * 10, head.y - unit * 10, 20 * unit, 20 * unit);
    ctx.fillStyle = "white";
    ctx.beginPath();
    ctx.arc(head.x, head.y, 2.15 * unit, 0, Math.PI * 2);
    ctx.fill();
  } else {
    // Coincident visitor/server coordinates pulse in place instead of inventing a route.
    const age = length < 3 ? progress : (progress - .8) / .2;
    ctx.globalAlpha = (1 - age) * .9;
    ctx.lineWidth = 1.6 * unit;
    ctx.beginPath();
    ctx.arc(to.x, to.y, (6 + age * 17) * unit, 0, Math.PI * 2);
    ctx.stroke();
  }
}

export function drawTrails(ctx: CanvasRenderingContext2D, view: View, routes: Arc[], elapsed: number,
                           pixels: number, color: string, still: boolean) {
  const canvas = ctx.canvas;
  ctx.resetTransform();
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  const scale = canvas.width / WIDTH * view.zoom;
  const unit = WIDTH / (pixels * view.zoom);
  for (const { index, phase } of flights(routes.length, elapsed)) {
    const arc = routes[index];
    for (const offset of arc.wrap ? [0, arc.wrap] : [0]) {
      ctx.setTransform(scale, 0, 0, scale, scale * (offset - view.x), -scale * view.y);
      route(ctx, arc, phase, unit, color, still);
    }
  }
}
