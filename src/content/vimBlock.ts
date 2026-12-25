// B178. Visual Block operates in display columns. Source offsets are UTF-16,
// so convert only at cell boundaries (including tabs, Hangul and inline images).
import { findClusterBreak, type Line } from "@codemirror/state";

export type BlockRow = { source: Line; text: string; raw: (index: number) => number; emptyFence?: boolean };
export type Rectangle = { first: number; last: number; left: number; right: number };
export type RegisterText = { text: string; linewise: boolean; blockwise?: boolean; width?: number };
export type EditKey = "d" | "x" | "c" | "I" | "A";
export type EditPlan = {
  changes: { from: number; to: number; insert: string }[];
  cursor: number;
  replaced?: RegisterText;
  deleted?: RegisterText;
  insertAt?: number[];
};

export type TextTarget = { from: number; to: number; linewise: boolean; lastRow: number; removed: string };

const wide = /[\p{Ideographic}\p{Script=Hangul}\p{Script=Hiragana}\p{Script=Katakana}\p{Emoji_Presentation}\u3000-\u303f\uff01-\uff60\uffe0-\uffe6\ufe0f]/u;
function width(text: string, from: number, to: number, column: number) {
  if (text[from] === "\t") return 4 - column % 4;
  if (to === from + 1 && text.charCodeAt(from) < 128) return 1;
  return wide.test(text.slice(from, to)) ? 2 : 1;
}

export function displayColumn(text: string, index = text.length) {
  index = Math.min(index, text.length);
  let column = 0;
  for (let at = 0; at < index;) {
    const next = findClusterBreak(text, at);
    column += width(text, at, next, column);
    at = next;
  }
  return column;
}

export function indexAtColumn(text: string, target: number) {
  let column = 0, at = 0;
  while (at < text.length) {
    const next = findClusterBreak(text, at);
    column += width(text, at, next, column);
    if (column > target) break;
    at = next;
  }
  return at;
}

export function cellColumns(text: string, index: number) {
  const left = displayColumn(text, index);
  return { left, right: left + (index >= text.length ? 1 : width(text, index, findClusterBreak(text, index), left)) };
}

// A partially selected tab or double-width glyph contributes spaces. The
// untouched cells on either side are restored when the block is replaced.
export function columnSlice(row: BlockRow, left: number, right: number, capture = true) {
  const { text, raw, source } = row;
  let at = 0, col = 0;
  while (at < text.length && col < left) {
    const next = findClusterBreak(text, at);
    const end = col + width(text, at, next, col);
    if (end > left) break;
    col = end;
    at = next;
  }
  const start = at, startCol = col;
  let value = "";
  // An insertion inside a wide character pads up to the requested column
  // and keeps the glyph intact. A tab can be split into equivalent spaces.
  while (at < text.length && col < right && (left !== right || text[at] === "\t")) {
    const next = findClusterBreak(text, at);
    const end = col + width(text, at, next, col);
    if (capture) {
      value += col < left || end > right
        ? " ".repeat(Math.max(0, Math.min(right, end) - Math.max(col, left)))
        : source.text.slice(raw(at), raw(next));
    }
    col = end;
    at = next;
  }
  return { start, end: at, from: source.from + raw(start), to: source.from + raw(at), value,
    prefix: capture ? " ".repeat(Math.max(0, left - startCol)) : "",
    suffix: capture ? " ".repeat(Math.max(0, col - right)) : "", short: at === text.length && col < left,
    width: Math.max(0, Math.min(col, right) - left) };
}

export function yankBlock(rect: Rectangle, read: (n: number) => BlockRow): RegisterText {
  const parts: string[] = [];
  const short: number[] = [];
  const toEnd = rect.right === Infinity;
  let width = toEnd ? 0 : rect.right - rect.left;
  for (let n = rect.first; n <= rect.last; n++) {
    const slice = columnSlice(read(n), rect.left, rect.right);
    if (slice.short) short.push(parts.length);
    parts.push(slice.value);
    width = Math.max(width, slice.width);
  }
  // Vim distinguishes rows that end before the left edge from those that
  // end exactly at it. Only the former contribute an entire row of spaces.
  for (const i of short) parts[i] = " ".repeat(width + Number(toEnd));
  return { text: parts.join("\n"), linewise: false, blockwise: true, width };
}

