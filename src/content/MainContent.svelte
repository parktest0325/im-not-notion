<script lang="ts">
  import { isConnected, relativeFilePath, selectedCursor, isEditingContent, addToast, gotoLine, lastSavedAt,
    openDocumentTab, type DocumentTab } from "../stores";
  import { readingPosition, restoreReadingPosition, type ReadingPosition } from "./readingPosition";
  import { Settings2 } from "lucide-svelte";
  import { session } from "../workspace/session";
  import { encodeChanges } from "./documentChanges";
  import FolderProperties from "../workspace/FolderProperties.svelte";
  import { parentPath } from "../workspace/contentTree";
  import { bodyStart, imageChange } from "../workspace/frontmatter";
  import { PostField, WorkspaceProfile } from "../types/generated";
  import PostProtection from "../topbar/PostProtection.svelte";
  import { codeFences, dispatchWithFences, fenceLayout, previewLine, rowOffset } from "./codeFences";
  import { inlineImages, imageMarkdown, type InlineImage, type ImageFields } from "./inlineImages";
  import { imageView, imageAlignment } from "./inlineImageView";
  import ImageTools from "./ImageTools.svelte";
  import Minimap from "./Minimap.svelte";
  import CharacterPalette from "./CharacterPalette.svelte";
  import { characterExtensions, insertCharacter } from "./characterCompletion";
  import type { CharacterItem } from "./characters";
  import { relative, describe, conflict } from "../workspace/api";
  import Properties from "../workspace/Properties.svelte";
  import TopBar from "../topbar/TopBar.svelte";
  import { tick, onMount, onDestroy } from "svelte";
  import { get } from "svelte/store";
  import ConfirmModal from "../component/ConfirmModal.svelte";
  import LogoSVG from "../resource/LogoSVG.svelte";
  import { registerAction, unregisterAction } from "../shortcut";
  import { loadVim, vimEnabled, vimRuntime } from "./vimSettings";
  import { autoSaveSeconds } from "./autoSave";
  import { vimReader, type ReaderCommand } from "./vimReader";
  import type { FileCommand } from "./vimEditor";

  import { markdownExtensions, innHighlight, resolveFenceLanguage } from "./markdownEditor";
  // CodeMirror
  import { EditorView, keymap } from "@codemirror/view";
  import { ChangeSet, EditorState, Text, Transaction, countColumn, Compartment, type SelectionRange } from "@codemirror/state";
  import { openSearchPanel, searchPanelOpen } from "@codemirror/search";
  import { markdown } from "@codemirror/lang-markdown";
  import { yamlFrontmatter } from "@codemirror/lang-yaml";
  import { syntaxTree } from "@codemirror/language";
  import { highlightCode } from "@lezer/highlight";

  const { api, site, tree, folderDialog, current, busy, dirty, properties, cursor: cursorPosition, tabs: { active: tool } } = session();
  let protectionButton: PostProtection | undefined;
  let conflictMessage = "";
  let autoSaveError = "";
  let fileContent: string = "";
  let editable: boolean = false;
  let contentDiv: HTMLDivElement;
  let editorContainer: HTMLDivElement;
  let minimap: Minimap | undefined;
  let targetLine: number = 0;
  let targetYFraction: number = 0;

  let isContentChanged: boolean = false;
  // 저장 await 중의 타이핑을 감지하기 위한 변경 세대 카운터
  let changeGen: number = 0;
  // B53. Compose with respect to the last confirmed snapshot, even across autosaves.
  let pending = ChangeSet.empty(0);
  // B88. A slow upload belongs to the original paste position, even after typing.
  let pasteTarget: { editor: EditorView; range: SelectionRange } | undefined;
  // 파일 전환 경합 방지: 마지막 로드 요청만 유효
  let loadSeq: number = 0;
  let autoSaveTimer: number | null = null;
  // B195. An interval change only restarts an already running timer.
  // This never resumes a paused save decision or an unresolved conflict.
  $: rescheduleAutoSave($autoSaveSeconds);

  // Search highlight
  let highlightLine: number = 0;

  // B65. One decision, bound to the current document until save or discard succeeds.
  let currentFilePath = "";
  let documentTab: DocumentTab | undefined;
  let resume: ReadingPosition | undefined;
  type Decision =
    | { kind: "save" | "exit" | "reload" }
    | { kind: "switch"; path: string; cursor: string }
    | { kind: "leave" | "tab"; resolve: (ok: boolean) => void };
  let decision: Decision | null = null;

  // CodeMirror
  let view: EditorView | null = null;
  const editableCompartment = new Compartment();
  const vimKeys = new Compartment();
  let topBar: TopBar;
  let previewCursor: number | undefined;
  let reader: ReturnType<typeof vimReader> | undefined;
  let startKey: ReaderCommand | undefined;
  let startOffset: number | undefined;

  // B173. Keep the existing editor, pending diff and undo stack across mode switches.
  function vimBindings(enabled: boolean) {
    return enabled && vimRuntime ? vimRuntime.vimExtensions(runFileCommand) : [];
  }
  function setVim(enabled: boolean) {
    view?.dispatch({ effects: vimKeys.reconfigure(vimBindings(enabled)) });
  }
  $: setVim($vimEnabled);

  // B50. Use the real document offset for the status bar, including tabs and Unicode.
  function updateCursor(state: EditorState) {
    const head = state.selection.main.head;
    const line = state.doc.lineAt(head);
    cursorPosition.set({ line: line.number, column: countColumn(line.text, state.tabSize, head - line.from) + 1 });
  }

  function createEditorView() {
    if (view) {
      view.destroy();
      view = null;
    }
    if (!editorContainer) return;

    // B52. Select the destination before the first layout, even far down the article.
    const doc = Text.of(fileContent.split("\n"));
    pending = ChangeSet.empty(doc.length);
    const anchor = startOffset !== undefined ? Math.min(startOffset, doc.length)
      : targetLine < 0 ? bodyStart(fileContent) : doc.line(Math.min(targetLine + 1, doc.lines)).from;
    const state = EditorState.create({
      doc,
      selection: { anchor },
      extensions: [
        editableCompartment.of(EditorView.editable.of(editable)),
        vimKeys.of(vimBindings($vimEnabled)),
        // 이미지 문법을 실제 이미지로 렌더링 (</> 버튼으로 코드 편집)
        imageExtensions,
        characterExtensions,
        keymap.of([
          // Ctrl+S / Cmd+S → 저장
          { key: "Mod-s", run: () => { requestSave(); return true; } },
          // Escape → exit edit (검색 패널이 열려있으면 searchKeymap이 먼저 닫도록 양보)
          { key: "Escape", run: (v) => {
            if (searchPanelOpen(v.state)) return false;
            if ($vimEnabled) return true;
            if (editable) { tryExitEdit(); return true; }
            return false;
          }},
        ]),
        ...markdownExtensions(),
        // 문서 변경 감지
        EditorView.updateListener.of(update => {
          if (update.docChanged || update.selectionSet) updateCursor(update.state);
          // B61. Normal scrolling only moves the viewport indicator.
          if (update.docChanged || update.heightChanged ||
              update.state.field(fenceLayout) !== update.startState.field(fenceLayout) ||
              syntaxTree(update.state) !== syntaxTree(update.startState)) minimap?.invalidate();
          if (update.docChanged) {
            if (pasteTarget?.editor === update.view) {
              pasteTarget.range = pasteTarget.range.map(update.changes, -1);
            }
            pending = pending.compose(update.changes);
            fileContent = update.state.doc.toString();
            isContentChanged = true;
            changeGen++;
          }
        }),
        // 이미지 붙여넣기
        EditorView.domEventHandlers({
          paste: handlePaste,
        }),
      ],
    });

    updateCursor(state);
    view = new EditorView({
      state,
      parent: editorContainer,
      dispatchTransactions: dispatchWithFences,
      scrollTo: EditorView.scrollIntoView(anchor, targetLine < 0 ? {} : {
        y: "start", yMargin: Math.max(0, targetYFraction) * editorContainer.clientHeight,
      }),
    });
  }

  // --- Edit mode transitions ---
  // NOTE: view, fileContent must NOT appear directly
  //       in `$:` blocks — Svelte tracks them as reactive dependencies
  //       and would cause infinite re-runs when createEditorView sets `view`.

  // B49. Keep the editor keyboard-accessible even without a separate edit button.
  function editFromStart() {
    if (!$current) return;
    targetLine = -1;
    highlightLine = 0;
    editable = true;
  }

  // B177. Preserve the reading position across the preview → editor transition.
  function editFromCursor(anchor: number, element: HTMLElement, key?: ReaderCommand) {
    if (!$current || editable || $tool || decision) return;
    startOffset = anchor;
    startKey = key;
    const viewport = contentDiv.getBoundingClientRect();
    const row = element.getBoundingClientRect();
    targetLine = row.top < viewport.bottom && row.bottom > viewport.top ? Number(element.dataset.line) : -1;
    targetYFraction = (row.top - viewport.top) / viewport.height;
    highlightLine = 0;
    editable = true;
  }

  // B189. A form save and a source save must never keep competing revisions.
  async function folderSaved(path: string) {
    if (path !== currentFilePath || $dirty || !$current) return;
    editable = false;
    await tick();
    if (path === currentFilePath && !$dirty) await getFileContent(path);
  }

  function toggleProperties() {
    if (!editable) editFromStart();
    $properties = !$properties;
  }

  function handlePreviewDblClick(e: MouseEvent) {
    targetImage = null;
    if ($current && $relativeFilePath != "") {
      const hit = e.target as HTMLElement;
      let target = hit.closest('[data-line]');
      // B171. Double-clicking the new spacing selects the nearest code row.
      const frame = !target && hit.closest(".preview-code-frame");
      if (frame) {
        const rect = frame.getBoundingClientRect();
        target = frame.querySelector(e.clientY < rect.top + rect.height / 2 ?
          "[data-number]:first-child" : "[data-number]:last-child");
      }
      targetLine = target ? parseInt(target.getAttribute('data-line')!) : 0;
      // 클릭한 줄의 뷰포트 내 상대 위치 (0=상단, 1=하단)
      if (target) {
        const containerRect = contentDiv.getBoundingClientRect();
        const lineRect = target.getBoundingClientRect();
        targetYFraction = (lineRect.top - containerRect.top) / containerRect.height;
      } else {
        targetYFraction = 0;
      }
      highlightLine = 0;
      editable = true;
    }
  }

  function enterEditMode() {
    isEditingContent.set(true);
    tick().then(async () => {
      if ($vimEnabled && !vimRuntime) {
        try { await loadVim(); }
        catch {
          addToast("Vim을 불러오지 못했습니다. 글을 읽기 화면에 유지합니다.");
          editable = false;
          return;
        }
      }
      if (!editable || !editorContainer?.isConnected) return;
      createEditorView();
      view?.focus();
      if (view && startKey && $vimEnabled) vimRuntime?.firstKey(view, startKey);
      startKey = undefined;
      startOffset = undefined;
      startAutoSave();
    });
  }

  function exitEditMode() {
    startKey = undefined;
    startOffset = undefined;
    palette = null;
    targetImage = null;
    $properties = false;
    cursorPosition.set(null);
    isEditingContent.set(false);
    stopAutoSave();
    if (!view) return;
    // B185. Switching away destroyed the editor's document. It may not write
    // its text or schedule a scroll against the following preview.
    if (!$current || $current.path !== relative(currentFilePath)) {
      view.destroy();
      view = null;
      return;
    }
    const seq = loadSeq;
    fileContent = view.state.doc.toString();
    // 커서가 있는 줄 번호와 뷰포트 내 상대 위치 저장
    previewCursor = view.state.selection.main.head;
    targetLine = previewLine(view.state.field(fenceLayout).blocks, view.state.doc.lineAt(previewCursor).number - 1);
    const row = view.state.doc.line(targetLine + 1);
    const vpHeight = view.scrollDOM.clientHeight;
    targetYFraction = vpHeight > 0 ? rowOffset(view, row.from) / vpHeight : 0;
    view.destroy();
    view = null;
    tick().then(() => {
      if (contentDiv && seq === loadSeq && !editable) {
        // 프리뷰에서 해당 줄을 같은 뷰포트 비율 위치에 놓기
        const lineEl = contentDiv.querySelector(`[data-line="${targetLine}"]`);
        if (lineEl) {
          const containerRect = contentDiv.getBoundingClientRect();
          const lineTop = lineEl.getBoundingClientRect().top - containerRect.top;
          contentDiv.scrollTop += lineTop - targetYFraction * containerRect.height;
        }
        // B177. A long source row can span more than a screen, or have its
        // own horizontal scrollbar. Make the actual glyph visible after :w.
        reader?.reveal();
      }
    });
  }

  // --- Unsaved changes ---

  $: $dirty = isContentChanged;

  // Replace only the changed range so Ctrl+Z and the cursor remain useful.
  function propertyChange(old: string, next: string) {
    let start = 0, end = 0;
    const common = Math.min(old.length, next.length);
    while (start < common && old[start] === next[start]) start++;
    while (end < common - start && old[old.length-end-1] === next[next.length-end-1]) end++;
    return { from: start, to: old.length-end, insert: next.slice(start, next.length-end) };
  }

  function applyProperties(next: string) {
    const old = view?.state.doc.toString() ?? fileContent;
    if (old === next) return;
    const change = propertyChange(old, next);
    if (view) view.dispatch({ changes: change });
    else {
      pending = pending.compose(ChangeSet.of(change, old.length));
      fileContent = next;
      isContentChanged = true;
      changeGen++;
    }
  }

  // B69/B79. Stage toolbar changes outside the editor until the revision-checked save succeeds.
  async function saveMetadata(change: (text: string) => string) {
    if (!$current || $busy || conflictMessage || decision || isContentChanged) return false;
    const next = change(fileContent);
    return next !== fileContent && await saveContent(true, currentFilePath, next) !== "save_failed";
  }

  // B79/B80. A remote save may finish after the author resumed typing in the body.
  // Rebase only disjoint body edits. A simultaneous header change must be reviewed.
  function mergeSavedHeader(before: string, after: string) {
    if (!view || pending.length !== before.length) return false;
    const body = bodyStart(before);
    if (!body || before.slice(body) !== after.slice(bodyStart(after))) return false;
    let overlaps = false;
    pending.iterChangedRanges(from => { if (from < body) overlaps = true; });
    if (overlaps) return false;
    const saved = ChangeSet.of(propertyChange(before, after), before.length);
    const later = pending.map(saved);
    view.dispatch({ changes: saved.map(pending), annotations: Transaction.addToHistory.of(false) });
    pending = later;
    return true;
  }

  function decide(next: Decision) {
    stopAutoSave();
    decision = next;
  }

  function requestSave() {
    if (!editable || decision || $busy || conflictMessage || targetImage || palette) return;
    decide({ kind: "save" });
  }

  // B65. Tabs, closing INN and leaving a connection share the same save/cancel semantics.
  export function confirmLeave(tab = false): Promise<boolean> {
    if (decision || $busy) return Promise.resolve(false);
    if (!isContentChanged) return Promise.resolve(true);
    return new Promise(resolve => decide({ kind: tab ? "tab" : "leave", resolve }));
  }

  function tryExitEdit() {
    if ($busy || decision) return;
    if (isContentChanged) decide({ kind: "exit" });
    else editable = false;
  }

  function handleFilePathChange(newPath: string) {
    if (!newPath || newPath === currentFilePath) return;
    if (($busy || decision) && currentFilePath) {
      relativeFilePath.set(currentFilePath);
      selectedCursor.set(currentFilePath);
      return;
    }

    if (editable && isContentChanged) {
      decide({ kind: "switch", path: newPath, cursor: get(selectedCursor) });
      relativeFilePath.set(currentFilePath);
      selectedCursor.set(currentFilePath);
    } else {
      switchToFile(newPath);
    }
  }

  // B185. Sample on departure only, after any save/cancel decision. A tool
  // hides the pane, so take the measurement before that DOM update as well.
  function rememberPosition() {
    if (!documentTab || !$current || resume || (editable && (!view || !pending.empty)) ||
        !contentDiv?.clientHeight) return;
    documentTab.position = readingPosition($current, contentDiv, view, previewCursor);
  }

  $: if ($tool) rememberPosition();
  $: if (!$tool && resume && $current && !editable) restoreAfterRender(loadSeq, resume);

  async function restoreAfterRender(seq: number, position: ReadingPosition) {
    await tick();
    if (seq !== loadSeq || resume !== position || $tool || editable) return;
    resume = undefined;
    restoreReadingPosition(contentDiv, position);
  }

  function switchToFile(path: string, cursor?: string) {
    rememberPosition();
    documentTab = openDocumentTab(path);
    if (get(gotoLine)?.path !== path) gotoLine.set(null);
    targetImage = null;
    currentFilePath = path;
    relativeFilePath.set(path);
    if (cursor) selectedCursor.set(cursor);
    highlightLine = 0;
    getFileContent(path, documentTab.position);
    contentDiv?.scrollTo(0, 0);
    editable = false;
  }

  function cancelDecision() {
    const resumeEditor = decision?.kind === "switch" || decision?.kind === "tab";
    if (decision && "resolve" in decision) decision.resolve(false);
    gotoLine.set(null);
    decision = null;
    if (editable) startAutoSave();
    if (resumeEditor) void focusDocument();
  }

  async function discardPendingImages() {
    if (!$current || tree.isPolicy($current.path) || site.profile !== WorkspaceProfile.Innk) return true;
    $busy = true;
    try { await api.discardImages($current.path); return true; }
    catch (error) { addToast("미저장 이미지 정리 실패 · " + describe(error)); return false; }
    finally { $busy = false; }
  }

  async function finishDecision(discard = false) {
    const next = decision;
    if (!next || $busy) return;
    if (discard || next.kind === "reload") await discardPendingImages();
    if (!discard && next.kind !== "reload") {
      const result = await saveContent(true, currentFilePath);
      if (decision !== next) return;
      if (result === "save_failed" || isContentChanged) {
        cancelDecision();
        return;
      }
      if (result === "sync_failed") {
        addToast("글을 저장했지만 이미지 동기화에 실패했습니다.", "info");
        cancelDecision();
        return;
      }
      addToast(tree.isFolderFile(currentFilePath) ? "폴더 파일을 저장했습니다." : "글을 저장했습니다.", "success");
    }

    decision = null;
    if ("resolve" in next) {
      if (next.kind === "tab") isContentChanged = false;
      next.resolve(true);
    } else if (next.kind === "switch") {
      isContentChanged = false;
      switchToFile(next.path, next.cursor);
    } else {
      editable = false;
      if (discard || next.kind === "reload") await getFileContent(currentFilePath);
    }
  }

  // --- Reactive ---

  $: if ($relativeFilePath) {
    handleFilePathChange($relativeFilePath);
  } else if (currentFilePath) {
    // 열려있던 파일이 삭제된 경우 등 — 에디터를 정리하고 자동저장을 멈춘다
    // (방치하면 자동저장이 삭제된 파일을 서버에 되살린다)
    handleFileCleared();
  }

  function handleFileCleared() {
    clearPreviews();
    targetImage = null;
    stopAutoSave();
    loadSeq++; // 진행 중인 로드 응답 무효화
    currentFilePath = "";
    documentTab = undefined;
    gotoLine.set(null);
    resume = undefined;
    $current = null;
    conflictMessage = "";
    autoSaveError = "";
    fileContent = "";
    isContentChanged = false;
    editable = false;
    if (decision && "resolve" in decision) decision.resolve(false);
    decision = null;
    syncEditorContent();
  }

  // 같은 파일 내에서 검색 결과 라인 클릭 시 (relativeFilePath 변경 없이 gotoLine만 변경)
  // B46. Do not consume the requested line before the new file has finished loading.
  $: if ($gotoLine?.path === currentFilePath && $current && currentFilePath === $relativeFilePath && !decision) {
    const lineNumber = $gotoLine.line;
    gotoLine.set(null);
    if (editable && view) {
      const line = view.state.doc.line(Math.min(view.state.doc.lines, lineNumber));
      view.dispatch({ selection: { anchor: line.from }, effects: EditorView.scrollIntoView(line.from, { y: "center" }) });
      view.focus();
    } else {
      highlightLine = previewLine(codeFences(fileContent), lineNumber - 1) + 1;
      scrollToHighlight();
    }
  }

  $: if (editable) {
    enterEditMode();
  } else {
    exitEditMode();
  }

  // fileContent가 외부에서 바뀌었을 때 (getFileContent 호출 등) 에디터에 반영
  function syncEditorContent() {
    if (view && view.state.doc.toString() !== fileContent) {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: fileContent },
      });
    }
    pending = ChangeSet.empty(fileContent.length);
  }

  // --- 프리뷰 이미지 렌더링 (옵시디언처럼 ![..](..) 를 실제 이미지로) ---

  // B43. Keep literal text, including spaces before and after inline images.
  type LineSegment = { type: "text"; text: string } | InlineImage;

  function parseLine(line: string): LineSegment[] {
    const segments: LineSegment[] = [];
    let last = 0;
    for (const image of inlineImages(line, site.capabilities.image_syntax)) {
      if (image.from > last) segments.push({ type: "text", text: line.slice(last, image.from) });
      segments.push(image);
      last = image.from + image.raw.length;
    }
    if (last < line.length) segments.push({ type: "text", text: line.slice(last) });
    return segments;
  }

  // B52. Group by the same source boundaries that control the editor decorations.
  type PreviewCodeBlock = { kind: "code"; lang: string; lines: { text: string; i: number; emptyFence?: boolean }[] };
  type PreviewTextBlock = { kind: "text"; lines: { segments: LineSegment[]; i: number; text: string; align?: string }[] };
  type PreviewBlock = PreviewCodeBlock | PreviewTextBlock;

  function toPreviewBlocks(content: string): PreviewBlock[] {
    const lines = content.split("\n");
    const blocks: PreviewBlock[] = [];
    const firstBodyLine = content.slice(0, bodyStart(content)).split("\n").length - 1;
    let next = 0;
    function addText(until: number) {
      if (until <= next) return;
      blocks.push({ kind: "text", lines: lines.slice(next, until).map((text, index) => {
        const i = next + index;
        const segments = i < firstBodyLine ? [] : parseLine(text);
        const token = segments.find((s): s is InlineImage => s.type === "img");
        const align = token && text.trim() === token.raw ? imageAlignment(token) : undefined;
        return { text, i, segments, align };
      }) });
    }
    for (const { start, end, closed } of codeFences(content, lines)) {
      addText(start);
      const lang = closed ? /^[ \t]*(?:`{3,}|~{3,})[ \t]*([\w+#-]*)/.exec(lines[start])?.[1] ?? "" : "";
      const first = closed ? start + 1 : start;
      const inner: PreviewCodeBlock["lines"] = lines.slice(first, closed ? end : end + 1).map((text, index) => ({ text, i: first + index }));
      if (!inner.length) inner.push({ text: "", i: start, emptyFence: true });
      blocks.push({ kind: "code", lines: inner, lang });
      next = end + 1;
    }
    addText(lines.length);
    return blocks;
  }

  // B49. The status bar controls wrapping for both preview and edit mode.
  export let codeWrap: boolean;
  export let hasCode = false;
  $: hasCode = /^[ \t]*(?:`{3,}|~{3,})/m.test(fileContent);

  // --- 프리뷰 마크다운 하이라이팅 (에디트 모드와 동일한 모습) ---
  // 에디터가 쓰는 innHighlight를 마크다운 파서로 정적 적용한다 —
  // 제목/굵게/기울임 등이 에디트 모드와 똑같은 색으로 보인다.

  // B50. Only the start of the document can contain a YAML header.
  const previewMdParser = markdown().language.parser;
  const previewDocumentParser = yamlFrontmatter({ content: markdown() }).language.parser;
  const mdHlCache = new Map<string, { text: string; cls: string | null }[][]>();

  function markdownTokens(text: string, first: boolean): { text: string; cls: string | null }[][] {
    const key = (first ? "doc:" : "block:") + text;
    const cached = mdHlCache.get(key);
    if (cached) return cached;
    if (mdHlCache.size > 300) mdHlCache.clear(); // 파일 전환 누적 방지
    const lines: { text: string; cls: string | null }[][] = [[]];
    try {
      const tree = (first ? previewDocumentParser : previewMdParser).parse(text);
      highlightCode(
        text,
        tree,
        innHighlight,
        (t, cls) => lines[lines.length - 1].push({ text: t, cls: cls || null }),
        () => lines.push([]),
      );
    } catch {
      return text.split("\n").map((t) => [{ text: t, cls: null }]);
    }
    mdHlCache.set(key, lines);
    return lines;
  }

  // --- 프리뷰 코드블록 신택스 하이라이팅 ---
  // 에디터와 같은 HighlightStyle을 정적으로 적용한다. 언어 파서는 비동기
  // 로드이므로 캐시 + 버전 카운터로 로드 완료 시 재렌더한다.

  type HlToken = { text: string; cls: string | null };
  const hlCache = new Map<string, HlToken[][]>();
  const hlPending = new Set<string>();
  let hlVersion = 0; // 하이라이트 로드 완료 시 재렌더 트리거

  function highlightTokens(block: PreviewCodeBlock, _v: number): HlToken[][] {
    const { lines: inner, lang } = block;
    const code = inner.map((l) => l.text).join("\n");
    const key = `${lang}\0${code}`;
    const cached = hlCache.get(key);
    if (cached) return cached;
    void scheduleHighlight(key, lang, code);
    return inner.map((l) => [{ text: l.text, cls: null }]);
  }

  async function scheduleHighlight(key: string, lang: string, code: string) {
    if (!code || hlCache.has(key) || hlPending.has(key)) return;
    const resolved = lang ? resolveFenceLanguage(lang) : null;
    if (!resolved) {
      // 언어 미지정/미지원: 평문 캐시 (재시도 방지)
      hlCache.set(key, code.split("\n").map((t) => [{ text: t, cls: null }]));
      return;
    }
    hlPending.add(key);
    try {
      const language = resolved.lang ?? (await resolved.desc!.load()).language;
      const tree = language.parser.parse(code);
      const lines: HlToken[][] = [[]];
      highlightCode(
        code,
        tree,
        innHighlight,
        (text, classes) => lines[lines.length - 1].push({ text, cls: classes || null }),
        () => lines.push([]),
      );
      hlCache.set(key, lines);
    } catch {
      hlCache.set(key, code.split("\n").map((t) => [{ text: t, cls: null }]));
    } finally {
      hlPending.delete(key);
      hlVersion += 1;
    }
  }

  function scrollToHighlight() {
    resume = undefined;
    const seq = loadSeq;
    tick().then(() => {
      if (seq !== loadSeq) return;
      const highlightEl = contentDiv?.querySelector<HTMLElement>(".highlight-line");
      if (highlightEl) {
        reader?.line(highlightLine);
        highlightEl.scrollIntoView({ block: "center", behavior: "smooth" });
        if (reader && document.activeElement?.matches(".result-line, .result-file")) focusDocument();
      }
    });
  }

  // B60. Keep the editor selection while the palette owns keyboard focus.
  let palette: EditorView | null = null;
  export function openPalette() {
    if (view && editable && !targetImage && !decision) palette = view;
  }

  function pickCharacter(item?: CharacterItem) {
    const editor = palette;
    palette = null;
    if (!editor || view !== editor || !editable) return;
    if (item) insertCharacter(editor, item);
    tick().then(() => { if (editor === view) editor.focus(); });
  }

  // --- Shortcuts ---

  // B175. Keep the keyboard in the remaining document, including when it loads over SSH.
  async function focusDocument() {
    await tick();
    if ($tool || decision || !$relativeFilePath || !contentDiv) return;
    if (editable) view?.focus();
    else (contentDiv.querySelector<HTMLElement>(".preview-body") ?? contentDiv).focus({ preventScroll: true });
  }

  // B177. The action lives only as long as this file's reading surface. Keep
  // search inputs and dialogs focused if loading a remote file finishes late.
  type PreviewOptions = { enabled: boolean; text: string; hlVersion: number; codeWrap: boolean };
  function focusLoadedPreview(node: HTMLElement, options: PreviewOptions) {
    let source: string | undefined;
    function destroy() {
      reader?.destroy();
      if (reader && !editable) cursorPosition.set(null);
      reader = undefined;
      source = undefined;
    }
    function update(next: PreviewOptions) {
      if (!next.enabled) return destroy();
      if (source === next.text) {
        reader?.refresh();
        return;
      }
      destroy();
      source = next.text;
      reader = vimReader(node, contentDiv, source, ({ anchor, line, column }) => {
        previewCursor = anchor;
        cursorPosition.set({ line, column });
      }, editFromCursor);
      reader.seek(previewCursor ?? bodyStart(source));
      const focused = document.activeElement;
      if (!$tool && !decision && (focused === document.body ||
          focused?.matches(".node-name[aria-current], .tab, .result-line, .result-file"))) {
        node.focus({ preventScroll: true });
      }
    }
    update(options);
    if (document.activeElement === contentDiv) node.focus({ preventScroll: true });
    return {
      // Read the new syntax spans and row numbers after Svelte patches them.
      update(next: PreviewOptions) { tick().then(() => { if (node.isConnected) update(next); }); },
      destroy,
    };
  }

  // B173. :w returns to reading. :wq and :q share the tab close button's history.
  async function runFileCommand(command: FileCommand) {
    const path = currentFilePath;
    const editor = view;
    const currentEditor = () => editor && editor === view && editable && !$tool && !decision
      && currentFilePath === path && $relativeFilePath === path && $current?.path === relative(path);
    if (!currentEditor() || targetImage || palette) return;
    if ($busy) {
      addToast("진행 중인 작업이 끝난 뒤 다시 시도하세요.", "info");
      return;
    }
    if (command === "write" || command === "writeQuit") {
      const result = await saveContent(true, path);
      if (!currentEditor() || result === "save_failed") return;
      if (result === "sync_failed") {
        addToast("글을 저장했지만 이미지 동기화에 실패했습니다.");
        return;
      }
      if (isContentChanged) {
        addToast("저장 중 새로 입력한 내용이 있어 편집을 계속합니다.", "info");
        return;
      }
      // The saved status or closed tab confirms the command. A stack of
      // success toasts would cover the next dialog on a small window.
      if (command === "write") {
        editable = false;
        return focusDocument();
      }
    } else if (command === "discard" && isContentChanged) {
      const before = changeGen;
      if (!await discardPendingImages() || !currentEditor() || before !== changeGen) return;
      isContentChanged = false;
    }
    // Let the command line close and propagate the latest dirty flag to the tab strip.
    await tick();
    if (currentEditor()) await topBar.closeDocument(path);
  }

  // B172. The same command as Mod-f in the editor, including the current selection.
  export function findInDocument() {
    if (view && editable && !decision && !palette && !targetImage) openSearchPanel(view);
  }

  onMount(() => {
    registerAction("characters", () => { if (view?.hasFocus) openPalette(); });
    registerAction("save", requestSave);
    registerAction("exit-edit", () => {
      if (editable) tryExitEdit();
    });
  });

  // --- File operations ---

  async function getFileContent(filePath: string, position?: ReadingPosition) {
    resume = undefined;
    previewCursor = undefined;
    startKey = undefined;
    startOffset = undefined;
    // B95. Reload even when a file with the same path changed outside INN.
    clearPreviews();
    const seq = ++loadSeq;
    $current = null;
    lastSavedAt.set(null);
    conflictMessage = "";
    autoSaveError = "";
    fileContent = "";
    try {
      const doc = await api.read(relative(filePath));
      // 응답 대기 중 다른 파일로 전환됐으면 폐기 (다른 파일에 덮어쓰기 방지)
      if (seq !== loadSeq) return;
      $current = doc;
      fileContent = doc.text.replace(/\r\n/g, "\n");
      isConnected.set(true);
      syncEditorContent();
      // syncEditorContent의 dispatch가 updateListener를 태우므로 이후에 초기화
      isContentChanged = false;

      // 검색 결과에서 라인 점프 요청이 있으면 강조
      const destination = get(gotoLine);
      if (destination?.path === filePath) {
        highlightLine = previewLine(codeFences(fileContent), destination.line - 1) + 1;
        gotoLine.set(null);
        scrollToHighlight();
      } else if (position && (position.revision === doc.revision || position.path !== doc.path)) {
        // B185. A move can rewrite attachment links without changing line numbers.
        // Reuse a character offset only for an exact revision.
        if (position.revision === doc.revision) previewCursor = position.cursor;
        if (position.scroll || previewCursor !== undefined) resume = position;
      }
    } catch (error) {
      if (seq !== loadSeq) return;
      isContentChanged = false;
      gotoLine.set(null);
      addToast(describe(error));
      relativeFilePath.set("");
    }
  }

  // The workspace owner may fail to close a remote session after the user chose to leave.
  export function resumeEditing() { if (editable) startAutoSave(); }

  function rescheduleAutoSave(seconds: number) {
    if (autoSaveTimer === null) return;
    stopAutoSave();
    startAutoSave(seconds);
  }

  function startAutoSave(seconds = $autoSaveSeconds) {
    // B189. A partially edited policy could accidentally lift a restriction
    // on an entire subtree. Only an explicit save may publish it.
    if (tree.isPolicy(currentFilePath)) return;
    if (autoSaveTimer === null && !conflictMessage && !decision) {
      autoSaveTimer = window.setInterval(() => {
        saveContent(false, currentFilePath);
      }, seconds * 1000);
    }
  }

  function stopAutoSave() {
    if (autoSaveTimer !== null) {
      clearInterval(autoSaveTimer);
      autoSaveTimer = null;
    }
  }

  // "ok" = 저장+동기화 성공, "sync_failed" = 저장은 됐지만 이미지 동기화 실패,
  // "save_failed" = 저장 자체가 실패 (SSH 끊김 등)
  type SaveResult = "ok" | "sync_failed" | "save_failed";

  async function saveContent(manual: boolean = false, savePath?: string, metadata?: string): Promise<SaveResult> {
    if (!manual && !isContentChanged) return "ok";
    const doc = $current;
    if (!doc || doc.path !== relative(savePath ?? currentFilePath) || $busy || conflictMessage) return "save_failed";
    if (view) fileContent = view.state.doc.toString();
    const genAtSave = changeGen;
    const seq = loadSeq;
    const before = fileContent;
    const sent = metadata === undefined ? pending
      : ChangeSet.of(propertyChange(before, metadata), before.length);
    if (metadata === undefined) pending = ChangeSet.empty(sent.newLength);
    $busy = true;
    try {
      const changes = encodeChanges(doc.text, sent, metadata ?? fileContent);
      const { document, synced } = await api.save(doc, changes, manual);
      if (seq !== loadSeq) return "save_failed";
      $current = document;
      autoSaveError = "";
      if (changeGen === genAtSave) {
        fileContent = document.text.replace(/\r\n/g, "\n");
        if (metadata !== undefined && view) {
          // A later undo of body edits must never silently undo a saved lock or visibility change.
          view.dispatch({ changes: propertyChange(view.state.doc.toString(), fileContent),
            annotations: Transaction.addToHistory.of(false) });
        } else if (metadata !== undefined && previewCursor !== undefined) {
          // B177. Map the reading cursor through a header-only toolbar save.
          previewCursor = sent.mapPos(previewCursor, 1);
        }
        syncEditorContent();
        isContentChanged = false;
      } else if (metadata !== undefined
          ? !mergeSavedHeader(before, document.text.replace(/\r\n/g, "\n"))
          : changes.input !== document.text) {
        conflictMessage = "저장 중 원문이 바뀌었습니다. 편집본을 복사한 뒤 파일을 다시 읽으세요.";
        stopAutoSave();
      }
      isConnected.set(true);
      lastSavedAt.set(new Date());
      if (tree.isFolderFile(document.path) && doc.revision !== document.revision)
        await tree.refreshFolder(relative(parentPath("/" + document.path)));
      if (!manual && !synced) autoSaveError = "글을 저장했지만 첨부 파일을 정리하지 못했습니다.";
      return synced ? "ok" : "sync_failed";
    } catch (error) {
      if (seq !== loadSeq) return "save_failed";
      // A failed toolbar action must never be retried by autosave.
      if (metadata === undefined) pending = sent.compose(pending);
      if (conflict(error)) {
        conflictMessage = describe(error);
        stopAutoSave();
      } else {
        autoSaveError = describe(error);
        if (manual) addToast(autoSaveError);
      }
      return "save_failed";
    } finally { $busy = false; }
  }

  // B59. Scope edits to a single verified source range, including duplicate images.
  const { loadPreview, clearPreviews, onPreviewImgError, extensions: imageExtensions } = imageView(
    site, api, () => currentFilePath, editImage,
  );
  let targetImage: {
    token: InlineImage; from: number; path: string; anchor: DOMRect;
  } | null = null;

  function editImage(token: InlineImage, from: number, target: HTMLElement) {
    if (!$current || tree.isPolicy($current.path) || $busy || conflictMessage) return;
    targetImage = { token, from, path: currentFilePath, anchor: target.getBoundingClientRect() };
  }

  function closeImageTools(focus = true) {
    targetImage = null;
    if (focus) view?.focus();
  }

  async function applyImage(fields: ImageFields | null, replacement?: File) {
    const selected = targetImage, doc = $current;
    if (!selected || !doc || $busy || conflictMessage) return;
    const { token, from, path } = selected;
    const to = from + token.raw.length;
    const unchanged = () => selected === targetImage && currentFilePath === path
      && fileContent.slice(from, to) === token.raw;
    if (!unchanged()) throw new Error("본문이 변경됐습니다. 이미지를 다시 선택하세요.");
    $busy = true;
    try {
      const link = replacement ? await api.attach(doc, replacement) : undefined;
      const insert = fields ? imageMarkdown(token, fields, link) : "";
      if (insert === token.raw) return closeImageTools();
      if (!view || !unchanged()) throw new Error("본문이 변경됐습니다. 이미지를 다시 선택하세요.");
      view.dispatch({
        changes: { from, to, insert },
        selection: { anchor: from + insert.length },
        userEvent: "input.image",
      });
      closeImageTools();
    } catch (error) {
      if (conflict(error)) {
        closeImageTools();
        conflictMessage = describe(error);
        stopAutoSave();
      } else throw new Error(describe(error));
    } finally {
      $busy = false;
    }
  }

  async function attach(files: File[], editor: EditorView) {
    const doc = $current;
    if (!doc || $busy || conflictMessage) return;
    if (tree.isPolicy(doc.path)) { addToast("폴더 설정 파일에는 이미지를 첨부할 수 없습니다.", "info"); return; }
    $busy = true;
    const target = { editor, range: editor.state.selection.main };
    pasteTarget = target;
    try {
      const uploaded: string[] = [];
      for (const file of files) {
        try { uploaded.push(await api.attach(doc, file)); }
        catch (error) {
          if (!uploaded.length) throw error;
          addToast("일부 이미지만 첨부했습니다. " + describe(error));
          break;
        }
      }
      if (editor !== view || doc.path !== $current?.path) return;
      const { from, to } = target.range;
      const changes = imageChange(editor.state.doc.toString(), from, to, uploaded);
      editor.dispatch({
        changes,
        selection: { anchor: changes.from + changes.insert.length },
        userEvent: "input.paste",
        scrollIntoView: true,
      });
      editor.focus();
    } catch (error) {
      if (conflict(error)) { conflictMessage = describe(error); stopAutoSave(); }
      else addToast(describe(error));
    } finally { pasteTarget = undefined; $busy = false; }
  }

  // --- Image paste ---

  function handlePaste(event: ClipboardEvent, cmView: EditorView): boolean {
    const images = Array.from(event.clipboardData?.files ?? []).filter(file => file.type.startsWith("image/"));
    if (images.length) {
      event.preventDefault();
      attach(images, cmView);
      return true;
    }
    if (!site.capabilities.sync_images || tree.isPolicy(currentFilePath)) return false;

    // 텍스트 붙여넣기: 외부 이미지 참조가 있으면 가로채서 sync 후 삽입
    const pastedText = event.clipboardData?.getData("text/plain");
    if (pastedText && hasExternalImageRefs(pastedText, currentFilePath)) {
      event.preventDefault();
      (async () => {
        try {
          const synced = await api.syncPastedRefs(currentFilePath, pastedText);
          if (view !== cmView) return;
          const pos = cmView.state.selection.main.head;
          cmView.dispatch({
            changes: { from: pos, insert: synced },
          });
          isContentChanged = true;
          addToast("이미지 링크를 동기화했습니다.", "success");
        } catch (e) {
          // sync 실패 시 원본 텍스트 그대로 삽입
          if (view !== cmView) return;
          const pos = cmView.state.selection.main.head;
          cmView.dispatch({
            changes: { from: pos, insert: pastedText },
          });
          isContentChanged = true;
        }
      })();
      return true;
    }

    return false;
  }

  /** 텍스트에 외부 이미지 참조(다른 파일 이미지 또는 URL)가 있는지 확인 */
  function hasExternalImageRefs(text: string, filePath: string): boolean {
    const myPrefix = filePath.replace(/^\//, "") + "/";
    const patterns = [
      /!\[[^\]]*\]\(([^)]+)\)/g,           // ![alt](path)
      /<img\s[^>]*src\s*=\s*["']([^"']+)["']/g,  // <img src="path">
    ];
    for (const re of patterns) {
      let m;
      while ((m = re.exec(text)) !== null) {
        const path = m[1].trim();
        if (path.startsWith("http://") || path.startsWith("https://")) {
          return true;
        }
        const clean = path.replace(/^\//, "");
        if (!clean.startsWith(myPrefix)) {
          return true;
        }
      }
    }
    return false;
  }

  onDestroy(() => {
    clearPreviews();
    loadSeq++;
    if (decision && "resolve" in decision) decision.resolve(false);
    stopAutoSave();
    if (view) { view.destroy(); view = null; }
    vimRuntime?.clearWorkspace();
    unregisterAction("save");
    unregisterAction("characters");
    unregisterAction("exit-edit");
  });
</script>

{#if palette}
  <CharacterPalette editor={palette} pick={pickCharacter}/>
{/if}

{#if targetImage}
  {#key targetImage}
    <ImageTools token={targetImage.token} anchor={targetImage.anchor} busy={$busy}
      managed={site.profile === WorkspaceProfile.Innk}
      close={closeImageTools} apply={applyImage} />
  {/key}
{/if}

{#if decision}
  {@const manual = decision.kind === "save"}
  {@const reload = decision.kind === "reload"}
  <ConfirmModal
    title={manual ? (tree.isFolderFile(currentFilePath) ? "폴더 파일 저장" : "글 저장") : reload ? "파일 다시 읽기" : "저장하지 않은 변경 사항"}
    message={manual && tree.isPolicy(currentFilePath) ? "공개 범위를 변경하면 하위 글에도 적용됩니다. 폴더 설정을 저장할까요?"
      : manual ? "변경 내용을 저장하고 읽기 모드로 돌아갈까요?"
      : reload ? "편집 내용을 버리고 저장된 파일을 다시 읽을까요?"
      : conflictMessage ? "원본이 변경되어 저장할 수 없습니다. 편집 내용을 버리거나 취소하고 복사하세요."
      : decision.kind === "switch" ? "다른 글을 열기 전에 변경 내용을 저장할까요?"
      : decision.kind === "tab" ? "이 탭을 닫기 전에 변경 내용을 저장할까요?"
      : decision.kind === "leave" ? "현재 작업을 마치기 전에 변경 내용을 저장할까요?"
      : "편집을 마치기 전에 변경 내용을 저장할까요?"}
    target={currentFilePath} danger={reload} busy={$busy} allowConfirm={reload || !conflictMessage}
    confirmLabel={reload ? "다시 읽기" : "저장"} discardLabel={manual || reload ? "" : "저장 안 함"}
    on:confirm={() => finishDecision()} on:discard={() => finishDecision(true)} on:cancel={cancelDecision}
  />
{/if}

<!-- B49/B79. Keep document actions together on the right of the tab strip. -->
<TopBar bind:this={topBar} {saveMetadata} {focusDocument} confirmClose={() => confirmLeave(true)}>
  {#if $current && tree.isFolderFile($current.path)}
    <button class="editor-icon" aria-label="폴더 속성" title="폴더 속성" aria-haspopup="dialog" disabled={$busy}
      on:click={() => $folderDialog = relative(parentPath(currentFilePath))}><Settings2 size={15}/></button>
  {:else if $current && $current.fields.length}
    <button class="editor-icon" aria-label="글 속성" aria-pressed={$properties}
      on:click={toggleProperties}><Settings2 size={15}/></button>
  {/if}
  <svelte:fragment slot="protection">
    {#if $current?.fields.includes(PostField.Protected) && $current.path === relative($relativeFilePath)}
      {#key $current.path}
        <PostProtection bind:this={protectionButton} doc={$current} {saveMetadata} />
      {/key}
    {/if}
  </svelte:fragment>
</TopBar>

{#if $folderDialog !== null}
  {#key $folderDialog}
    <FolderProperties directory={$folderDialog} close={() => $folderDialog = null} saved={folderSaved} />
  {/key}
{/if}

{#await import("../workspace/ToolPanels.svelte") then panels}
  <svelte:component this={panels.default}/>
{/await}

{#if !$tool && $current}
  {#if conflictMessage || autoSaveError}
    <div class="save-warning" role="alert">
      {conflictMessage || autoSaveError}
      {#if conflictMessage}<button on:click={() => decide({ kind: "reload" })}>파일 다시 읽기</button>{/if}
    </div>
  {/if}
{/if}
<div class="document-body" hidden={!!$tool}>
<div class="document-pane relative flex flex-1 min-w-0 min-h-0" class:has-map={!!$current}>
<div id="inn-document" tabindex="-1" bind:this={contentDiv}
  class="{editable ? 'overflow-hidden' : 'overflow-y-auto'} h-full w-full content-root"
  class:code-wrap={codeWrap}>
  {#if editable}
    <div bind:this={editorContainer} class="h-full w-full"></div>
  {:else if !currentFilePath}
    <div class="empty-state">
      <div class="empty-logo"><LogoSVG /></div>
      <p>왼쪽 탐색기에서 글을 선택하거나 새 글을 만드세요.</p>
      <dl class="empty-hints">
        <dt>전체 글 검색</dt><dd><kbd>Ctrl</kbd><kbd>F</kbd></dd>
        <dt>편집 시작</dt><dd><kbd>더블 클릭</kbd></dd>
        <dt>저장</dt><dd><kbd>Ctrl</kbd><kbd>S</kbd></dd>
        <dt>이름 변경</dt><dd><kbd>F2</kbd></dd>
        {#if $vimEnabled}
          <dt>입력 / 일반 모드</dt><dd><kbd>i</kbd> / <kbd>Esc</kbd></dd>
          <dt>저장 후 읽기</dt><dd><kbd>:w</kbd></dd>
          <dt>저장 후 탭 닫기</dt><dd><kbd>:wq</kbd></dd>
        {:else}
          <dt>편집 종료</dt><dd><kbd>Esc</kbd></dd>
        {/if}
      </dl>
    </div>
  {:else if !$current}
    <!-- B65. Never show a clickable empty line while the selected document is in transit. -->
    <p class="document-loading" role="status">글을 불러오는 중…</p>
  {:else}
    <div
      tabindex="0"
      role="button"
      class="preview-body"
      class:vim-reading={$vimEnabled}
      use:focusLoadedPreview={{ enabled: $vimEnabled, text: fileContent, hlVersion, codeWrap }}
      on:dblclick={handlePreviewDblClick}
      on:keydown={(event) => {
        if (!$vimEnabled && !event.isComposing && event.key === "Enter") {
          event.preventDefault();
          editFromStart();
        }
      }}
    >
      {#each toPreviewBlocks(fileContent) as block}
        {#if block.kind === "code"}
          {@const tokenLines = highlightTokens(block, hlVersion)}
          <div class="preview-code-frame">
            <div class="preview-code-block" class:wrap={codeWrap}>
              {#each block.lines as pl, idx}
                {@const toks = pl.text ? tokenLines[idx] ?? [{ text: pl.text, cls: null }] : []}
                <div data-line={pl.i} data-number={pl.i + 1} class:highlight-line={highlightLine === pl.i + 1} data-empty-fence={pl.emptyFence || undefined}>{#each toks as t}{#if t.cls}<span class={t.cls}>{t.text}</span>{:else}{t.text}{/if}{:else}{' '}{/each}</div>
              {/each}
            </div>
          </div>
        {:else}
          {@const mdLines = markdownTokens(block.lines.map((l) => l.text).join("\n"), block.lines[0].i === 0)}
          {#each block.lines as pl, idx}
            {@const hasImg = pl.segments.some((s) => s.type === "img")}
            {@const toks = pl.text ? mdLines[idx] ?? [] : []}
            <div data-line={pl.i} data-number={pl.i + 1} class:highlight-line={highlightLine === pl.i + 1} data-align={pl.align}>{#if hasImg}{#each pl.segments as seg}{#if seg.type === "img"}<span class="inline-picture"><img class="preview-img" use:loadPreview={{ token: seg, path: currentFilePath }} data-raw={seg.raw} alt={seg.alt} loading="lazy" on:error={onPreviewImgError} /></span>{:else}{seg.text}{/if}{/each}{:else}{#each toks as t}{#if t.cls}<span class={t.cls}>{t.text}</span>{:else}{t.text}{/if}{:else}{' '}{/each}{/if}</div>
          {/each}
        {/if}
      {/each}
    </div>
  {/if}
</div>
{#if $current}
  {#key currentFilePath}
    <Minimap bind:this={minimap} {view} pane={view?.scrollDOM ?? contentDiv} highlightVersion={hlVersion}/>
  {/key}
{/if}
</div>

{#if editable && $properties && $current && $current.fields.length}
  <div class="inspector">
    <Properties {site} path={$current.path} keys={$current.fields} text={fileContent} apply={applyProperties}
      editPassword={() => protectionButton?.editIndividual()} disabled={!!conflictMessage || $busy}/>
  </div>
{/if}
</div>

<style>
  .document-loading {
    padding:10px var(--editor-indent); color:var(--muted-fg); font:13px/1.5 var(--font-ui);
    animation:show-loading 1ms 150ms backwards;
  }
  @keyframes show-loading { from { opacity:0; } }
  .save-warning {
    display:flex;
    align-items:center;
    gap:7px;
    padding:7px 12px;
    border-bottom:1px solid var(--border-color);
    font-size:12px;
    color:var(--error-color);
    justify-content:space-between;
    overflow-wrap:anywhere;
  }
  .document-body[hidden] { display:none; }
  .document-body { display:flex; min-height:0; flex:1; position:relative; }
  /* B61. The inspector and sidebar reduce the available writing width independently. */
  .document-pane { container:document / inline-size; }
  .content-root { min-width:0; font: var(--editor-size)/var(--editor-line) var(--font-mono); }
  @container document (min-width:480px) {
    .has-map .content-root::-webkit-scrollbar:vertical,
    .has-map .content-root :global(.cm-scroller::-webkit-scrollbar:vertical) { width:0; }
  }
  .inspector { width:clamp(230px,23vw,320px); max-width:100%; min-height:0; }
  @media(max-width:940px) {
    .inspector { position:absolute; inset:0 0 0 auto; z-index:10; box-shadow:-4px 0 16px #0002; }
  }
  .preview-body {
    width:100%;
    min-height:100%;
    white-space:pre-wrap;
    overflow-wrap:anywhere;
    padding:6px 0 28px;
  }
  .preview-body [data-number] {
    position:relative;
    padding:0 14px 0 var(--editor-indent);
    min-height:var(--editor-line);
  }
  .preview-body [data-number]::before {
    content:attr(data-number);
    position:absolute;
    left:0;
    width:calc(var(--editor-indent) - 17px);
    text-align:right;
    color:var(--line-number);
    user-select:none;
    pointer-events:none;
  }
  /* B177. Paint above the glyph without changing text, wrapping or selection. */
  .preview-body.vim-reading:focus { outline:none; }
  .preview-body.vim-reading { tab-size:4; }
  .preview-body [data-number]:global([data-vim-cursor])::after {
    content:"";
    position:absolute;
    left:var(--read-x);
    top:var(--read-y);
    width:max(var(--read-w), .5ch);
    height:max(var(--read-h), 1em);
    pointer-events:none;
    box-shadow:inset 0 0 0 1px var(--reverse-primary-color);
  }
  .preview-body:focus [data-number]:global([data-vim-cursor="text"])::after {
    background:white;
    mix-blend-mode:difference;
    box-shadow:none;
  }
  .preview-body:focus [data-number]:global([data-vim-cursor="image"])::after {
    box-shadow:inset 0 0 0 2px var(--accent-color);
  }
  .preview-body:focus [data-number]:global([data-vim-cursor]):not(.highlight-line) { background:var(--line-focus); }
  .preview-body:focus .preview-code-block [data-number]:global([data-vim-cursor]):not(.highlight-line) {
    background:linear-gradient(to right, var(--content-bg-color) var(--editor-indent), var(--editor-code-focus) var(--editor-indent));
  }
  .preview-body:focus [data-number]:global([data-vim-cursor])::before { color:var(--reverse-primary-color); }
  /* B178. Visual line selection includes blank rows and keeps syntax colours. */
  .preview-body [data-number]:global([data-vim-selected]) {
    box-shadow:inset 0 0 0 100vmax var(--selection);
  }
  .preview-body [data-number]:global([data-vim-selected])::before { color:var(--accent-strong); }
  .preview-body.vim-reading ::selection { background:var(--selection); }
  .preview-body :global(::highlight(inn-vim-block)) { background:var(--selection); }
  .preview-body :global(img[data-vim-block]) { outline:2px solid var(--accent-color); outline-offset:-2px; }
  /* B171. Reserve half a source line at each edge without adding a numbered row. */
  .preview-code-frame {
    position:relative;
    padding-block:var(--editor-code-gap);
    white-space:normal;
  }
  .preview-code-frame::before {
    content:"";
    position:absolute;
    inset-block:calc(var(--editor-code-gap) - var(--editor-code-edge));
    inset-inline:var(--editor-indent) 0;
    background:var(--editor-code-bg);
    pointer-events:none;
  }
  /* All rows share the longest line's width, so a short row's number can't
     scroll out of its own containing block when a longer line is panned. */
  .preview-code-block {
    --code-left:calc(var(--editor-indent) + var(--editor-code-inset));
    position:relative;
    display:grid;
    grid-template-columns:minmax(max-content, 1fr);
    overflow-x:auto;
    tab-size:4;
  }
  .preview-code-block > [data-number] {
    /* Tab stops must start at the first code column, even with the sticky number. */
    padding-left:var(--code-left);
    text-indent:calc(-1 * var(--code-left));
    white-space:pre;
  }
  .preview-code-block > [data-number]::before {
    position:sticky;
    z-index:1;
    display:inline-block;
    vertical-align:top;
    width:var(--code-left);
    text-indent:0;
    padding-right:calc(17px + var(--editor-code-inset));
    background:linear-gradient(to right,var(--content-bg-color) var(--editor-indent),var(--editor-code-bg) var(--editor-indent));
  }
  .preview-code-block.wrap { grid-template-columns:minmax(0, 1fr); }
  .preview-code-block.wrap > [data-number] {
    text-indent:0;
    white-space:pre-wrap;
    word-break:break-all;
  }
  .preview-code-block.wrap > [data-number]::before { position:absolute; }
  .preview-code-block::-webkit-scrollbar-track:horizontal,
  .content-root :global(.cm-scroller::-webkit-scrollbar-track:horizontal) {
    margin-left:var(--editor-indent);
  }
  .content-root :global(.cm-codeblock-line) {
    white-space: pre;
  }
  .content-root.code-wrap :global(.cm-codeblock-line) {
    white-space: pre-wrap;
  }

  .empty-state {
    min-height:100%;
    padding:24px 12px;
    display:flex;
    flex-direction:column;
    align-items:center;
    justify-content:center;
    gap:20px;
    text-align:center;
    font:13px/1.5 var(--font-ui);
    color:var(--muted-fg);
    user-select:none;
  }
  .empty-logo { opacity:.16; }
  .empty-hints { display:grid; grid-template-columns:auto auto; align-items:center; gap:9px 24px; }
  .empty-hints dt { text-align:right; }
  .empty-hints dd { display:flex; gap:4px; }
  .empty-hints kbd {
    font:12px/18px var(--font-ui);
    padding:0 6px;
    border:1px solid var(--border-color);
    border-bottom-width:2px;
    border-radius:3px;
    background-color:var(--secondary-color);
  }

  /* B43. CodeMirror's zero-width caret buffers must share the image's line box. */
  .content-root :global(.inline-picture) {
    display:inline-block;
    position:relative;
    vertical-align:top;
    width:fit-content;
    max-width:min(100%, 720px);
    white-space:normal;
    margin:0;
  }
  .content-root :global([data-align="center"]) { text-align:center; }
  .content-root :global([data-align="right"]) { text-align:right; }
  .content-root :global(.inline-picture > img) {
    display:block;
    max-width:100%;
    max-height:60vh;
    height:auto;
    object-fit:contain;
    object-position:top left;
    border-radius:6px;
    border:1px solid var(--border-color);
  }
  .content-root :global(.inline-picture.sized > img) { width:100%; }
  :global(.preview-img-broken) {
    opacity: 0.55;
  }

  .highlight-line { background:var(--search-match-bg); }
  .preview-body .highlight-line::before { color:var(--reverse-primary-color); }
</style>
