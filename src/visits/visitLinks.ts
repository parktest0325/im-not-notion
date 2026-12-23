// B169. Only the two fixed browser destinations can be opened from a report.
import type { VisitRow } from "../types/generated";

export function ipLookup(ip?: string) {
  if (!ip || !/^[a-fA-F0-9:.]+$/.test(ip)) return;
  try {
    if (ip.includes(":")) {
      // Brackets make URL parse this as an IPv6 literal, never a hostname or port.
      new URL("https://[" + ip + "]/");
    } else if (!/^\d{1,3}(\.\d{1,3}){3}$/.test(ip) || new URL("https://" + ip).hostname !== ip) {
      return;
    }
    return "https://ipinfo.io/" + ip;
  } catch { return; }
}

function webAddress(value?: string) {
  if (!value || !/^https?:\/\//i.test(value)) return;
  try {
    const url = new URL(value);
    if (!url.username && !url.password && url.hostname) return url;
  } catch { return; }
}

export function googleSearch(row: VisitRow) {
  if (row.source_kind && row.source_kind !== "external") return;
  const origin = webAddress(row.referrer);
  if (!origin) return;
  const detail = webAddress(row.referrer_url);
  // Prefer the saved path only when it belongs to the displayed domain. Never
  // forward the original URL, credentials, port, query parameters or fragment.
  const page = detail?.hostname === origin.hostname ? detail : origin;
  let path = page.pathname === "/" ? "" : page.pathname;
  try { path = decodeURI(path); } catch { /* Keep a malformed path as literal search text. */ }
  return "https://www.google.com/search?q=" + encodeURIComponent(origin.hostname + path);
}

export function article(row: VisitRow) {
  // Home, guestbook and section lists have no Markdown file.
  return row.path && row.kind !== "page" && (row.post_id || row.title) &&
    /^\/[^/]+\/[^/]/.test(row.path) ? row : undefined;
}
