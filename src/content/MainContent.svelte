<script lang="ts">
  import { isConnected, relativeFilePath, selectedCursor, isEditingContent, addToast, gotoLine, lastSavedAt, url } from "../stores";
  import { invoke } from "@tauri-apps/api/core";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { ImagePlus, Settings2, Pencil, Save } from "lucide-svelte";
  import { WorkspaceProfile } from "../types/generated";
  import { session } from "../workspace/session";
  import { bodyStart, imageChange } from "../workspace/frontmatter";
  import { relative, describe, conflict } from "../workspace/api";
  import Properties from "../workspace/Properties.svelte";
  import TopBar from "../topbar/TopBar.svelte";
  import { tick, onMount, onDestroy } from "svelte";
  import { get } from "svelte/store";
  import SavePopup from "./SavePopup.svelte";
  import LogoSVG from "../resource/LogoSVG.svelte";
  import { registerAction, unregisterAction } from "../shortcut";

  import { markdownExtensions, innHighlight, resolveFenceLanguage } from "./markdownEditor";
  // CodeMirror
  import { EditorView, keymap, Decoration, ViewPlugin, WidgetType } from "@codemirror/view";
  import type { DecorationSet, ViewUpdate } from "@codemirror/view";
  import { EditorState, Compartment, RangeSetBuilder, StateEffect, StateField } from "@codemirror/state";
  import { searchPanelOpen } from "@codemirror/search";
  import { markdown } from "@codemirror/lang-markdown";
  import { syntaxTree } from "@codemirror/language";
  import { highlightCode } from "@lezer/highlight";

  export let isMenuOpen: boolean;
  export let toggleMenu: () => void;

  const { api, site, current, busy, dirty, properties } = session();
  let conflictMessage = "";
  let autoSaveError = "";
  let imageInput: HTMLInputElement;
  let fileContent: string = "";
  let editable: boolean = false;
  let showDialog: boolean = false;
  let contentDiv: HTMLDivElement;
  let editorContainer: HTMLDivElement;
  let targetLine: number = 0;
  let targetYFraction: number = 0;

  let isContentChanged: boolean = false;
  // 저장 await 중의 타이핑을 감지하기 위한 변경 세대 카운터
  let changeGen: number = 0;
  // 파일 전환 경합 방지: 마지막 로드 요청만 유효
  let loadSeq: number = 0;
  const autoSaveInterval = 1000 * 5;
  let autoSaveTimer: number | null = null;

  // Search highlight
  let highlightLine: number = 0;
  let highlightEl: HTMLDivElement | null = null;

  // Unsaved changes dialog
  let currentFilePath: string = "";
  let showUnsavedDialog: boolean = false;
  let unsavedAction: "exit" | "switch" | null = null;
  let unsavedSwitchPath: string | null = null;
  let unsavedSwitchCursor: string | null = null;

  // CodeMirror
  let view: EditorView | null = null;
  const editableCompartment = new Compartment();

  function createEditorView() {
    if (view) {
      view.destroy();
      view = null;
    }
    if (!editorContainer) return;

    const state = EditorState.create({
      doc: fileContent,
      selection: { anchor: targetLine < 0 ? bodyStart(fileContent) : 0 },
      extensions: [
        editableCompartment.of(EditorView.editable.of(editable)),
        // 이미지 문법을 실제 이미지로 렌더링 (</> 버튼으로 코드 편집)
        revealedImageRange,
        inlineImagePlugin,
        keymap.of([
          // Ctrl+S / Cmd+S → 저장
          { key: "Mod-s", run: () => { if (editable) showDialog = true; return true; } },
          // Escape → exit edit (검색 패널이 열려있으면 searchKeymap이 먼저 닫도록 양보)
          { key: "Escape", run: (v) => {
            if (searchPanelOpen(v.state)) return false;
            if (editable) { tryExitEdit(); return true; }
            return false;
          }},
        ]),
        ...markdownExtensions(),
        // 문서 변경 감지
        EditorView.updateListener.of(update => {
          if (update.docChanged) {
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

    view = new EditorView({
      state,
      parent: editorContainer,
    });
  }

  // --- Edit mode transitions ---
  // NOTE: view, fileContent must NOT appear directly
  //       in `$:` blocks — Svelte tracks them as reactive dependencies
  //       and would cause infinite re-runs when createEditorView sets `view`.

  function handlePreviewDblClick(e: MouseEvent) {
    if ($current && $relativeFilePath != "") {
      const target = (e.target as HTMLElement).closest('[data-line]');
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
    tick().then(() => {
      createEditorView();
      tick().then(() => {
        if (view) {
          view.focus();
          requestAnimationFrame(() => {
            if (!view) return;
            if (targetLine < 0) {
              view.dispatch({ effects: EditorView.scrollIntoView(view.state.selection.main.head) });
              return;
            }
            const lineNum = Math.min(targetLine + 1, view.state.doc.lines);
            const line = view.state.doc.line(lineNum);
            const vpHeight = view.scrollDOM.clientHeight;
            // EditorView.scrollIntoView 는 layout이 settle된 뒤 처리되므로
            // 직접 scrollTop을 쓰는 것보다 측정 정확도가 높다.
            // y:"start" + yMargin = 프리뷰에서 클릭한 줄이 뷰포트의 어느 높이에
            // 있었는지를 그대로 재현 (yMargin은 viewport top으로부터의 여백).
            view.dispatch({
              selection: { anchor: line.from },
              effects: EditorView.scrollIntoView(line.from, {
                y: "start",
                yMargin: Math.max(0, Math.min(1, targetYFraction)) * vpHeight,
              }),
            });
          });
        }
      });
      startAutoSave();
    });
  }

  function exitEditMode() {
    isEditingContent.set(false);
    if (view) {
      fileContent = view.state.doc.toString();
      // 커서가 있는 줄 번호와 뷰포트 내 상대 위치 저장
      const cursor = view.state.selection.main.head;
      targetLine = view.state.doc.lineAt(cursor).number - 1;
      const lineBlock = view.lineBlockAt(cursor);
      const vpHeight = view.scrollDOM.clientHeight;
      targetYFraction = vpHeight > 0 ? (lineBlock.top - view.scrollDOM.scrollTop) / vpHeight : 0;
      view.destroy();
      view = null;
    }
    tick().then(() => {
      if (contentDiv) {
        // 프리뷰에서 해당 줄을 같은 뷰포트 비율 위치에 놓기
        const lineEl = contentDiv.querySelector(`[data-line="${targetLine}"]`);
        if (lineEl) {
          const containerRect = contentDiv.getBoundingClientRect();
          const lineTop = (lineEl as HTMLElement).offsetTop - contentDiv.offsetTop;
          contentDiv.scrollTop = lineTop - targetYFraction * containerRect.height;
        }
      }
      stopAutoSave();
    });
  }

  // --- Unsaved changes ---

  $: $dirty = isContentChanged;

  function applyProperties(next: string) {
    if (!view) return;
    // Replace only the changed range so Ctrl+Z and the cursor remain useful.
    const old = view.state.doc.toString();
    if (old === next) return;
    let start = 0, end = 0;
    const common = Math.min(old.length, next.length);
    while (start < common && old[start] === next[start]) start++;
    while (end < common - start && old[old.length-end-1] === next[next.length-end-1]) end++;
    view.dispatch({ changes: { from: start, to: old.length-end, insert: next.slice(start, next.length-end) } });
  }

  async function reloadExternal() {
    if (!await ask("편집한 내용을 버리고 저장된 파일을 다시 읽을까요?")) return;
    editable = false;
    await getFileContent(currentFilePath);
  }

  function tryExitEdit() {
    if ($busy) return;
    if (isContentChanged) {
      stopAutoSave();
      unsavedAction = "exit";
      showUnsavedDialog = true;
    } else {
      editable = false;
    }
  }

  function handleFilePathChange(newPath: string) {
    if (!newPath || newPath === currentFilePath) return;
    if ($busy && currentFilePath) {
      relativeFilePath.set(currentFilePath);
      selectedCursor.set(currentFilePath);
      return;
    }

    if (editable && isContentChanged) {
      stopAutoSave();
      unsavedAction = "switch";
      unsavedSwitchPath = newPath;
      unsavedSwitchCursor = get(selectedCursor);
      // 즉시 되돌려서 TopBar/사이드바가 점프하지 않도록
      relativeFilePath.set(currentFilePath);
      selectedCursor.set(currentFilePath);
      showUnsavedDialog = true;
    } else {
      switchToFile(newPath);
    }
  }

  function switchToFile(path: string, cursor?: string) {
    currentFilePath = path;
    relativeFilePath.set(path);
    if (cursor) selectedCursor.set(cursor);
    highlightLine = 0;
    getFileContent(path);
    contentDiv?.scrollTo(0, 0);
    editable = false;
  }

  async function handleUnsavedSave() {
    // 항상 원래 파일(currentFilePath)에 저장
    await saveContent(true, currentFilePath);

    // 저장 완전 실패 시 (SSH 끊김 등) 편집 모드 유지
    if (isContentChanged) {
      showUnsavedDialog = false;
      unsavedAction = null;
      unsavedSwitchPath = null;
      unsavedSwitchCursor = null;
      startAutoSave();
      return;
    }

    showUnsavedDialog = false;
    addToast("File saved.", "success");

    if (unsavedAction === "exit") {
      await getFileContent(currentFilePath);
      editable = false;
    } else if (unsavedAction === "switch" && unsavedSwitchPath) {
      switchToFile(unsavedSwitchPath, unsavedSwitchCursor ?? undefined);
    }
    unsavedAction = null;
    unsavedSwitchPath = null;
    unsavedSwitchCursor = null;
  }

  async function handleUnsavedDiscard() {
    showUnsavedDialog = false;
    isContentChanged = false;

    if (unsavedAction === "exit") {
      await getFileContent(currentFilePath);
      editable = false;
    } else if (unsavedAction === "switch" && unsavedSwitchPath) {
      switchToFile(unsavedSwitchPath, unsavedSwitchCursor ?? undefined);
    }
    unsavedAction = null;
    unsavedSwitchPath = null;
    unsavedSwitchCursor = null;
  }

  function handleUnsavedCancel() {
    gotoLine.set(0);
    showUnsavedDialog = false;
    // stores는 handleFilePathChange에서 이미 되돌림
    unsavedAction = null;
    unsavedSwitchPath = null;
    unsavedSwitchCursor = null;
    startAutoSave();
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
    stopAutoSave();
    loadSeq++; // 진행 중인 로드 응답 무효화
    currentFilePath = "";
    $current = null;
    conflictMessage = "";
    autoSaveError = "";
    fileContent = "";
    isContentChanged = false;
    editable = false;
    showUnsavedDialog = false;
    unsavedAction = null;
    unsavedSwitchPath = null;
    unsavedSwitchCursor = null;
    syncEditorContent();
  }

  // 같은 파일 내에서 검색 결과 라인 클릭 시 (relativeFilePath 변경 없이 gotoLine만 변경)
  // B46. Do not consume the requested line before the new file has finished loading.
  $: if ($gotoLine > 0 && $current && currentFilePath === $relativeFilePath && !showUnsavedDialog) {
    const lineNumber = $gotoLine;
    gotoLine.set(0);
    if (editable && view) {
      const line = view.state.doc.line(Math.min(view.state.doc.lines, lineNumber));
      view.dispatch({ selection: { anchor: line.from }, effects: EditorView.scrollIntoView(line.from, { y: "center" }) });
      view.focus();
    } else {
      highlightLine = lineNumber;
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
  }

  // --- 프리뷰 이미지 렌더링 (옵시디언처럼 ![..](..) 를 실제 이미지로) ---

  type LineSegment =
    | { type: "text"; text: string }
    | { type: "img"; alt: string; src: string };

  const IMAGE_MD_RE = /!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;

  function parseLine(line: string): LineSegment[] {
    const segments: LineSegment[] = [];
    let lastIndex = 0;
    for (const m of line.matchAll(IMAGE_MD_RE)) {
      if (m.index! > lastIndex) {
        segments.push({ type: "text", text: line.slice(lastIndex, m.index) });
      }
      segments.push({ type: "img", alt: m[1], src: m[2] });
      lastIndex = m.index! + m[0].length;
    }
    if (lastIndex < line.length) {
      segments.push({ type: "text", text: line.slice(lastIndex) });
    }
    return segments;
  }

  /** 프리뷰용: ``` 펜스 기준으로 줄들을 텍스트/코드블록 그룹으로 묶음 */
  type PreviewCodeBlock = { kind: "code"; lines: { text: string; i: number }[]; closed: boolean };
  type PreviewTextBlock = { kind: "text"; lines: { segments: LineSegment[]; i: number; text: string }[] };
  type PreviewBlock = PreviewCodeBlock | PreviewTextBlock;

  function toPreviewBlocks(content: string): PreviewBlock[] {
    const blocks: PreviewBlock[] = [];
    let codeBlock: PreviewCodeBlock | null = null;
    let textBlock: PreviewTextBlock | null = null;
    content.split("\n").forEach((text, i) => {
      const fence = /^\s*(```|~~~)/.test(text);
      if (codeBlock) {
        codeBlock.lines.push({ text, i });
        if (fence) {
          codeBlock.closed = true;
          codeBlock = null; // 닫는 펜스
        }
      } else if (fence) {
        codeBlock = { kind: "code", lines: [{ text, i }], closed: false };
        blocks.push(codeBlock);
        textBlock = null;
      } else {
        if (!textBlock) {
          textBlock = { kind: "text", lines: [] };
          blocks.push(textBlock);
        }
        textBlock.lines.push({ segments: parseLine(text), i, text });
      }
    });
    return blocks;
  }

  // 코드블록 줄바꿈 모드: 기본은 횡스크롤(줄바꿈 없음), 버튼으로 wrap 전환
  let codeWrap = false;

  // --- 프리뷰 마크다운 하이라이팅 (에디트 모드와 동일한 모습) ---
  // 에디터가 쓰는 innHighlight를 마크다운 파서로 정적 적용한다 —
  // 제목/굵게/기울임 등이 에디트 모드와 똑같은 색으로 보인다.

  const previewMdParser = markdown().language.parser;
  const mdHlCache = new Map<string, { text: string; cls: string | null }[][]>();

  function markdownTokens(text: string): { text: string; cls: string | null }[][] {
    const cached = mdHlCache.get(text);
    if (cached) return cached;
    if (mdHlCache.size > 300) mdHlCache.clear(); // 파일 전환 누적 방지
    const lines: { text: string; cls: string | null }[][] = [[]];
    try {
      const tree = previewMdParser.parse(text);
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
    mdHlCache.set(text, lines);
    return lines;
  }

  // --- 프리뷰 코드블록 신택스 하이라이팅 ---
  // 에디터와 같은 HighlightStyle을 정적으로 적용한다. 언어 파서는 비동기
  // 로드이므로 캐시 + 버전 카운터로 로드 완료 시 재렌더한다.

  type HlToken = { text: string; cls: string | null };
  const hlCache = new Map<string, HlToken[][]>();
  const hlPending = new Set<string>();
  let hlVersion = 0; // 하이라이트 로드 완료 시 재렌더 트리거

  function fenceLang(fenceLine: string): string {
    const m = /^\s*(?:```|~~~)\s*([\w+#-]*)/.exec(fenceLine);
    return m?.[1] ?? "";
  }

  function codeInnerLines(block: PreviewCodeBlock): { text: string; i: number }[] {
    return block.closed ? block.lines.slice(1, -1) : block.lines.slice(1);
  }

  function highlightTokens(block: PreviewCodeBlock, _v: number): HlToken[][] {
    const inner = codeInnerLines(block);
    const lang = fenceLang(block.lines[0].text);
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

  // CMS-08. Load local/remote attachments from the open workspace, including drafts.
  type PreviewSource = { link: string; path: string };
  function loadPreview(image: HTMLImageElement, source: PreviewSource) {
    let generation = 0;
    async function update({ link, path }: PreviewSource) {
      const request = ++generation;
      if (/^(https?:)?\/\//.test(link) || link.startsWith("data:image/")) {
        image.src = link;
        return;
      }
      try {
        const src = await api.image(relative(path), link);
        if (generation === request) image.src = src;
      } catch {
        if (generation !== request) return;
        const base = get(url);
        if (site.hugo_tools && base) {
          try { image.src = new URL(link, base).toString(); return; } catch { /* show Markdown */ }
        }
        image.dispatchEvent(new Event("error"));
      }
    }
    update(source);
    return { update, destroy: () => { generation++; } };
  }

  function onPreviewImgError(e: Event) {
    // 로드 실패(서버 미기동, 아직 동기화 전 등) 시 마크다운 원문으로 폴백
    const img = e.currentTarget as HTMLImageElement;
    const fallback = document.createElement("span");
    fallback.className = "preview-img-broken";
    fallback.textContent = `![${img.alt}](${img.dataset.rawSrc ?? img.src})`;
    img.replaceWith(fallback);
  }

  // --- 에디터 모드 인라인 이미지 (옵시디언 라이브 프리뷰 방식) ---
  // 항상 이미지로 표시. 이미지에 호버하면 </> 버튼이 나타나고,
  // 누르면 해당 이미지의 마크다운 코드가 잠깐 열린다 (커서가 벗어나면 다시 이미지).

  const revealImage = StateEffect.define<{ from: number; to: number } | null>();

  /** 버튼으로 "코드 보기"를 요청한 이미지 문법 범위 (편집을 따라 이동).
      커서가 범위를 벗어나는 순간 자동으로 해제된다 — 그래야 이후에
      주변을 클릭해도 코드가 다시 열리지 않는다. */
  const revealedImageRange = StateField.define<{ from: number; to: number } | null>({
    create: () => null,
    update(value, tr) {
      let v = value;
      if (v) {
        v = { from: tr.changes.mapPos(v.from), to: tr.changes.mapPos(v.to, 1) };
      }
      for (const e of tr.effects) {
        if (e.is(revealImage)) v = e.value;
      }
      if (v && tr.selection) {
        const head = tr.state.selection.main.head;
        if (head < v.from || head > v.to) v = null;
      }
      return v;
    },
  });

  class InlineImageWidget extends WidgetType {
    /** withButton=false: 코드가 열린 상태에서 문법 아래에 같이 보여주는 이미지 */
    constructor(
      readonly rawSrc: string,
      readonly alt: string,
      readonly path: string,
      readonly withButton: boolean,
      readonly matchLen: number,
    ) {
      super();
    }
    eq(other: InlineImageWidget) {
      return other.path === this.path && other.rawSrc === this.rawSrc
        && other.alt === this.alt
        && other.withButton === this.withButton
        && other.matchLen === this.matchLen;
    }
    toDOM(view: EditorView) {
      const wrap = document.createElement("span");
      wrap.className = "cm-inline-img-wrap";

      const img = document.createElement("img");
      img.className = "cm-inline-img";
      img.alt = this.alt;
      img.loading = "lazy";
      img.onerror = () => {
        const fallback = document.createElement("span");
        fallback.className = "cm-inline-img-broken";
        fallback.textContent = `![${this.alt}](${this.rawSrc})`;
        img.replaceWith(fallback);
      };
      loadPreview(img, { link: this.rawSrc, path: this.path });
      wrap.append(img);

      if (this.withButton) {
        const btn = document.createElement("button");
        btn.className = "cm-img-code-btn";
        btn.type = "button";
        btn.textContent = "</>";
        btn.title = "Edit markdown";
        btn.addEventListener("mousedown", (e) => {
          e.preventDefault();
          e.stopPropagation();
          const pos = view.posAtDOM(wrap);
          view.dispatch({
            effects: revealImage.of({ from: pos, to: pos + this.matchLen }),
            selection: { anchor: pos },
          });
          view.focus();
        });
        wrap.append(btn);
      }
      return wrap;
    }
  }

  function buildImageDecorations(view: EditorView): { deco: DecorationSet; atomic: DecorationSet } {
    const deco = new RangeSetBuilder<Decoration>();
    // atomic에는 "접힌(이미지로 대체된)" 범위만 넣는다 —
    // 열린 코드의 색칠 mark까지 넣으면 글자 단위 편집이 막힌다
    const atomic = new RangeSetBuilder<Decoration>();
    const { state } = view;
    const revealed = state.field(revealedImageRange);
    for (const { from, to } of view.visibleRanges) {
      const text = state.doc.sliceString(from, to);
      for (const m of text.matchAll(IMAGE_MD_RE)) {
        const start = from + m.index!;
        const end = start + m[0].length;
        // </> 버튼으로 연 이미지만 코드 표시 — 커서가 범위를 벗어나면
        // revealedImageRange가 스스로 해제된다.
        // (그 외에는 atomicRanges가 커서의 문법 내부 진입 자체를 막는다)
        const revealedHere = revealed != null && revealed.from <= end && revealed.to >= start;
        if (revealedHere) {
          // 열린 코드는 주황 계열로 구분해서 표시
          deco.add(start, end, Decoration.mark({ class: "cm-img-code-text" }));
          // 코드가 열린 동안에도 이미지는 문법 아래에 같이 표시
          deco.add(
            end,
            end,
            Decoration.widget({
              widget: new InlineImageWidget(m[2], m[1], currentFilePath, false, m[0].length),
              side: 1,
            }),
          );
        } else {
          const collapsed = Decoration.replace({
            widget: new InlineImageWidget(m[2], m[1], currentFilePath, true, m[0].length),
          });
          deco.add(start, end, collapsed);
          atomic.add(start, end, collapsed);
        }
      }
    }
    return { deco: deco.finish(), atomic: atomic.finish() };
  }

  const inlineImagePlugin = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      atomics: DecorationSet;
      constructor(view: EditorView) {
        ({ deco: this.decorations, atomic: this.atomics } = buildImageDecorations(view));
      }
      update(u: ViewUpdate) {
        if (u.docChanged || u.selectionSet || u.viewportChanged) {
          ({ deco: this.decorations, atomic: this.atomics } = buildImageDecorations(u.view));
        }
      }
    },
    {
      decorations: (v) => v.decorations,
      // 이미지로 접힌 문법은 커서가 내부로 들어갈 수 없는 하나의 단위로 취급
      // (주변 클릭/화살표 이동으로 코드가 튀어나오는 것 방지)
      provide: (plugin) =>
        EditorView.atomicRanges.of(
          (view) => view.plugin(plugin)?.atomics ?? Decoration.none,
        ),
    },
  );

  function scrollToHighlight() {
    tick().then(() => {
      if (highlightEl) {
        highlightEl.scrollIntoView({ block: "center", behavior: "smooth" });
      }
    });
  }

  // --- Shortcuts ---

  onMount(() => {
    registerAction("save", () => {
      if (editable) showDialog = true;
    });
    registerAction("exit-edit", () => {
      if (editable) tryExitEdit();
    });
  });

  // --- File operations ---

  async function getFileContent(filePath: string) {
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
      const pendingLine = get(gotoLine);
      if (pendingLine > 0) {
        highlightLine = pendingLine;
        gotoLine.set(0);
        scrollToHighlight();
      }
    } catch (error) {
      if (seq !== loadSeq) return;
      isContentChanged = false;
      gotoLine.set(0);
      addToast(describe(error));
      relativeFilePath.set("");
    }
  }

  function startAutoSave() {
    if (!autoSaveTimer && !conflictMessage) {
      autoSaveTimer = setInterval(() => {
        saveContent(false, currentFilePath);
      }, autoSaveInterval);
    }
  }

  function stopAutoSave() {
    if (autoSaveTimer) {
      clearInterval(autoSaveTimer);
      autoSaveTimer = null;
    }
  }

  // "ok" = 저장+동기화 성공, "sync_failed" = 저장은 됐지만 이미지 동기화 실패,
  // "save_failed" = 저장 자체가 실패 (SSH 끊김 등)
  type SaveResult = "ok" | "sync_failed" | "save_failed";

  async function saveContent(manual: boolean = false, savePath?: string): Promise<SaveResult> {
    if (!manual && !isContentChanged) return "ok";
    const doc = $current;
    if (!doc || doc.path !== relative(savePath ?? currentFilePath) || $busy || conflictMessage) return "save_failed";
    if (view) fileContent = view.state.doc.toString();
    const genAtSave = changeGen;
    const seq = loadSeq;
    const input = doc.text.includes("\r\n") ? fileContent.replace(/\n/g, "\r\n") : fileContent;
    $busy = true;
    try {
      const { document, synced } = await api.save(doc, input, manual);
      if (seq !== loadSeq) return "save_failed";
      $current = document;
      autoSaveError = "";
      if (changeGen === genAtSave) {
        fileContent = document.text.replace(/\r\n/g, "\n");
        syncEditorContent();
        isContentChanged = false;
      } else if (input !== document.text) {
        conflictMessage = "저장 중 원문이 바뀌었습니다. 편집본을 복사한 뒤 파일을 다시 읽으세요.";
        stopAutoSave();
      }
      isConnected.set(true);
      lastSavedAt.set(new Date());
      return synced ? "ok" : "sync_failed";
    } catch (error) {
      if (seq !== loadSeq) return "save_failed";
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

  async function attach(file: File, editor: EditorView) {
    const doc = $current;
    if (!doc || $busy || conflictMessage) return;
    $busy = true;
    try {
      const savedPath = await api.attach(doc, file);
      if (editor !== view || doc.path !== $current?.path) return;
      const { from, to } = editor.state.selection.main;
      const changes = imageChange(editor.state.doc.toString(), from, to, savedPath);
      editor.dispatch({
        changes,
        selection: { anchor: changes.from + changes.insert.length },
        scrollIntoView: true,
      });
      editor.focus();
    } catch (error) {
      if (conflict(error)) { conflictMessage = describe(error); stopAutoSave(); }
      else addToast(describe(error));
    } finally { $busy = false; }
  }

  // --- Image paste ---

  function handlePaste(event: ClipboardEvent, cmView: EditorView): boolean {
    const image = Array.from(event.clipboardData?.files ?? []).find(file => file.type.startsWith("image/"));
    if (image) {
      event.preventDefault();
      attach(image, cmView);
      return true;
    }
    if (!site.hugo_tools) return false;

    // 텍스트 붙여넣기: 외부 이미지 참조가 있으면 가로채서 sync 후 삽입
    const pastedText = event.clipboardData?.getData("text/plain");
    if (pastedText && hasExternalImageRefs(pastedText, currentFilePath)) {
      event.preventDefault();
      (async () => {
        try {
          const synced: string = await invoke("sync_pasted_refs", {
            filePath: currentFilePath,
            pastedText,
          });
          if (view !== cmView) return;
          const pos = cmView.state.selection.main.head;
          cmView.dispatch({
            changes: { from: pos, insert: synced },
          });
          isContentChanged = true;
          addToast("Image links synced.", "success");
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
    loadSeq++;
    stopAutoSave();
    if (view) { view.destroy(); view = null; }
    unregisterAction("save");
    unregisterAction("exit-edit");
  });
</script>

<SavePopup show={showDialog}
  closeSave={() => {
    showDialog = false;
    editable = true;
  }}
  handleSave={async () => {
    const result = await saveContent(true, currentFilePath);
    showDialog = false;
    if (result === "ok" && !isContentChanged) {
      addToast("File saved.", "success");
      editable = false;
    } else if (result === "sync_failed") {
      addToast("File saved, but image sync failed.", "info");
    }
    // save_failed: saveContent가 이미 원인 토스트를 띄움 — 편집 모드 유지
  }}
/>

<SavePopup show={showUnsavedDialog}
  title="Unsaved Changes"
  message="You have unsaved changes."
  saveLabel="Save"
  discardLabel="Discard"
  cancelLabel="Cancel"
  closeSave={handleUnsavedCancel}
  handleSave={handleUnsavedSave}
  handleDiscard={handleUnsavedDiscard}
/>

<!-- B49. Share the existing tab row. Only an actual save error gets a separate line. -->
<TopBar {isMenuOpen} {toggleMenu}>
  {#if $current}
    {#if editable}
      <input type="file" hidden bind:this={imageInput} accept="image/jpeg,image/png,image/gif,image/webp"
        on:change={() => {
          const image = imageInput.files?.[0];
          if (image && view) attach(image, view);
          imageInput.value = "";
        }}/>
      <button class="doc-tool" aria-label="이미지" title="이미지 첨부" disabled={$busy || !!conflictMessage}
        on:click={() => imageInput.click()}><ImagePlus size={15}/></button>
      {#if site.profile !== WorkspaceProfile.Markdown}
        <button class="doc-tool" aria-label="글 속성" title="글 속성" aria-pressed={$properties}
          on:click={() => $properties = !$properties}><Settings2 size={15}/></button>
      {/if}
      <button class="doc-tool" aria-label="저장" title="저장" disabled={$busy || !!conflictMessage}
        on:click={() => saveContent(true, currentFilePath)}><Save size={15}/></button>
    {:else}
      <button class="doc-tool" aria-label="편집" title="편집" on:click={() => { targetLine = -1; editable = true; }}>
        <Pencil size={15}/>
      </button>
    {/if}
  {/if}
</TopBar>

{#if $current}
  {#if conflictMessage || autoSaveError}
    <div class="save-warning" role="alert">
      {conflictMessage || autoSaveError}
      {#if conflictMessage}<button on:click={reloadExternal}>파일 다시 읽기</button>{/if}
    </div>
  {/if}
{/if}
<div class="document-body">
<div class="relative flex-1 min-w-0 min-h-0">
{#if currentFilePath && fileContent.includes("```")}
  <button
    class="code-wrap-btn"
    class:active={codeWrap}
    title={codeWrap ? "코드블록: 줄바꿈 (클릭 시 횡스크롤)" : "코드블록: 횡스크롤 (클릭 시 줄바꿈)"}
    on:click={() => (codeWrap = !codeWrap)}
  >
    {codeWrap ? "Wrap: on" : "Wrap: off"}
  </button>
{/if}
<div bind:this={contentDiv}
  class="{editable ? 'overflow-hidden' : 'overflow-y-auto'} h-full w-full content-root"
  class:code-wrap={codeWrap}
  style="font-family: var(--font-mono); font-size: 16px; line-height: 24px;">
  {#if editable}
    <div bind:this={editorContainer} class="h-full w-full"></div>
  {:else if !currentFilePath}
    <!-- 빈 상태: 파일 미선택 -->
    <div class="empty-state">
      <div class="empty-logo"><LogoSVG /></div>
      <p class="empty-title">왼쪽에서 글을 선택하거나 새 글을 만드세요.</p>
      <div class="empty-hints">
        <span><kbd>더블 클릭</kbd> 편집</span>
        <span><kbd>Ctrl+S</kbd> 저장</span>
        <span><kbd>F2</kbd> 이름 변경</span>
        <span><kbd>Esc</kbd> 편집 종료</span>
      </div>
    </div>
  {:else}
    <div
      tabindex="0"
      role="button"
      class="break-all w-full min-h-full whitespace-pre-wrap p-4"
      style="border: 1px solid transparent; border-radius: 8px;"
      on:dblclick={handlePreviewDblClick}
    >
      {#each toPreviewBlocks(fileContent) as block}
        {#if block.kind === "code"}
          {@const inner = codeInnerLines(block)}
          {@const tokenLines = highlightTokens(block, hlVersion)}
          <!-- 펜스(```) 줄은 숨기고 내부 코드만 표시. 컨테이너의 data-line은
               여백 클릭 시 더블클릭 편집이 문서 맨 위로 튀지 않게 하는 폴백 -->
          <div class="preview-code-block" class:wrap={codeWrap}
            data-line={inner[0]?.i ?? block.lines[0].i}>
            {#each inner as pl, idx}
              {@const toks = tokenLines[idx] ?? [{ text: pl.text, cls: null }]}
              {#if highlightLine === pl.i + 1}
                <div data-line={pl.i} class="highlight-line" bind:this={highlightEl}>{#each toks as t}{#if t.cls}<span class={t.cls}>{t.text}</span>{:else}{t.text}{/if}{:else}{' '}{/each}</div>
              {:else}
                <div data-line={pl.i}>{#each toks as t}{#if t.cls}<span class={t.cls}>{t.text}</span>{:else}{t.text}{/if}{:else}{' '}{/each}</div>
              {/if}
            {/each}
          </div>
        {:else}
          {@const mdLines = markdownTokens(block.lines.map((l) => l.text).join("\n"))}
          {#each block.lines as pl, idx}
            {@const hasImg = pl.segments.some((s) => s.type === "img")}
            {@const toks = mdLines[idx] ?? []}
            {#if highlightLine === pl.i + 1}
              <div data-line={pl.i} class="highlight-line" bind:this={highlightEl}>{#if hasImg}{#each pl.segments as seg}{#if seg.type === "img"}<img class="preview-img" use:loadPreview={{ link: seg.src, path: currentFilePath }} data-raw-src={seg.src} alt={seg.alt} loading="lazy" on:error={onPreviewImgError} />{:else}{seg.text}{/if}{/each}{:else}{#each toks as t}{#if t.cls}<span class={t.cls}>{t.text}</span>{:else}{t.text}{/if}{:else}{' '}{/each}{/if}</div>
            {:else}
              <div data-line={pl.i}>{#if hasImg}{#each pl.segments as seg}{#if seg.type === "img"}<img class="preview-img" use:loadPreview={{ link: seg.src, path: currentFilePath }} data-raw-src={seg.src} alt={seg.alt} loading="lazy" on:error={onPreviewImgError} />{:else}{seg.text}{/if}{/each}{:else}{#each toks as t}{#if t.cls}<span class={t.cls}>{t.text}</span>{:else}{t.text}{/if}{:else}{' '}{/each}{/if}</div>
            {/if}
          {/each}
        {/if}
      {/each}
    </div>
  {/if}
</div>
</div>

{#if editable && $properties && $current && site.profile !== WorkspaceProfile.Markdown}
  <div class="inspector">
    <Properties {site} path={$current.path} text={fileContent} apply={applyProperties} disabled={!!conflictMessage}/>
  </div>
{/if}
</div>

<style>
  .doc-tool {
    display:flex;
    align-items:center;
    justify-content:center;
    width:26px;
    height:26px;
    padding:0;
    border:0;
    border-radius:4px;
    background:transparent;
    box-shadow:none;
    color:var(--reverse-secondary-color);
  }
  .doc-tool:hover:not(:disabled) { background:var(--button-hover-bg-color); color:var(--reverse-primary-color); }
  .doc-tool[aria-pressed=true] { color:var(--accent-strong); background:var(--accent-tint); }
  .doc-tool:disabled { opacity:.5; }
  .save-warning { display:flex; align-items:center; gap:7px; padding:7px 12px; border-bottom:1px solid var(--border-color); font-size:12px; }
  .save-warning { color:var(--error-color); justify-content:space-between; overflow-wrap:anywhere; }
  .document-body { display:flex; min-height:0; flex:1; position:relative; }
  .inspector { width:245px; max-width:100%; min-height:0; }
  @media(max-width:880px) { .inspector { position:absolute; top:0; bottom:0; right:0; z-index:10; box-shadow:-10px 0 24px #182f3c0d; } }
  .code-wrap-btn {
    position: absolute;
    top: 0.5rem;
    right: 1.25rem;
    z-index: 10;
    padding: 2px 10px;
    font-size: 11px;
    font-family: var(--font-ui);
    background-color: var(--popup-bg-color);
    color: var(--reverse-secondary-color);
    border: 1px solid var(--border-color);
    border-radius: 6px;
    box-shadow: none;
    opacity: 0.75;
  }
  .code-wrap-btn:hover {
    opacity: 1;
  }
  .code-wrap-btn.active {
    background-color: var(--accent-tint);
    color: var(--accent-strong);
    border-color: var(--accent-color);
  }

  /* 프리뷰 코드블록: 하나의 블록으로 감싸고 기본은 횡스크롤 */
  .preview-code-block {
    background-color: var(--code-block-bg);
    border: 1px solid var(--code-block-border);
    border-radius: 8px;
    padding: 0.5rem 0.75rem;
    margin: 0.25rem 0;
    overflow-x: auto;
  }
  .preview-code-block > div {
    white-space: pre;
    width: max-content;
    min-width: 100%;
  }
  .preview-code-block.wrap > div {
    white-space: pre-wrap;
    width: auto;
  }

  /* 에디터 코드블록: 기본 횡스크롤(줄바꿈 없음), .code-wrap이면 줄바꿈 */
  .content-root :global(.cm-codeblock-line) {
    white-space: pre;
  }
  .content-root.code-wrap :global(.cm-codeblock-line) {
    white-space: pre-wrap;
  }

  .empty-state {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1rem;
    font-family: var(--font-ui);
    font-size: 13px;
    color: var(--reverse-secondary-color);
    user-select: none;
  }
  .empty-logo {
    opacity: 0.25;
    margin-bottom: 0.5rem;
  }
  .empty-title {
    opacity: 0.7;
  }
  .empty-hints {
    display: flex;
    gap: 1.25rem;
    flex-wrap: wrap;
    justify-content: center;
    opacity: 0.55;
    font-size: 12px;
  }
  .empty-hints kbd {
    font-family: var(--font-ui);
    font-size: 11px;
    padding: 1px 5px;
    border: 1px solid var(--border-color);
    border-bottom-width: 2px;
    border-radius: 4px;
    background-color: var(--secondary-color);
    margin-right: 4px;
  }

  .preview-img {
    display: block;
    max-width: min(100%, 720px);
    max-height: 60vh;
    margin: 0.5rem 0;
    border-radius: 8px;
    border: 1px solid var(--border-color);
  }
  :global(.preview-img-broken) {
    opacity: 0.55;
  }

  .highlight-line {
    background-color: var(--search-match-bg, rgba(255, 213, 79, 0.25));
    border-radius: 2px;
    margin: 0 -0.25rem;
    padding: 0 0.25rem;
  }
</style>
