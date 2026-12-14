// B53, CMS-20. CodeMirror offsets count UTF-16 units with one position per line
// break. The stored file and the agent use byte offsets in the original UTF-8.
import type { ChangeSet } from "@codemirror/state";

export type Edit = [from: number, to: number, insert: string];
export type DocumentChanges = { edits: Edit[]; input: string };

const encoder = new TextEncoder();
const size = (value: string) => encoder.encode(value).length;
const splitsPair = (value: string, index: number) =>
  index > 0 && index < value.length &&
  value.charCodeAt(index - 1) >= 0xd800 && value.charCodeAt(index - 1) <= 0xdbff &&
  value.charCodeAt(index) >= 0xdc00 && value.charCodeAt(index) <= 0xdfff;

// Also shrink replacements of a whole selection (e.g. a generated properties edit).
function replacement(old: string, next: string, offset: number): Edit {
  let from = 0, end = 0;
  const limit = Math.min(old.length, next.length);
  while (from < limit && old[from] === next[from]) from++;
  if (splitsPair(old, from) || splitsPair(next, from)) from--;
  while (end < limit - from && old[old.length - end - 1] === next[next.length - end - 1]) end++;
  if (splitsPair(old, old.length - end) || splitsPair(next, next.length - end)) end--;
  return [
    offset + size(old.slice(0, from)),
    offset + size(old.slice(0, old.length - end)),
    next.slice(from, next.length - end),
  ];
}

export function encodeChanges(base: string, changes: ChangeSet, edited: string): DocumentChanges {
  const ending = base.includes("\r\n") ? "\r\n" : "\n";
  let pos = 0, raw = 0, offset = 0;
  let aligned = true;
  const parts: string[] = [];
  const edits: Edit[] = [];
  function consume(until: number) {
    const start = raw;
    while (pos < until) {
      if (base[raw] === "\r" && base[raw + 1] === "\n") raw++;
      raw++;
      pos++;
    }
    if (splitsPair(base, raw)) aligned = false;
    return base.slice(start, raw);
  }

  changes.iterChanges((from, to, _newFrom, _newTo, insert) => {
    const unchanged = consume(from);
    const old = consume(to);
    const next = insert.sliceString(0, insert.length, ending);
    parts.push(unchanged, next);
    offset += size(unchanged);
    if (old !== next) edits.push(replacement(old, next, offset));
    offset += size(old);
  });
  parts.push(base.slice(raw));
  const input = parts.join("");
  if (input.replace(/\r\n/g, "\n") !== edited) {
    throw new Error("저장할 변경분과 편집 내용이 일치하지 않습니다. 편집본을 보관하고 다시 열어 주세요.");
  }
  // A programmatic replacement can split two emoji after their shared high surrogate.
  if (!aligned) return { input, edits: input === base ? [] : [replacement(base, input, 0)] };
  return { input, edits };
}
