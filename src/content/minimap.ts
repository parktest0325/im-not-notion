// B61. Coordinates are CSS pixels. A short document keeps a natural thumbnail
// at the top. Only the vertical scale shrinks when a long one fills the track.
export function minimapLayout(width: number, height: number, textWidth: number, total: number, page: number) {
  const scale = Math.min(0.18, Math.max(0, width - 10) / Math.max(1, textWidth));
  const length = Math.min(height, scale * total);
  const max = Math.max(0, total - page);
  const thumb = Math.min(length, Math.max(Math.min(22, length / 2), length * page / Math.max(1, total)));
  return { scale, length, thumb, travel: length - thumb, max };
}

export type MapLayout = ReturnType<typeof minimapLayout>;

function fraction(value: number, range: number) {
  return range > 0 ? Math.min(1, Math.max(0, value / range)) : 0;
}

export function thumbTop(map: MapLayout, scroll: number) {
  return map.travel * fraction(scroll, map.max);
}

export function scrollAt(map: MapLayout, top: number) {
  return map.max * fraction(top, map.travel);
}
