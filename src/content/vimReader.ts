// B177. A read cursor in the rendered document. Only entering the editor creates
// a CodeMirror view, attaches Vim's keymap and starts the save timer.
import { Text as DocumentText, countColumn, findClusterBreak, findColumn, type Line } from "@codemirror/state";
import { get } from "svelte/store";
import { resolvedMap } from "../shortcut";
import { controlV, defaultOwner, imeCommand, loadVim, vimReading, vimRuntime, vimSettings } from "./vimSettings";
import { lineHighlight, motionRange, readRange, rowHighlight, visualEdit, visualPut, yankSource, type ReadCell, type ReadRange, type SelectionCommand } from "./vimReadSelection";
import { blockEdit, blockPut, cellColumns, columnSlice, displayColumn, indexAtColumn, yankBlock, type Rectangle } from "./vimBlock";
import { codeFences, previewLine } from "./codeFences";

export type ReaderCommand = "i" | "o" | "O" | ":" | "/" | "?" | SelectionCommand;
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

  function cellRange(index: number): { range: Range; image: boolean } | undefined {
    if (index && index === text.length) {
      const tail = cellRange(last);
      if (tail) tail.range.collapse(false);
      return tail;
    }
    const start = runs.find(run => run.end > index);
    if (!start) return;
    const range = document.createRange();
    if (start.node instanceof HTMLImageElement) {
      range.selectNode(start.node);
      return { range, image: true };
    }
    const end = text ? next(index) : 1;
    const finish = runs.find(run => run.end >= end);
    if (!finish || !(finish.node instanceof Text)) return;
    range.setStart(start.node, index - start.at);
    range.setEnd(finish.node, end - finish.at);
    return { range, image: false };
  }

  function measure(index: number) {
    if (index && index === text.length) {
      const box = cellRange(last)?.range.getBoundingClientRect();
      if (box) return { rect: new DOMRect(box.right, box.y, 0, box.height), image: false };
    }
    const cell = cellRange(index);
    return cell && { rect: cell.range.getBoundingClientRect(), image: cell.image };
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

  return { element, source, text, raw, visible, prev, next, last, first, measure, cellRange, hit, emptyFence };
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
  // B178. Keep read-only movements and yanks in the preview. Only a put or
  // an explicit editor command needs an editable document and its save timer.
  const highlight = lineHighlight(rows);
  let mark: ReadCell | undefined;
  let linewise = false, blockwise = false, toEnd = false;
  let pendingY: number | undefined;
  let textSelection: Range | undefined;
  let paintBlockRows: ReturnType<typeof rowHighlight> | undefined;
  let lastBlock: Rectangle | undefined;
  let feedback: number | undefined;
  let destroyed = false;

  function cell(n = rowIndex, at = index): ReadCell {
    const current = n === rowIndex ? row : read(n);
    const start = current.source.from;
    // An empty block has one placeholder representing both delimiters.
    return { row: n, index: at, from: start + current.raw(at), newline: at === current.text.length && !current.emptyFence,
      to: current.emptyFence ? doc.line(current.source.number + 1).to : start + current.raw(current.next(at)) };
  }

  function status(detail = "", transient = false) {
    window.clearTimeout(feedback);
    const mode = !mark ? "READ" : blockwise ? "VISUAL BLOCK" : linewise ? "VISUAL LINE" : "VISUAL";
    vimReading.set({ mode, detail });
    if (transient) feedback = window.setTimeout(() => status(), 1500);
  }

  function clearText() {
    const selection = window.getSelection();
    if (textSelection && selection?.rangeCount && selection.getRangeAt(0) === textSelection) {
      selection.removeAllRanges();
    }
    textSelection = undefined;
  }

  function cancelSelection() {
    if (mark && index > row.last) {
      index = row.last;
      mark = undefined;
      show(false);
    }
    if (blockwise) goal = countColumn(row.text, 4, index);
    mark = undefined;
    linewise = blockwise = toEnd = false;
    highlight();
    clearText();
    clearBlock();
    status();
  }

  function columns(point: ReadCell) {
    const line = point.row === rowIndex ? row : read(point.row);
    if (!line.text && !blockwise) return { left: 0, right: 0 };
    return cellColumns(line.text, point.index);
  }

  function rectangle(start: ReadCell, head: ReadCell): Rectangle {
    const a = columns(start), b = columns(head);
    return { first: Math.min(start.row, head.row), last: Math.max(start.row, head.row),
      left: Math.min(a.left, b.left), right: toEnd ? Infinity : Math.max(a.right, b.right) };
  }

  function clearBlock() {
    if (!paintBlockRows) return;
    paintBlockRows();
    CSS.highlights?.delete("inn-vim-block");
    paintBlockRows = lastBlock = undefined;
  }

  function blockHighlight(rect: Rectangle) {
    const ranges = new Map<number, Range>();
    const layer = typeof Highlight === "undefined" ? undefined : new Highlight();
    if (layer) CSS.highlights.set("inn-vim-block", layer);
    return rowHighlight(n => {
      const line = n === rowIndex ? row : read(n);
      const cut = columnSlice(line, rect.left, rect.right, false);
      if (cut.start === cut.end) return;
      const start = line.cellRange(cut.start)?.range;
      const end = line.cellRange(line.prev(cut.end))?.range;
      if (!start || !end) return;
      start.setEnd(end.endContainer, end.endOffset);
      ranges.set(n, start);
      layer?.add(start);
      for (const image of rows[n].querySelectorAll("img")) {
        if (start.intersectsNode(image)) image.dataset.vimBlock = "";
      }
    }, n => {
      const range = ranges.get(n);
      if (!range) return;
      layer?.delete(range);
      ranges.delete(n);
      for (const image of rows[n].querySelectorAll<HTMLImageElement>("[data-vim-block]")) delete image.dataset.vimBlock;
    });
  }

  function showBlock(rect: Rectangle) {
    if (lastBlock && (lastBlock.left !== rect.left || lastBlock.right !== rect.right)) clearBlock();
    paintBlockRows ??= blockHighlight(rect);
    paintBlockRows(rect.first, rect.last);
    lastBlock = rect;
    const size = rect.last - rect.first + 1;
    status(size + "줄 × " + (toEnd ? "끝" : (rect.right - rect.left) + "열"));
  }

  function showSelection() {
    if (!mark) return;
    clearText();
    const head = cell();
    if (blockwise) {
      highlight();
      return showBlock(rectangle(mark, head));
    }
    clearBlock();
    const [first, last] = head.from < mark.from ? [head, mark] : [mark, head];
    if (linewise) {
      highlight(first.row, last.row);
      status((last.row - first.row + 1) + "줄 선택");
      return;
    }
    highlight();
    const glyph = (point: ReadCell) => (point.row === rowIndex ? row : read(point.row)).cellRange(point.index);
    const start = glyph(first)?.range, end = glyph(last)?.range;
    if (start && end) {
      start.setEnd(end.endContainer, end.endOffset);
      const selection = window.getSelection();
      selection?.removeAllRanges();
      selection?.addRange(start);
      textSelection = start;
    }
    status();
  }

  function withVim(run: (runtime: NonNullable<typeof vimRuntime>) => void) {
    if (vimRuntime) return run(vimRuntime);
    // The first document can win the race with the optional engine preload.
    void loadVim().then(runtime => {
      if (!destroyed && root.isConnected) run(runtime);
    }, () => { if (!destroyed) status("Vim을 불러오지 못했습니다", true); });
  }

  function yank(range: ReadRange, lines: number) {
    const text = yankSource(doc, range);
    if (mark) {
      cancelSelection();
      locate(range.from);
      show(true);
    }
    if (!text) return;
    withVim(runtime => {
      runtime.yank({ text, linewise: range.linewise });
      status(range.linewise ? lines + "줄 복사됨" : "복사됨", true);
    });
  }

  function copyBlock(rect: Rectangle) {
    const value = yankBlock(rect, read);
    cancelSelection();
    select(rect.first);
    index = Math.min(row.last, indexAtColumn(row.text, rect.left));
    show(true);
    if (value.text) withVim(runtime => {
      runtime.yank(value);
      status((rect.last - rect.first + 1) + "줄 블록 복사됨", true);
    });
  }

  function visualRange(start: ReadCell, head: ReadCell) {
    const range = readRange(doc, start, head, linewise);
    if (!linewise && (head.from >= start.from ? head : start).newline && range.to < doc.length) range.to++;
    return range;
  }

  function put(key: "p" | "P", times: number) {
    const here = cell();
    const selection = mark && visualRange(mark, here);
    const rect = mark && blockwise ? rectangle(mark, here) : undefined;
    const target = row;
    withVim(runtime => {
      const register = runtime.pasteRegister();
      if (!register.text) return status("복사한 내용 없음", true);
      if (times > 1 && register.text.length * times > 16 * 1024 * 1024) {
        return status("붙여넣기 반복 횟수를 줄여 주세요", true);
      }
      if (rect || register.blockwise) {
        const firstCell = mark && mark.from < here.from ? mark : here;
        const col = columns(firstCell);
        const first = rect?.first ?? firstCell.row;
        const left = rect?.left ?? (!selection && key === "p" ? col.right : col.left);
        const text = !rect && selection && mark
          ? { ...selection, lastRow: Math.max(mark.row, here.row), removed: yankSource(doc, selection) } : undefined;
        const plan = blockPut(read, rows.length, first, left, register, times, key === "p", rect, text);
        if (plan.changes.length) edit(plan.changes[0].from, rows[first], { plan });
        return;
      }
      if (selection) {
        const plan = visualPut(doc, selection, register, times, key === "p");
        edit(selection.from, rows[Math.min(mark?.row ?? here.row, here.row)], { plan });
        return;
      }
      // Vim advances a single UTF-16 unit for p. P at the next cell boundary
      // also works for an entire picture, a surrogate pair or a joined emoji.
      const character = !register.linewise;
      const afterCell = character && key === "p" && here.to - here.from !== 1;
      const emptyFence = character && target.emptyFence;
      const anchor = emptyFence ? target.source.to :
        (afterCell || (target.emptyFence && key === "p") ? here.to : here.from);
      edit(anchor, target.element, { key: afterCell ? "P" : key, count: times, emptyFence });
    });
  }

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
    if (!vertical) goal = blockwise ? displayColumn(row.text, index) : countColumn(row.text, 4, index);
    const offset = row.raw(index);
    report({ anchor: row.source.from + offset, line: row.source.number,
      column: countColumn(row.source.text, 4, offset) + 1 });
    showSelection();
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
    if (mark) cancelSelection();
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
    pendingY = undefined;
    count = 0;
    cancelSelection();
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

  function move(key: string, times: number, destination: number, yanking: boolean) {
    let vertical = false;
    switch (key) {
      case "h": case "ArrowLeft":
        for (let i = 0; i < times && index > 0; i++) index = row.prev(index);
        break;
      case "l": case "ArrowRight":
        for (let i = 0; i < times && index < (mark || yanking ? row.text.length : row.last); i++) index = row.next(index);
        break;
      case "j": case "ArrowDown": case "k": case "ArrowUp":
        vertical = true;
        select(rowIndex + (key === "j" || key === "ArrowDown" ? times : -times));
        index = toEnd ? (mark ? row.text.length : row.last) : blockwise ? indexAtColumn(row.text, goal)
          : Math.min(mark ? row.text.length : row.last, findColumn(row.text, goal, 4));
        break;
      case "w": case "b": case "e":
        for (let i = 0; i < times; i++) word(key);
        break;
      case "0": case "Home": index = 0; break;
      case "^": index = row.first; break;
      case "$": case "End":
        if (times > 1) select(rowIndex + times - 1);
        index = mark ? row.text.length : row.last;
        break;
      case "g": case "G":
        locate(doc.line(Math.min(destination, doc.lines)).from);
        index = row.first;
        break;
      default: return false;
    }
    return vertical ? "vertical" : "moved";
  }

  function keydown(event: KeyboardEvent) {
    if (event.isComposing || event.altKey || event.metaKey || event.defaultPrevented) return;
    const ctrlV = controlV(event);
    if (event.ctrlKey && (!ctrlV ||
      (get(vimSettings).keys["Ctrl+v"] ?? defaultOwner("Ctrl+v", get(resolvedMap))) !== "vim")) return;
    const key = ctrlV ? "Ctrl+v" : imeCommand(event) ?? event.key;
    if (key === "Shift") return;
    if (key === "Escape") {
      if (mark || pendingY !== undefined || pendingG || count) event.preventDefault();
      reset();
      return;
    }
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
    const times = Math.min(99999, (count || 1) * (pendingY || 1));
    const destination = count || pendingY ? times : (gg ? 1 : doc.lines);
    const yanking = pendingY !== undefined;
    const prefix = count;
    count = 0;
    pendingY = undefined;
    if (yanking) status();
    if (key === "y" || key === "Y") {
      event.preventDefault();
      if (mark && blockwise) {
        copyBlock(rectangle(mark, cell()));
      } else if (mark) {
        yank(visualRange(mark, cell()), Math.abs(rowIndex - mark.row) + 1);
      } else if (yanking || key === "Y") {
        const last = Math.min(rows.length - 1, rowIndex + times - 1);
        yank(readRange(doc, cell(), cell(last, 0), true), last - rowIndex + 1);
      } else {
        pendingY = prefix;
        status((times > 1 ? String(times) : "") + "y");
      }
      return;
    }
    const start = yanking ? cell() : undefined;
    const moved = move(key, times, destination, yanking);
    if (moved) {
      event.preventDefault();
      if (!start && moved !== "vertical") toEnd = key === "$" || key === "End";
      if (start) {
        const end = cell();
        const range = motionRange(doc, start, end, key, index === row.last && rowIndex === rows.length - 1);
        const first = start.from <= end.from ? start : end;
        select(first.row);
        index = first.index;
        if (first === end) show(true);
        if (range) yank(range, Math.abs(end.row - start.row) + 1);
      } else show(true, moved === "vertical");
      return;
    }
    if (yanking) return;
    if (key === "V" || key === "v" || key === "Ctrl+v") {
      event.preventDefault();
      if (mark && linewise === (key === "V") && blockwise === ctrlV) return cancelSelection();
      mark ??= cell();
      linewise = key === "V";
      blockwise = ctrlV;
      if (blockwise) toEnd = false;
      goal = blockwise ? displayColumn(row.text, index) : countColumn(row.text, 4, index);
      window.getSelection()?.removeAllRanges();
      if (linewise && times > 1) {
        select(rowIndex + times - 1);
        index = Math.min(row.last, findColumn(row.text, goal, 4));
      }
      show(true, true);
      return;
    }
    if (key === "p" || key === "P") {
      event.preventDefault();
      put(key, times);
      return;
    }
    if (mark && (key === "o" || key === "O")) {
      event.preventDefault();
      const previous = mark;
      if (blockwise && key === "O") {
        const anchor = read(previous.row);
        const left = columns(previous).left, right = displayColumn(row.text, index);
        mark = cell(previous.row, Math.min(anchor.last, indexAtColumn(anchor.text, right)));
        index = Math.min(row.last, indexAtColumn(row.text, left));
      } else {
        mark = cell();
        select(previous.row);
        index = previous.index;
      }
      toEnd = false;
      show(true);
      return;
    }
    if (mark && (key === "Enter" || key === "I" || key === "A" || key === "d" || key === "x" || key === "c")) {
      event.preventDefault();
      const here = cell();
      const selection = visualRange(mark, here);
      if (key === "Enter") {
        edit(here.from, row.element, { selection: { anchor: mark.from, head: here.from, linewise, blockwise, toEnd } });
      } else {
        const plan = blockwise ? blockEdit(rectangle(mark, here), read, key)
          : visualEdit(doc, selection, key, mark.from, here.from);
        edit(selection.from, rows[Math.min(mark.row, rowIndex)], { plan });
      }
      return;
    }
    switch (key) {
      case "Enter": case ":": case "/": case "?": case "o": case "O":
      case "i": case "a": case "I": case "A": {
        event.preventDefault();
        const insert = key === "a" ? row.next(index) : key === "A" ? row.text.length : key === "I" ? row.first : index;
        const command = key === "Enter" ? undefined : key === "i" || key === "a" || key === "I" || key === "A"
          ? row.emptyFence ? "o" : "i" : key;
        edit(row.source.from + row.raw(insert), row.element, command);
        return;
      }
    }
  }

  function refresh() {
    row = read(rowIndex);
    clearBlock();
    showSelection();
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
    line(number: number) { reset(); locate(doc.line(Math.min(number, doc.lines)).from); show(false); },
    destroy() {
      destroyed = true;
      reset();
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
