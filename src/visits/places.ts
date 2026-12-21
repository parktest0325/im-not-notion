// B74, B146. Keep the DB country as a filter key even with localized map labels.
import { sources } from "../activity/filters";
import type { VisitQuery, VisitRow } from "../types/generated";
import countries from "./countries.json";
import countryInfo from "./countryInfo.json";

export interface Geography { code: string; name: string; bounds: number[] }
export interface Boundaries { outline: string; divisions: string }
const atlas = new Map<string, Geography>();
for (const [code, { aliases, name, bounds }] of Object.entries(countryInfo)) {
  const item = { code, name, bounds };
  for (const key of [code, name, ...aliases]) atlas.set(key, item);
}
for (const country of countries) {
  const info = atlas.get(country.code) ?? { ...country, bounds: [] };
  for (const key of [country.code, ...country.aliases]) atlas.set(key, info);
}
export const geography = (name: string) => atlas.get(name);
export const countryName = (name?: string) => name ? geography(name)?.name ?? name : "";

const chunks = import.meta.glob<{ default: Record<string, Boundaries> }>("./atlas/*.json");
export async function boundaries(code: string): Promise<Boundaries | undefined> {
  // Only built-in paths are imported. Never fetch map tiles or send coordinates.
  const chunk = chunks[`./atlas/${code[0]}.json`];
  if (!chunk) return;
  return (await chunk()).default[code];
}

// Keep coastlines aligned when looking across a border at high zoom.
// Nearby outlines use the same resolution as the selected map, without their internal divisions.
export async function neighbors(country: Geography) {
  const [l,t,r,b] = country.bounds;
  const w = Math.max(r-l,(b-t)*2,16) * .86;
  const h = w/2;
  const close = [...new Set(atlas.values())].filter(item => {
    const [left,top,right,bottom] = item.bounds;
    return country.code !== item.code && left < r+w && right > l-w && top < b+h && bottom > t-h;
  });
  const result = new Map<string, string>();
  // Very broad views use the existing world map.
  if (w > 490 || close.length > 22) return result;
  await Promise.all(close.map(async item => {
    const shape = await boundaries(item.code).catch(() => undefined);
    if (shape?.outline) result.set(item.code, shape.outline);
  }));
  return result;
}

export function placeName(place: { country?: string; region?: string; city?: string }) {
  return [...new Set([countryName(place.country), place.region, place.city].filter(Boolean))].join(" · ") || "미확인";
}

// B147. Direct navigation and a browser withholding its source cannot be separated.
export function sourceName(key?: string) {
  if (!key || key === "legacy") return "이전 기록";
  if (key === "inn") return "INN";
  if (key === "internal") return "사이트 내부";
  if (key === "direct" || key === "unattributed") return "직접 / 출처 미상";
  // B159. Match the exact hostname used for grouping, including subdomains.
  try { return new URL(key).hostname || key; } catch { return key; }
}

// B154. Preserve a specific external origin. For a known local source use
// its portable filter so the same condition can become a notification.
export function originName(row:VisitRow) {
  const key = row.source_kind;
  return key && ["direct","missing","invalid","withheld"].includes(key)
    ? sources[key as keyof typeof sources] : sourceName(row.referrer);
}

export function referrerAddress(row: VisitRow) {
  return row.referrer?.includes("://") ? row.referrer_url || row.referrer : undefined;
}

export function originFilter(row:VisitRow):Partial<VisitQuery> {
  const key = row.source_kind;
  if (key && ["direct","missing","invalid","withheld","inn"].includes(key)) {
    return {source:key,referrer:undefined};
  }
  return {referrer:row.referrer};
}
