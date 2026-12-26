// B185. Keep one source anchor per open document, never its text or DOM.
import type { WorkspaceDocument } from "../types/generated";
import type { EditorView } from "@codemirror/view";
import { fenceLayout, previewLine, rowOffset } from "./codeFences";

export interface ReadingPosition {
  path: string;
  revision: string;
  scroll: number;
  line?: number;
  top?: number;
  cursor?: number;
  codeLeft?: number;
}

// Rows are in source order. Code frames contain a second ordered list.
// Only measure a logarithmic number of rectangles, once when leaving the tab.
function firstVisible(container: Element, top: number) {
  const rows = container.children;
  let lo = 0, hi = rows.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (rows[mid].getBoundingClientRect().bottom <= top) lo = mid + 1;
    else hi = mid;
  }
  return rows.item(lo) as HTMLElement | null;
}

export function readingPosition({ path, revision }: Pick<WorkspaceDocument, "path" | "revision">,
    pane: HTMLElement, view: EditorView | null, cursor?: number): ReadingPosition {
  if (view) {
    const scroll = view.scrollDOM.scrollTop;
    const block = view.lineBlockAtHeight(Math.max(0, scroll - view.documentPadding.top));
    const doc = view.state.doc;
    const line = previewLine(view.state.field(fenceLayout).blocks, doc.lineAt(block.from).number - 1);
    return { path, revision, scroll, line, top: rowOffset(view, doc.line(line + 1).from),
      cursor: view.state.selection.main.head };
  }
  const scroll = pane.scrollTop;
  const preview = pane.querySelector(".preview-body");
  if (!preview || !scroll) return { path, revision, scroll, cursor };
  const top = pane.getBoundingClientRect().top;
  const first = firstVisible(preview, top);
  const code = first?.querySelector<HTMLElement>(".preview-code-block");
  const row = code ? firstVisible(code, top) : first;
  if (!row?.dataset.line) return { path, revision, scroll, cursor };
  return { path, revision, scroll, cursor, line: Number(row.dataset.line),
    top: row.getBoundingClientRect().top - top, codeLeft: code?.scrollLeft };
}

export function restoreReadingPosition(pane: HTMLElement, position: ReadingPosition) {
  const { line, top, scroll, codeLeft } = position;
  const row = line === undefined ? null : pane.querySelector<HTMLElement>('[data-line="' + line + '"]');
  if (row && top !== undefined) {
    const rect = row.getBoundingClientRect();
    // A narrower/wider window can change the height of every wrapped paragraph.
    pane.scrollTop += rect.top - pane.getBoundingClientRect().top - Math.max(1 - rect.height, top);
    const code = row.closest<HTMLElement>(".preview-code-block");
    if (code && codeLeft) code.scrollLeft = codeLeft;
  } else {
    pane.scrollTop = scroll;
  }
}
