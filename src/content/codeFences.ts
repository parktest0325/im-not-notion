// CMS-19 · B52. Preview and editing use zero-based source lines, including metadata.
import { StateField, Transaction, type EditorState } from "@codemirror/state";
import { BlockType, Decoration, EditorView, keymap, WidgetType, type BlockInfo, type DecorationSet } from "@codemirror/view";
import { bodyStart } from "../workspace/frontmatter";

export type CodeFence = { start: number; end: number; closed: boolean };

// CodeMirror's background syntax tree may only cover the viewport. Resolve all
// boundaries before the first layout so a late parse never moves a long article.
export function codeFences(text: string, lines = text.split("\n"), body = bodyStart(text)): CodeFence[] {
  const blocks: CodeFence[] = [];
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

// B171. The gaps always stay outside the markers. Using block widgets keeps
// CodeMirror's off-screen height map and line-number gutter in sync.
class FenceGap extends WidgetType {
  constructor(private edge: "start" | "end") { super(); }
  get estimatedHeight() { return 11; } // --editor-code-gap at the default 22px line height
  toDOM() {
    const node = document.createElement("div");
    node.className = "cm-code-gap cm-code-gap-" + this.edge;
    node.setAttribute("aria-hidden", "true");
    return node;
  }
}
const before = Decoration.widget({ block: true, side: -1, widget: new FenceGap("start") });
const after = Decoration.widget({ block: true, side: 1, widget: new FenceGap("end") });

type Layout = {
  body: number;
  blocks: CodeFence[];
  active?: CodeFence;
  folded: DecorationSet;
  decorations: DecorationSet;
  gaps: DecorationSet;
};

function fenceDecorations(state: EditorState, blocks: CodeFence[]) {
  const ranges = [];
  const gaps = [];
  for (const block of blocks) {
    const open = state.doc.line(block.start + 1);
    const close = state.doc.line(block.end + 1);
    gaps.push(before.range(open.from), after.range(close.to));
    if (!block.closed) continue;
    // An empty pair needs one clickable row. Incomplete fences stay editable.
    const first = block.end === block.start + 1 ? blank : hidden;
    ranges.push(first.range(open.from, open.to), hidden.range(close.from, close.to));
  }
  return { folded: Decoration.set(ranges), gaps: Decoration.set(gaps) };
}

function layout(state: EditorState, previous?: Layout): Layout {
  const text = previous ? "" : state.doc.toString();
  const body = previous?.body ?? bodyStart(text);
  const blocks = previous?.blocks ?? codeFences(text, undefined, body);
  const active = blockAt(blocks, state.doc.lineAt(state.selection.main.head).number - 1);
  if (previous && previous.active === active) return previous;

  // Reuse the fully folded set across cursor moves. Only the active block's
  // two replacements are filtered out, regardless of how long the article is.
  const { folded, gaps } = previous ?? fenceDecorations(state, blocks);
  const decorations = active?.closed ? folded.update({
    filterFrom: state.doc.line(active.start + 1).from,
    filterTo: state.doc.line(active.end + 1).to,
    filter: () => false,
  }) : folded;
  return { body, blocks, active, folded, decorations, gaps };
}

// A direct decoration source is required for block replacements that change height.
export const fenceLayout = StateField.define<Layout>({
  create: state => layout(state),
  update(value, tr) {
    if (tr.docChanged) return layout(tr.state);
    return tr.selection ? layout(tr.state, value) : value;
  },
  provide: field => [
    EditorView.decorations.from(field, value => value.decorations),
    EditorView.decorations.from(field, value => value.gaps),
  ],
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

// B171. A source line may include a spacer, a text row, or just a hidden
// marker. Only its text contributes to the minimap and cursor anchor.
export function sourceRow(view: EditorView, pos: number): BlockInfo | undefined {
  const line = view.lineBlockAt(pos);
  const parts = line.type;
  if (typeof parts !== "number") return parts.find(part => part.type === BlockType.Text);
  return parts === BlockType.Text ? line : undefined;
}

// CodeMirror normally anchors to glyph bounds. Match the top of the source row
// in both directions, including the editor padding and the font's line spacing.
export function rowOffset(view: EditorView, pos: number) {
  const row = sourceRow(view, pos) ?? view.lineBlockAt(pos);
  return row.top + view.documentPadding.top - view.scrollDOM.scrollTop;
}

export const anchorSourceRow = EditorView.scrollHandler.of((view, range, { y, yMargin }) => {
  if (y !== "start") return false;
  view.scrollDOM.scrollTop += rowOffset(view, range.head) - yMargin;
  return true;
});

// B52. An expanded block pushes earlier rows up by its opening marker and later
// rows down by its closing marker. Undo that displacement before anchoring the
// next selection. Keeping the outside row fixed instead drifts one row per trip.
function foldedOffset(view: EditorView, pos: number, previous?: CodeFence) {
  const offset = rowOffset(view, pos);
  if (!previous?.closed) return offset;
  const open = sourceRow(view, view.state.doc.line(previous.start + 1).from);
  const close = sourceRow(view, view.state.doc.line(previous.end + 1).from);
  if (!open || !close) return offset;
  // If the user scrolled away, keep the currently visible text stationary.
  const top = view.scrollDOM.scrollTop - view.documentPadding.top;
  if (close.bottom <= top || open.top >= top + view.scrollDOM.clientHeight) return offset;
  if (pos < open.from) {
    // Empty blocks already have a clickable placeholder in place of the opener.
    return offset + (previous.end === previous.start + 1 ? 0 : open.height);
  }
  return offset - close.height;
}

export function dispatchWithFences(transactions: readonly Transaction[], view: EditorView) {
  const tr = transactions[0];
  // Include Shift+arrow and pointer selections. Search and document edits
  // supply their own scroll targets and must keep them.
  const origin = tr?.annotation(Transaction.userEvent);
  if (transactions.length !== 1 || !tr.selection || tr.docChanged ||
      (origin !== "select" && origin !== "select.pointer")) {
    return view.update(transactions);
  }
  const { blocks, active } = tr.startState.field(fenceLayout);
  if (active === tr.state.field(fenceLayout).active) return view.update(transactions);

  // A horizontal arrow can land directly on a zero-height delimiter. Anchor
  // the adjacent code row that is visible in both layouts.
  const line = view.state.doc.lineAt(tr.selection.main.head).number - 1;
  const pos = view.state.doc.line(previewLine(blocks, line) + 1).from;
  // Use measured coordinates so back-to-back arrow keys include the preceding
  // scroll adjustment even when both events arrive before the next frame.
  if (!view.coordsAtPos(pos)) return view.update(transactions);
  const yMargin = foldedOffset(view, pos, active);
  // Leave room for the full cursor. At the viewport edge, CodeMirror must be
  // able to scroll just enough to show a newly reached line.
  if (yMargin < 0 || yMargin + view.defaultLineHeight > view.scrollDOM.clientHeight) {
    return view.update(transactions);
  }
  const effects = EditorView.scrollIntoView(pos, { y: "start", yMargin });
  view.update([tr, tr.state.update({ effects })]);
}
