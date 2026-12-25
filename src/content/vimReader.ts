// B177. A read cursor in the rendered document. Only entering the editor creates
// a CodeMirror view, attaches Vim's keymap and starts the save timer.
import { Text as DocumentText, countColumn, findClusterBreak, findColumn, type Line } from "@codemirror/state";
import { imeCommand } from "./vimSettings";
import { codeFences, previewLine } from "./codeFences";

export type ReaderCommand = "i" | "o" | "O" | ":" | "/" | "?";
export type ReaderPosition = { anchor: number; line: number; column: number };
type Run = { node: Text | HTMLImageElement; at: number; end: number; extra: number };

// Highlighting splits a line across text nodes. A picture is one stop in the
// preview, but its whole Markdown token (including attributes) in the source.
function renderedRow(element: HTMLElement, source: Line) {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
  const runs: Run[] = [];
  let text = "";
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!(node instanceof Text || node instanceof HTMLImageElement)) continue;
    const at = text.length;
    text += node instanceof Text ? node.data : "\ufffc";
    const extra = node instanceof HTMLImageElement ? (node.dataset.raw?.length ?? 1) - 1 : 0;
    if (text.length > at) runs.push({ node, at, end: text.length, extra });
  }
  // An empty line is rendered as a space to keep its line box.
  const emptyFence = element.hasAttribute("data-empty-fence");
  if (!source.length || emptyFence) text = "";
  const pictures = runs.filter(run => run.extra);
  function raw(index: number) {
    return index + pictures.reduce((sum, run) => sum + (run.at < index ? run.extra : 0), 0);
  }
  function visible(offset: number) {
    for (const run of pictures) {
      if (offset <= run.at) break;
      offset = Math.max(run.at, offset - run.extra);
    }
    if (offset >= text.length) return last;
    if (offset <= 0) return 0;
    const before = prev(offset);
    return next(before) === offset ? offset : before;
  }
  const next = (index: number) => findClusterBreak(text, index);
  const prev = (index: number) => findClusterBreak(text, index, false);
  const last = prev(text.length);
  const first = Math.max(0, text.search(/\S/));

  function measure(index: number) {
    const start = runs.find(run => run.end > index);
    if (!start) return;
    if (start.node instanceof HTMLImageElement) return { rect: start.node.getBoundingClientRect(), image: true };
    const end = text ? next(index) : 1;
    const finish = runs.find(run => run.end >= end);
    if (!finish || !(finish.node instanceof Text)) return;
    const range = document.createRange();
    range.setStart(start.node, index - start.at);
    range.setEnd(finish.node, end - finish.at);
    return { rect: range.getBoundingClientRect(), image: false };
  }

  function hit(event: MouseEvent) {
    const { clientX: x, clientY: y } = event;
    const picture = runs.find(run => run.node === event.target);
    if (picture) return picture.at;
    if (x <= element.getBoundingClientRect().left + parseFloat(getComputedStyle(element).paddingLeft)) return 0;
    const caret = document.caretPositionFromPoint?.(x, y);
    const range = caret ? null : document.caretRangeFromPoint?.(x, y);
    const run = runs.find(part => part.node === (caret?.offsetNode ?? range?.startContainer));
    if (!run) return last;
    const index = run.at + (caret?.offset ?? range?.startOffset ?? 0);
    // Browsers place a caret *after* the right half of a glyph. A Vim block
    // always selects the glyph under the mouse, on either side of its centre.
    if (index > 0) {
      const before = prev(index);
      const rect = measure(before)?.rect;
      if (rect && x >= rect.left && x < rect.right && y >= rect.top && y <= rect.bottom) return before;
    }
    return Math.min(last, index);
  }

  return { element, source, text, raw, visible, prev, next, last, first, measure, hit, emptyFence };
}

function wordClass(char: string) {
  return !char || /\s/u.test(char) ? 0 : /[\p{L}\p{N}_]/u.test(char) ? 1 : 2;
}

