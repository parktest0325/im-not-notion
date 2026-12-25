// B178. CodeMirror's Vim adapter uses the same UTF-16 offsets on every
// row of a rectangle. Keep Vim's modal state and use display columns for
// selection, copying and replacement in both the editor and preview.
import { EditorSelection, findClusterBreak, type Text } from "@codemirror/state";
import { isolateHistory } from "@codemirror/commands";
import type { EditorView } from "@codemirror/view";
import { getCM, Vim, type Pos, type vimState } from "@replit/codemirror-vim";
import { addToast } from "../stores";
import {
  blockEdit, blockPut, cellColumns, columnSlice, displayColumn, indexAtColumn, yankBlock,
  type EditPlan, type Rectangle, type RegisterText,
} from "./vimBlock";
import { visualEdit, visualPut, yankSource, type ReadRange, type VisualSpan } from "./vimReadSelection";

// The adapter replaces keyBuffer on a write, so a new register value never
// inherits the width of the previous one.
const widths = new WeakMap<string[], number>();
export function yank({ text, linewise, blockwise, width }: RegisterText, operation = "yank") {
  const registers = Vim.getRegisterController();
  registers.pushText(undefined, operation, text, linewise, blockwise);
  if (width) widths.set(registers.getRegister().keyBuffer, width);
}

export function pasteRegister(): RegisterText {
  const register = Vim.getRegisterController().getRegister();
  return { text: register.toString(), linewise: register.linewise,
    blockwise: register.blockwise, width: widths.get(register.keyBuffer) };
}

export function applyEdit(view: EditorView, plan: EditPlan) {
  const { changes, cursor, insertAt, replaced, deleted } = plan;
  const cm = getCM(view)!;
  if (cm.state.vim?.visualMode || cm.state.vim?.inputState.keyBuffer.length) {
    Vim.handleKey(cm, "<Esc>", "user");
  }
  if (insertAt?.length) {
    Vim.handleKey(cm, "i", "user");
    cm.state.vim!.wasInVisualBlock = insertAt.length > 1;
  }
  const selection = insertAt?.length
    ? EditorSelection.create(insertAt.map(at => EditorSelection.cursor(at, 1))) : { anchor: cursor };
  view.dispatch({ changes, selection, scrollIntoView: true,
    annotations: isolateHistory.of(insertAt ? "before" : "full"),
    userEvent: insertAt ? "input.type" : deleted ? "delete.selection" : "input.paste" });
  if (deleted) yank(deleted, insertAt ? "change" : "delete");
  if (replaced) {
    const register = Vim.getRegisterController().getRegister();
    register.setText(replaced.text, replaced.linewise, replaced.blockwise);
    if (replaced.width) widths.set(register.keyBuffer, replaced.width);
  }
}

const raw = (index: number) => index;
function sourceRow(doc: Text, n: number) {
  const source = doc.line(n + 1);
  return { source, text: source.text, raw };
}

function rectangle(doc: Text, { anchor, head }: vimState["sel"]): Rectangle {
  const a = cellColumns(doc.line(anchor.line + 1).text, anchor.ch);
  const b = cellColumns(doc.line(head.line + 1).text, head.ch);
  return { first: Math.min(anchor.line, head.line), last: Math.max(anchor.line, head.line),
    left: Math.min(a.left, b.left), right: head.ch === Infinity ? Infinity : Math.max(a.right, b.right) };
}

function range(doc: Text, anchor: number, head: number, linewise: boolean): ReadRange {
  const from = Math.min(anchor, head), last = Math.max(anchor, head);
  const line = doc.lineAt(last);
  if (linewise) return { from: doc.lineAt(from).from, to: line.to, linewise };
  const to = last === line.to ? Math.min(last + 1, doc.length)
    : line.from + findClusterBreak(line.text, last - line.from);
  return { from, to, linewise };
}

// Use Vim to consume counts and update marks. Project the resulting
// selection back onto a different set of source offsets on each line.
const goals = new WeakMap<vimState["sel"], number>();
const arrows: Record<string, string> = { ArrowDown: "j", ArrowUp: "k", ArrowLeft: "h", ArrowRight: "l" };
function moveVisual(view: EditorView, key: string, state: vimState, count: number) {
  const cm = getCM(view)!;
  const { doc } = view.state;
  const start = state.sel?.head && { ...state.sel.head };
  key = arrows[key] ?? key;
  const vertical = key === "j" || key === "k";
  const goal = vertical && start ? goals.get(state.sel) ??
    (state.lastHPos === Infinity ? Infinity : displayColumn(doc.line(start.line + 1).text, start.ch)) : undefined;
  Vim.handleKey(cm, key, "user");
  if (!state.visualMode || state.visualLine) return true;
  const { head } = state.sel;
  const line = doc.line(head.line + 1);
  if (goal !== undefined) {
    head.ch = goal === Infinity && state.visualBlock ? Infinity : indexAtColumn(line.text, goal);
    goals.set(state.sel, goal);
  } else {
    goals.delete(state.sel);
    if (key === "$") head.ch = state.visualBlock ? Infinity : line.length;
    if ((key === "l" || key === "h") && start) {
      let at = Math.min(start.ch, line.length);
      const forward = key === "l";
      for (let i = 0; i < count && (forward ? at < line.length : at > 0); i++) {
        at = findClusterBreak(line.text, at, forward);
      }
      head.ch = at;
    }
  }
  paintVisual(view, state);
  return true;
}

