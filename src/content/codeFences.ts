// CMS-19 · B52. Preview and editing use zero-based source lines, including metadata.
import { StateField, type EditorState, type Transaction } from "@codemirror/state";
import { Decoration, EditorView, keymap, WidgetType, type DecorationSet } from "@codemirror/view";
import { bodyStart } from "../workspace/frontmatter";

export type CodeFence = { start: number; end: number; closed: boolean };

// CodeMirror's background syntax tree may only cover the viewport. Resolve all
// boundaries before the first layout so a late parse never moves a long article.
export function codeFences(text: string, lines = text.split("\n")): CodeFence[] {
  const blocks: CodeFence[] = [];
  const body = bodyStart(text);
  let offset = 0;
  let opening = "";
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const marker = offset >= body && /^[ \t]*(`{3,}|~{3,})(.*)$/.exec(line);
    offset += line.length + 1;
    if (!marker) continue;
    const [, run, rest] = marker;
    if (!opening) {
      if (run[0] === "`" && rest.includes("`")) continue;
      opening = run;
      blocks.push({ start: i, end: lines.length - 1, closed: false });
    } else if (run.startsWith(opening) && !rest.trim()) {
      const block = blocks[blocks.length - 1];
      block.end = i;
      block.closed = true;
      opening = "";
    }
  }
  return blocks;
}

function blockAt(blocks: CodeFence[], line: number) {
  let lo = 0, hi = blocks.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    const block = blocks[mid];
    if (line < block.start) hi = mid;
    else if (line > block.end) lo = mid + 1;
    else return block;
  }
}

// Hidden marker hits (workspace search or Esc) land on the closest visible row.
export function previewLine(blocks: CodeFence[], line: number) {
  const block = blockAt(blocks, line);
  if (!block?.closed) return line;
  if (block.end === block.start + 1) return block.start;
  return Math.min(block.end - 1, Math.max(block.start + 1, line));
}

class HiddenFence extends WidgetType {
  get estimatedHeight() { return 0; }
  toDOM() {
    const node = document.createElement("div");
    node.style.height = "0";
    node.setAttribute("aria-hidden", "true");
    return node;
  }
}

const hidden = Decoration.replace({ block: true, widget: new HiddenFence() });
const blank = Decoration.replace({});
type Layout = {
  blocks: CodeFence[];
  active?: CodeFence;
  folded: DecorationSet;
  decorations: DecorationSet;
};

function foldedMarkers(state: EditorState, blocks: CodeFence[]) {
  const ranges = [];
  for (const block of blocks) {
    if (!block.closed) continue;
    const open = state.doc.line(block.start + 1);
    const close = state.doc.line(block.end + 1);
    // An empty pair needs one clickable row. Incomplete fences stay editable.
    const first = block.end === block.start + 1 ? blank : hidden;
    ranges.push(first.range(open.from, open.to), hidden.range(close.from, close.to));
  }
  return Decoration.set(ranges);
}

function layout(state: EditorState, previous?: Layout): Layout {
  const blocks = previous?.blocks ?? codeFences(state.doc.toString());
  const active = blockAt(blocks, state.doc.lineAt(state.selection.main.head).number - 1);
  if (previous && previous.active === active) return previous;

  // Reuse the fully folded set across cursor moves. Only the active block's
  // two replacements are filtered out, regardless of how long the article is.
  const folded = previous?.folded ?? foldedMarkers(state, blocks);
  const decorations = active?.closed ? folded.update({
    filterFrom: state.doc.line(active.start + 1).from,
    filterTo: state.doc.line(active.end + 1).to,
    filter: () => false,
  }) : folded;
  return { blocks, active, folded, decorations };
}

// A direct decoration source is required for block replacements that change height.
export const fenceLayout = StateField.define<Layout>({
  create: state => layout(state),
  update(value, tr) {
    if (tr.docChanged) return layout(tr.state);
    return tr.selection ? layout(tr.state, value) : value;
  },
  provide: field => EditorView.decorations.from(field, value => value.decorations),
});

export function inCodeFence(state: EditorState, pos: number) {
  return !!blockAt(state.field(fenceLayout).blocks, state.doc.lineAt(pos).number - 1);
}

// Never join a paragraph to an invisible delimiter with one keypress. Moving
// the cursor onto the marker first also makes the next edit undoable as usual.
function revealNeighbor(view: EditorView, direction: -1 | 1) {
  const { state } = view;
  const { main, ranges } = state.selection;
  if (ranges.length !== 1 || !main.empty) return false;
  const line = state.doc.lineAt(main.head);
  if (main.head !== (direction < 0 ? line.from : line.to)) return false;
  const { active, blocks } = state.field(fenceLayout);
  const next = blockAt(blocks, line.number - 1 + direction);
  if (!next?.closed || next === active) return false;
  view.dispatch({ selection: { anchor: main.head + direction }, userEvent: "select", scrollIntoView: true });
  return true;
}

export const fenceKeys = keymap.of([
  { key: "Backspace", run: view => revealNeighbor(view, -1) },
  { key: "Delete", run: view => revealNeighbor(view, 1) },
]);

// CodeMirror normally anchors to glyph bounds. Match the top of the source row
// in both directions, including the editor padding and the font's line spacing.
export function rowOffset(view: EditorView, pos: number) {
  return view.lineBlockAt(pos).top + view.documentPadding.top - view.scrollDOM.scrollTop;
}

export const anchorSourceRow = EditorView.scrollHandler.of((view, range, { y, yMargin }) => {
  if (y !== "start") return false;
  view.scrollDOM.scrollTop += rowOffset(view, range.head) - yMargin;
  return true;
});

// Keep the destination under the pointer as its opening marker appears. Keyboard
// navigation gets the same treatment when the destination is already on screen.
export function dispatchWithFences(transactions: readonly Transaction[], view: EditorView) {
  const tr = transactions[0];
  if (transactions.length === 1 && tr.selection?.main.empty && !tr.docChanged &&
      tr.isUserEvent("select") && tr.startState.field(fenceLayout).active !== tr.state.field(fenceLayout).active) {
    const head = tr.selection.main.head;
    const yMargin = rowOffset(view, head);
    if (yMargin >= 0 && yMargin < view.scrollDOM.clientHeight && view.lineBlockAt(head).height > 0) {
      const effects = EditorView.scrollIntoView(head, { y: "start", yMargin });
      view.update([tr, tr.state.update({ effects })]);
      return;
    }
  }
  view.update(transactions);
}