export function vimReader(
  root: HTMLElement, pane: HTMLElement, content: string,
  report: (position: ReaderPosition) => void,
  edit: (anchor: number, element: HTMLElement, key?: ReaderCommand) => void,
) {
  const doc = DocumentText.of(content.split("\n"));
  const rows = Array.from(root.querySelectorAll<HTMLElement>("[data-number]"));
  const read = (n: number) => renderedRow(rows[n], doc.line(Number(rows[n].dataset.number)));
  let rowIndex = 0, index = 0, goal = 0, count = 0, pendingG = false;
  let row = read(0);
  const resize = new ResizeObserver(() => paint(false));
  let active: HTMLElement | undefined;

  function clear() {
    if (!active) return;
    resize.unobserve(active);
    delete active.dataset.vimCursor;
    for (const name of ["x", "y", "w", "h"]) active.style.removeProperty("--read-" + name);
    active = undefined;
  }

  function paint(reveal: boolean) {
    if (!root.isConnected) return;
    const { element } = row;
    if (active !== element) {
      clear();
      active = element;
      resize.observe(element);
    }
    const cell = row.measure(index);
    if (!cell) return;
    const { rect, image } = cell;
    const box = element.getBoundingClientRect();
    element.dataset.vimCursor = image ? "image" : "text";
    element.style.setProperty("--read-x", (rect.left - box.left) + "px");
    element.style.setProperty("--read-y", (rect.top - box.top) + "px");
    element.style.setProperty("--read-w", rect.width + "px");
    element.style.setProperty("--read-h", rect.height + "px");
    if (!reveal) return;
    const viewport = pane.getBoundingClientRect();
    if (rect.top < viewport.top) pane.scrollTop += rect.top - viewport.top - 4;
    else if (rect.bottom > viewport.bottom) pane.scrollTop += rect.bottom - viewport.bottom + 4;
    const code = element.closest<HTMLElement>(".preview-code-block:not(.wrap)");
    if (code) {
      const bounds = code.getBoundingClientRect();
      const left = bounds.left + parseFloat(getComputedStyle(element).paddingLeft);
      if (rect.left < left) code.scrollLeft += rect.left - left;
      else if (rect.right > bounds.right) code.scrollLeft += rect.right - bounds.right + 12;
    }
  }

  function show(reveal: boolean, vertical = false) {
    if (!vertical) goal = countColumn(row.text, 4, index);
    const offset = row.raw(index);
    report({ anchor: row.source.from + offset, line: row.source.number,
      column: countColumn(row.source.text, 4, offset) + 1 });
    paint(reveal);
  }

  function select(n: number) {
    rowIndex = Math.min(rows.length - 1, Math.max(0, n));
    row = read(rowIndex);
  }

  function locate(anchor: number) {
    const source = doc.lineAt(Math.min(anchor, doc.length));
    let n = rows.findIndex(el => Number(el.dataset.number) === source.number);
    if (n === -1) {
      // Only a jump directly to a collapsed delimiter needs the fence map.
      const shown = previewLine(codeFences(content), source.number - 1);
      n = rows.findIndex(el => Number(el.dataset.line) === shown);
    }
    select(n);
    index = row.source.number === source.number ? row.visible(anchor - source.from) : 0;
  }

  let down: { x: number; y: number } | undefined;
  function pointerStart(event: MouseEvent) {
    down = { x: event.clientX, y: event.clientY };
  }
  function click(event: MouseEvent) {
    // WebView2 may still report a Range during the click that clears an old
    // selection. Only ignore a new drag or a Shift-click extending a selection.
    const drag = down && (event.clientX !== down.x || event.clientY !== down.y);
    down = undefined;
    if (event.button !== 0 || event.detail > 1 ||
        ((drag || event.shiftKey) && window.getSelection()?.type === "Range")) return;
    const target = (event.target as Element).closest<HTMLElement>("[data-number]");
    if (!target) return;
    select(rows.indexOf(target));
    index = row.hit(event);
    reset();
    show(false);
  }

  function reset() {
    down = undefined;
    pendingG = false;
    count = 0;
  }

  // Word motions operate on visible rows, never on collapsed fence markers.
  function word(key: "w" | "b" | "e") {
    const forward = key !== "b";
    let kind = wordClass(row.text[index]);
    for (;;) {
      const edge = forward ? index >= row.last : index <= 0;
      if (edge) {
        if (forward ? rowIndex === rows.length - 1 : rowIndex === 0) return;
        select(rowIndex + (forward ? 1 : -1));
        index = forward ? 0 : row.last;
        if (!row.text) return;
      } else index = forward ? row.next(index) : row.prev(index);
      const current = wordClass(row.text[index]);
      if (key === "w" && current && (current !== kind || edge)) return;
      const neighbor = key === "b" ? row.prev(index) : row.next(index);
      if (key !== "w" && current && (neighbor === index || wordClass(row.text[neighbor]) !== current)) return;
      kind = current;
    }
  }

  function keydown(event: KeyboardEvent) {
    if (event.isComposing || event.ctrlKey || event.altKey || event.metaKey || event.defaultPrevented) return;
    const key = imeCommand(event) ?? event.key;
    if (key === "Shift") return;
    const gg = pendingG && key === "g";
    pendingG = false;
    if (/^\d$/.test(key) && (count || key !== "0")) {
      count = Math.min(99999, count * 10 + Number(key));
      event.preventDefault();
      return;
    }
    if (key === "g" && !gg) {
      pendingG = true;
      event.preventDefault();
      return;
    }
    const times = count || 1;
    const destination = count || (gg ? 1 : doc.lines);
    count = 0;
    let vertical = false;
    switch (key) {
      case "h": case "ArrowLeft":
        for (let i = 0; i < times && index > 0; i++) index = row.prev(index);
        break;
      case "l": case "ArrowRight":
        for (let i = 0; i < times && index < row.last; i++) index = row.next(index);
        break;
      case "j": case "ArrowDown": case "k": case "ArrowUp":
        vertical = true;
        select(rowIndex + (key === "j" || key === "ArrowDown" ? times : -times));
        index = Math.min(row.last, findColumn(row.text, goal, 4));
        break;
      case "w": case "b": case "e":
        for (let i = 0; i < times; i++) word(key);
        break;
      case "0": case "Home": index = 0; break;
      case "^": index = row.first; break;
      case "$": case "End": index = row.last; break;
      case "g": case "G":
        locate(doc.line(Math.min(destination, doc.lines)).from);
        index = row.first;
        break;
      case "Enter": case ":": case "/": case "?": case "o": case "O":
      case "i": case "a": case "I": case "A": {
        event.preventDefault();
        const insert = key === "a" ? row.next(index) : key === "A" ? row.text.length : key === "I" ? row.first : index;
        const command = key === "Enter" ? undefined : key === "i" || key === "a" || key === "I" || key === "A"
          ? row.emptyFence ? "o" : "i" : key;
        edit(row.source.from + row.raw(insert), row.element, command);
        return;
      }
      default: return;
    }
    event.preventDefault();
    show(true, vertical);
  }

  function refresh() {
    row = read(rowIndex);
    paint(false);
  }
  root.addEventListener("mousedown", pointerStart);
  root.addEventListener("click", click);
  root.addEventListener("blur", reset);
  root.addEventListener("keydown", keydown);
  root.addEventListener("load", refresh, true);
  return {
    refresh,
    reveal() { paint(true); },
    seek(anchor: number) { locate(anchor); show(true); },
    line(number: number) { locate(doc.line(Math.min(number, doc.lines)).from); show(false); },
    destroy() {
      root.removeEventListener("mousedown", pointerStart);
      root.removeEventListener("click", click);
      root.removeEventListener("blur", reset);
      root.removeEventListener("keydown", keydown);
      root.removeEventListener("load", refresh, true);
      clear();
      resize.disconnect();
    },
  };
}