// An inclusive Vim endpoint can be at EOL. Passing it as the end of a
// mouse selection would turn that position into the start of the next row.
export function resumeVisual(view: EditorView, span: VisualSpan) {
  const cm = getCM(view)!;
  Vim.handleKey(cm, span.blockwise ? "<C-v>" : span.linewise ? "V" : "v", "user");
  const state = cm.state.vim!;
  state.sel = { anchor: cm.posFromIndex(span.anchor), head: cm.posFromIndex(span.head) };
  if (span.toEnd) {
    goals.set(state.sel, Infinity);
    if (span.blockwise) state.sel.head.ch = Infinity;
  }
  paintVisual(view, state);
}

function paintVisual(view: EditorView, state: vimState) {
  const cm = getCM(view)!;
  const { doc } = view.state;
  const { anchor, head } = state.sel;
  cm.operation(() => {
    if (cm.curOp) cm.curOp.isVimOp = true;
    if (state.visualBlock) {
      const r = rectangle(doc, state.sel);
      const ranges: { anchor: Pos; head: Pos }[] = [];
      for (let n = r.first; n <= r.last; n++) {
        const cut = columnSlice(sourceRow(doc, n), r.left, r.right, false);
        const a = { line: n, ch: cut.start }, b = { line: n, ch: cut.end };
        ranges.push(head.ch < anchor.ch ? { anchor: b, head: a } : { anchor: a, head: b });
      }
      cm.setSelections(ranges, head.line - r.first);
    } else {
      const a = cm.indexFromPos(anchor), b = cm.indexFromPos(head);
      const { from, to } = range(doc, a, b, state.visualLine);
      cm.setSelection(cm.posFromIndex(a > b ? to : from), cm.posFromIndex(a > b ? from : to));
    }
  });
}

// The adapter keeps the old anchor after a backward yank. Vim leaves the
// cursor at the earlier end, which determines the very next put or motion.
function backwardYank(view: EditorView, key: string, count: number) {
  const cm = getCM(view)!;
  const { doc, selection } = view.state;
  const at = selection.main.head;
  const line = doc.lineAt(at);
  const motion = arrows[key] ?? key;
  let cursor = at;
  if (motion === "k") {
    const target = doc.line(Math.max(1, line.number - count));
    const col = displayColumn(line.text, at - line.from);
    cursor = target.from + Math.min(indexAtColumn(target.text, col), findClusterBreak(target.text, target.length, false));
  } else if (motion === "h") {
    for (let i = 0; i < count && cursor > line.from; i++) {
      cursor = line.from + findClusterBreak(line.text, cursor - line.from, false);
    }
  } else if (motion === "0") cursor = line.from;
  else if (motion === "^") cursor = Math.min(at, line.from + Math.max(0, line.text.search(/\S/)));
  else return false;
  Vim.handleKey(cm, motion, "user");
  if (cursor !== at) view.dispatch({ selection: { anchor: cursor }, scrollIntoView: true });
  return true;
}

export function selectionKey(view: EditorView, key: string, state: vimState) {
  const input = state.inputState;
  // The core keeps digits in keyBuffer until the final key is dispatched.
  // Leave pending operators, named registers and multi-key commands to Vim.
  const prefix = input.keyBuffer.join("");
  if (input.registerName || /\D/.test(prefix) || (prefix && key === "0")) return false;
  const count = Math.min(99999, (Number(prefix) || 1) * (input.getRepeat() || 1));
  if (input.operator) return input.operator === "yank" && backwardYank(view, key, count);
  const visual = state.visualMode;
  if (key === "<C-v>" || (visual && (key in arrows || ["h", "j", "k", "l", "$", "0", "^", "v", "V", "o", "O"].includes(key)))) {
    return moveVisual(view, key, state, count);
  }
  const putting = key === "p" || key === "P";
  if (!putting && (!visual || !["y", "d", "x", "c", "I", "A"].includes(key))) return false;
  const register = putting && pasteRegister();
  if (register && (!register.text || (!visual && !register.blockwise))) return false;
  const cm = getCM(view)!;
  const { doc, selection } = view.state;
  const read = (n: number) => sourceRow(doc, n);
  const anchor = visual ? cm.indexFromPos(state.sel.anchor) : selection.main.head;
  const head = visual ? cm.indexFromPos(state.sel.head) : anchor;
  const rect = state.visualBlock ? rectangle(doc, state.sel) : undefined;
  const selected = range(doc, anchor, head, state.visualLine);
  if (key === "y") {
    const value = rect ? yankBlock(rect, read) : { text: yankSource(doc, selected), linewise: selected.linewise };
    const first = rect && read(rect.first).source;
    const at = rect && first ? first.from + indexAtColumn(first.text, rect.left) : selected.from;
    Vim.handleKey(cm, "<Esc>", "user");
    view.dispatch({ selection: { anchor: at }, scrollIntoView: true });
    yank(value);
    return true;
  }
  if (key === "I" || key === "A" || key === "c" || key === "x" || key === "d") {
    applyEdit(view, rect ? blockEdit(rect, read, key) : visualEdit(doc, selected, key, anchor, head));
    return true;
  }
  if (!register) return false;
  if (count > 1 && register.text.length * count > 16 * 1024 * 1024) {
    addToast("붙여넣기 반복 횟수를 줄여 주세요.", "info");
    Vim.handleKey(cm, "<Esc>", "user");
    return true;
  }
  const after = key === "p";
  if (!rect && !register.blockwise) {
    applyEdit(view, visualPut(doc, selected, register, count, after));
    return true;
  }
  const first = doc.lineAt(selected.from);
  const col = cellColumns(first.text, selected.from - first.from);
  const left = rect?.left ?? (!visual && after && first.length ? col.right : col.left);
  const target = visual && !rect ? { ...selected, lastRow: doc.lineAt(selected.to).number - 1,
    removed: yankSource(doc, selected) } : undefined;
  applyEdit(view, blockPut(read, doc.lines, rect?.first ?? first.number - 1, left, register, count, after, rect, target));
  return true;
}
