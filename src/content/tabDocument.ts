// B196. One document owns its revision, pending diff and editor state. An
// inactive tab retains no EditorView, DOM, timer, listener or network session.
import { ChangeSet, Transaction, type EditorState } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import type { WorkspaceDocument } from "../types/generated";
import { conflict, describe, type WorkspaceApi } from "../workspace/api";
import { bodyStart } from "../workspace/frontmatter";
import type { DocumentTab } from "../stores";
import { encodeChanges } from "./documentChanges";

export type SaveResult = "ok" | "sync_failed" | "save_failed";
type SuspendedEditor = {
  state: EditorState;
  scroll?: ReturnType<EditorView["scrollSnapshot"]>;
  properties: boolean;
  vim: boolean;
};

export function propertyChange(old: string, next: string) {
  let start = 0, end = 0;
  const common = Math.min(old.length, next.length);
  while (start < common && old[start] === next[start]) start++;
  while (end < common - start && old[old.length-end-1] === next[next.length-end-1]) end++;
  return { from: start, to: old.length-end, insert: next.slice(start, next.length-end) };
}

export class TabDocument {
  text: string;
  pending: ChangeSet;
  suspended?: SuspendedEditor;
  generation = 0;
  dirty = false;
  uploads = false;
  needsSync = false;
  private saving = false;
  private savedText: string;
  conflict = "";
  error = "";
  savedAt: Date | null = null;

  constructor(public doc: WorkspaceDocument | null = null) {
    this.text = doc?.text.replace(/\r\n/g, "\n") ?? "";
    this.savedText = this.text;
    this.pending = ChangeSet.empty(this.text.length);
  }

  change(changes: ChangeSet, text: string) {
    this.pending = this.pending.compose(changes);
    this.text = text;
    this.generation++;
    this.updateDirty();
  }

  private updateDirty() {
    // A full undo needs no write. An in-flight save may still change the
    // base, and an undone upload still needs server-side cleanup.
    this.dirty = this.saving || this.uploads || this.needsSync || this.text !== this.savedText;
    if (!this.dirty) {
      this.pending = ChangeSet.empty(this.text.length);
      this.error = "";
    }
  }

  // B79/B80. Map selections and history through a server-generated edit. If
  // typing continued, only a disjoint header edit can safely be rebased.
  private reconcile(before: string, after: string, continued: boolean, apply: (changes: ChangeSet) => void) {
    if (continued) {
      const body = bodyStart(before);
      if (this.pending.length !== before.length || !body || before.slice(body) !== after.slice(bodyStart(after))) return false;
      let overlaps = false;
      this.pending.iterChangedRanges(from => { if (from < body) overlaps = true; });
      if (overlaps) return false;
    }
    const saved = ChangeSet.of(propertyChange(before, after), before.length);
    const changes = continued ? saved.map(this.pending) : saved;
    const later = continued ? this.pending.map(saved) : ChangeSet.empty(after.length);
    if (this.suspended) {
      const editor = this.suspended;
      editor.state = editor.state.update({ changes, annotations: Transaction.addToHistory.of(false) }).state;
      editor.scroll = editor.scroll?.map(changes);
      this.text = editor.state.doc.toString();
    } else {
      apply(changes);
      if (!continued) this.text = after;
    }
    this.pending = later;
    return true;
  }

  // B53, B196. Only detach the submitted changes. Edits made in the meantime
  // are relative to their result, even if the user switches tabs twice.
  async save(api: Pick<WorkspaceApi, "save">, manual: boolean, apply: (changes: ChangeSet) => void,
             metadata?: string): Promise<SaveResult> {
    const doc = this.doc;
    if (!doc || this.conflict || this.saving) return "save_failed";
    const generation = this.generation;
    const before = this.text;
    const sent = metadata === undefined ? this.pending
      : ChangeSet.of(propertyChange(before, metadata), before.length);
    if (metadata === undefined) this.pending = ChangeSet.empty(sent.newLength);
    let response;
    this.saving = true;
    try {
      const changes = encodeChanges(doc.text, sent, metadata ?? before);
      response = await api.save(doc, changes, manual);
    } catch (error) {
      if (metadata === undefined) this.pending = sent.compose(this.pending);
      if (conflict(error)) this.conflict = describe(error);
      else this.error = describe(error);
      return "save_failed";
    } finally { this.saving = false; }
    const { document, synced } = response;
    this.doc = document;
    this.savedAt = new Date();
    this.uploads = false;
    this.needsSync = !synced;
    this.error = synced ? "" : "글을 저장했지만 첨부 파일을 동기화하지 못했습니다.";
    const continued = generation !== this.generation;
    const after = document.text.replace(/\r\n/g, "\n");
    this.savedText = after;
    if (before !== after && !this.reconcile(before, after, continued, apply)) {
      this.conflict = "저장 중 원문이 바뀌었습니다. 편집본을 복사한 뒤 파일을 다시 읽으세요.";
      return "save_failed";
    }
    this.updateDirty();
    return synced ? "ok" : "sync_failed";
  }
}

// B196, B197. A single close only concerns its own tab. A workspace close
// includes the hidden document behind a tool pane and inactive editors.
export function modifiedTabs(tabs: Map<string, DocumentTab>, path?: string) {
  const result: TabDocument[] = [];
  for (const [key, tab] of tabs) {
    if ((path === undefined || path === key) && tab.buffer?.dirty) result.push(tab.buffer);
  }
  return result;
}