// Source offsets vary between rows, even for a visually rectangular selection.
// Each insertion cursor is relative to the document *after* the cuts and pads.
export function blockEdit(rect: Rectangle, read: (n: number) => BlockRow, key: EditKey): EditPlan {
  const cutting = key !== "I" && key !== "A";
  const changes: EditPlan["changes"] = [];
  const cursors: number[] = [];
  let delta = 0;
  for (let n = rect.first; n <= rect.last; n++) {
    const line = read(n);
    const left = key === "A" ? (rect.right === Infinity ? displayColumn(line.text) : rect.right) : rect.left;
    const cut = columnSlice(line, left, cutting ? rect.right : left);
    // I and c skip rows ending before the rectangle. A extends them.
    if (cut.short && key !== "A") continue;
    const from = line.emptyFence ? line.source.to : cut.from;
    const to = Math.max(from, cut.to);
    const prefix = (line.emptyFence && key !== "d" && key !== "x" ? "\n" : "") + cut.prefix;
    const insert = prefix + cut.suffix;
    cursors.push(from + delta + prefix.length);
    if (from !== to || insert) {
      changes.push({ from, to, insert });
      delta += insert.length - (to - from);
    }
  }
  return { changes, cursor: cursors[0] ?? read(rect.first).source.to,
    insertAt: key === "d" || key === "x" ? undefined : cursors,
    deleted: cutting ? yankBlock(rect, read) : undefined };
}

// A block put is one CodeMirror transaction. Repeated puts duplicate each
// row horizontally. Extend short lines and create missing rows at EOF.
export function blockPut(
  read: (n: number) => BlockRow, rowCount: number, first: number, left: number,
  register: RegisterText, count: number, after: boolean, replace?: Rectangle, selection?: TextTarget,
): EditPlan {
  const changes: EditPlan["changes"] = [];
  const replaced = !after ? undefined : replace ? yankBlock(replace, read) : selection ?
    { text: selection.removed, linewise: selection.linewise } : undefined;
  // A block put over Visual Line replaces whole lines. Over Visual character
  // mode only the first piece replaces the selection, and the remaining
  // pieces start in the same column on subsequent rows.
  if (selection?.linewise) {
    const { from, to } = selection;
    const insert = (register.text + "\n").repeat(count).slice(0, -1);
    return { changes: [{ from, to, insert }], cursor: from, replaced };
  }
  const selected = replace ? replace.last - first + 1 : 0;
  const parts = register.linewise ? [] : register.text.split("\n");
  const fill = !register.blockwise && parts.length === 1;
  const height = Math.max(selected, parts.length);
  let cursor = 0, extra = "";
  for (let i = 0; i < height; i++) {
    const n = (selection?.lastRow ?? first) + i;
    const line = n < rowCount ? read(n) : undefined;
    const piece = parts[fill ? 0 : i];
    const cut = line && columnSlice(line, left, i < selected ? replace!.right : left);
    const pad = " ".repeat(Math.max(0, (register.width ?? 0) - displayColumn(piece ?? "")));
    const inserted = piece === undefined ? "" :
      (piece + pad).repeat(count - 1) + piece + (line && cut!.to < line.source.to ? pad : "");
    if (i === 0 && selection) {
      cursor = selection.from;
      changes.push({ from: cursor, to: selection.to, insert: inserted });
      continue;
    }
    if (!line || !cut) {
      extra += "\n" + " ".repeat(left) + inserted;
      continue;
    }
    const prefix = inserted || cut.from !== cut.to ? cut.prefix : "";
    const from = line.emptyFence ? line.source.to : cut.from;
    const padding = (line.emptyFence && inserted ? "\n" : "") + prefix;
    if (i === 0) cursor = from + padding.length;
    if (inserted || cut.from !== cut.to) {
      changes.push({ from, to: Math.max(from, cut.to), insert: padding + inserted + cut.suffix });
    }
  }
  if (extra) {
    const at = read(rowCount - 1).source.to;
    changes.push({ from: at, to: at, insert: extra });
  }
  // A linewise register replaces the rectangle with whole lines before or
  // after the affected rows, leaving unselected columns in place.
  if (replace && register.linewise) {
    const at = after ? read(replace.last).source.to : read(first).source.from;
    const text = register.text.repeat(count);
    const insert = after ? "\n" + text.slice(0, -1) : text;
    cursor = at + (after ? 1 + changes.reduce((delta, c) => delta + c.insert.length - (c.to - c.from), 0) : 0);
    const change = { from: at, to: at, insert };
    if (after) changes.push(change);
    else changes.unshift(change);
  }
  return { changes, cursor, replaced };
}
