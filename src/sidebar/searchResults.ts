// B46. Keep matching text literal. Svelte renders each fragment as text, never as HTML.
import type { SearchMatch } from "../workspace/contentTree";

export interface ResultGroup {
  path: string;
  name: string;
  directory: string;
  hidden: boolean;
  draft: boolean;
  lock: SearchMatch["lock"];
  expanded: boolean;
  lines: { number: number; text: string; pieces: string[] }[];
}

// Include a little context without letting a long prefix push the first hit off-screen.
function snippet(text: string, pattern: RegExp) {
  const hit = pattern.exec(text);
  if (!hit) return [text];
  const head = text.slice(0, hit.index);
  const prefix = head.length > 7 ? "…" + Array.from(head.slice(-12)).slice(-5).join("") : head;
  const end = hit.index + hit[0].length + 100;
  return (prefix + text.slice(hit.index, end) + (end < text.length ? "…" : "")).split(pattern);
}

export function groupByFile(matches: SearchMatch[], query: string): ResultGroup[] {
  if (!query) return [];
  const pattern = new RegExp("(" + query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + ")", "iu");
  const files = new Map<string, ResultGroup>();
  for (const { file_path: path, is_hidden, is_draft, lock, line_num, line_text } of matches) {
    let file = files.get(path);
    if (!file) {
      const slash = path.lastIndexOf("/");
      file = {
        path, name: path.slice(slash + 1), directory: path.slice(1, slash),
        hidden: is_hidden, draft: is_draft, lock, expanded: true, lines: [],
      };
      files.set(path, file);
    }
    file.lines.push({ number: line_num, text: line_text, pieces: snippet(line_text, pattern) });
  }
  return [...files.values()];
}
