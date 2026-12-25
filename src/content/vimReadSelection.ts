// B178. Positions in the preview represent a whole visible cell. The end is
// exclusive in Markdown, even when the cell is an image or a composed emoji.
import { findClusterBreak, type Text } from "@codemirror/state";
import type { EditKey, EditPlan, RegisterText } from "./vimBlock";

export type ReadCell = { row: number; index: number; from: number; to: number; newline?: boolean };
export type ReadRange = { from: number; to: number; linewise: boolean };
export type VisualSpan = { anchor: number; head: number; linewise: boolean; blockwise: boolean; toEnd: boolean };
export type SelectionCommand =
  | { key: "p" | "P"; count: number; emptyFence: boolean }
  | { selection: VisualSpan }
  | { plan: EditPlan };

export function readRange(doc: Text, anchor: ReadCell, head: ReadCell, linewise: boolean): ReadRange {
  const from = Math.min(anchor.from, head.from);
  const to = Math.max(anchor.to, head.to);
  return linewise
    ? { from: doc.lineAt(from).from, to: doc.lineAt(to).to, linewise }
    : { from, to, linewise };
}

export function yankSource(doc: Text, range: ReadRange) {
  // The line break belongs to the register even at EOF. Add it explicitly to
  // distinguish a last blank line from a single trailing newline.
  return doc.sliceString(range.from, range.to) + (range.linewise ? "\n" : "");
}

// Changing whole lines keeps a line to type into, even before another
// paragraph. Deleting them also removes one adjacent line break.
export function visualEdit(doc: Text, selection: ReadRange, key: EditKey, anchor: number, head: number): EditPlan {
  let { from, to } = selection;
  if (key === "I" || key === "A") {
    const line = doc.lineAt(head);
    const beginning = head < anchor ? head : doc.lineAt(anchor).from;
    const end = head < anchor ? doc.lineAt(anchor).from : head === line.from ? head :
      line.from + findClusterBreak(line.text, head - line.from);
    const cursor = key === "I" ? beginning : end;
    return { cursor, changes: [], insertAt: [cursor] };
  }
  if (selection.linewise && key !== "c") {
    if (to < doc.length) to++;
    else if (from > 0) from--;
  }
  return { cursor: from, changes: [{ from, to, insert: "" }], deleted: {
    text: yankSource(doc, selection), linewise: selection.linewise },
    insertAt: key === "c" ? [from] : undefined };
}

// Visual p puts the removed text in the unnamed register. Visual P keeps
// the previous register, allowing repeated replacements with the same text.
export function visualPut(doc: Text, selection: ReadRange, register: RegisterText, count: number, after: boolean): EditPlan {
  const { from, to, linewise } = selection;
  let insert = register.text.repeat(count);
  let cursor = from;
  if (linewise) {
    const part = register.linewise ? register.text : register.text + "\n";
    insert = part.repeat(count).slice(0, -1);
  } else if (register.linewise) {
    insert = "\n" + insert;
    cursor++;
  } else if (!insert.includes("\n")) {
    cursor += findClusterBreak(insert, insert.length, false);
  }
  if (linewise || register.linewise) {
    const first = insert.slice(cursor - from).split("\n", 1)[0];
    cursor += Math.max(0, first.search(/\S/));
  }
  const replaced = after ? { text: yankSource(doc, selection), linewise } : undefined;
  return { changes: [{ from, to, insert }], cursor, replaced };
}

// B178. A motion such as yw stops just before the next word, while ye and
// y$ include the final cell. Vertical motions yank whole source lines.
export function motionRange(doc: Text, start: ReadCell, end: ReadCell, key: string, eof = false) {
  switch (key) {
    case "j": case "k": case "ArrowDown": case "ArrowUp":
      return start.row === end.row ? undefined : readRange(doc, start, end, true);
    case "g": case "G":
      return readRange(doc, start, end, true);
    case "e": case "$": case "End":
      return readRange(doc, start, end, false);
    case "l": case "ArrowRight":
      return { from: start.from, to: start.from === end.from ? start.to : end.from, linewise: false };
    case "w":
      // A final w crossing a newline stops at the previous line's end.
      if (end.row > start.row) {
        const line = doc.lineAt(end.from);
        if (!line.text.slice(0, end.from - line.from).trim()) {
          return { from: start.from, to: line.from - 1, linewise: false };
        }
      }
      return { from: start.from, to: eof ? end.to : end.from, linewise: false };
  }
  return { from: Math.min(start.from, end.from), to: Math.max(start.from, end.from), linewise: false };
}

// Mark only the rows that entered or left the selection. A single j in a
// thousand-line selection shouldn't repaint all the preceding lines.
export function rowHighlight(add: (n: number) => void, remove: (n: number) => void) {
  let first = 0, last = -1;
  return (start = 0, end = -1) => {
    for (let n = first; n <= Math.min(last, start - 1); n++) remove(n);
    for (let n = Math.max(first, end + 1); n <= last; n++) remove(n);
    for (let n = start; n <= Math.min(end, first - 1); n++) add(n);
    for (let n = Math.max(start, last + 1); n <= end; n++) add(n);
    first = start;
    last = end;
  };
}

export function lineHighlight(rows: HTMLElement[]) {
  return rowHighlight(
    n => { rows[n].dataset.vimSelected = ""; },
    n => { delete rows[n].dataset.vimSelected; },
  );
}
