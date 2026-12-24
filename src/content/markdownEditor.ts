// CMS-04. The workspace editor and Hugo's existing preview use the same Markdown extensions.
import { EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection, Decoration, ViewPlugin } from "@codemirror/view";
import type { DecorationSet, ViewUpdate } from "@codemirror/view";
import { EditorSelection, EditorState } from "@codemirror/state";
import { defaultKeymap, history, historyKeymap, indentMore, indentLess } from "@codemirror/commands";
import { indentUnit, syntaxHighlighting, HighlightStyle, syntaxTree, syntaxTreeAvailable, LanguageDescription, StreamLanguage } from "@codemirror/language";
import type { Language } from "@codemirror/language";
import { openSearchPanel, search, searchKeymap, searchPanelOpen } from "@codemirror/search";
import { anchorSourceRow, fenceKeys, fenceLayout, inCodeFence } from "./codeFences";
import FindPanel from "./FindPanel.svelte";
import { markdown } from "@codemirror/lang-markdown";
import { yamlFrontmatter } from "@codemirror/lang-yaml";
import { languages } from "@codemirror/language-data";
import { tags } from "@lezer/highlight";
import { StyleModule } from "style-mod";

// 앱 CSS 변수 기반 테마
const innTheme = EditorView.theme({
  "&": {
    backgroundColor: "var(--content-bg-color)",
    color: "var(--reverse-primary-color)",
    height: "100%",
    fontSize: "inherit",
    border: "none",
  },
  "&.cm-focused": {
    outline: "none",
  },
  ".cm-scroller": {
    fontFamily: "inherit",
    lineHeight: "inherit",
    overflow: "auto",
  },
  ".cm-content": {
    padding: "6px 0 28px",
    whiteSpace: "pre-wrap",
    wordBreak: "break-all",
    // drawSelection이 .cm-cursor를 그리므로 네이티브 캐럿은 숨김
    caretColor: "transparent",
  },
  ".cm-line": {
    padding: "0 14px 0 0",
  },
  // B50. Keep the same left edge for preview and editor, including wrapped lines.
  ".cm-gutters": {
    border: "none",
    background: "var(--content-bg-color)",
    color: "var(--line-number)",
    userSelect: "none",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    minWidth: "var(--editor-indent)",
    padding: "0 17px 0 4px",
  },
  ".cm-activeLineGutter": {
    background: "var(--line-focus)",
    color: "var(--reverse-primary-color)",
  },
  ".cm-line.cm-activeLine": {
    background: "var(--line-focus)",
  },
  ".cm-cursor": {
    borderLeftColor: "var(--reverse-primary-color)",
    borderLeftWidth: "2px",
  },
  ".cm-selectionBackground": {
    backgroundColor: "var(--selection-inactive) !important",
  },
  "&.cm-focused .cm-selectionBackground": {
    backgroundColor: "var(--selection) !important",
  },
  // 선택 레이어를 콘텐츠 위로 — 기본(-2)에서는 코드블록 줄의 불투명
  // 배경에 가려 선택 영역이 보이지 않는다 (색이 반투명이라 텍스트 위에 얹혀도 자연스러움)
  ".cm-selectionLayer": {
    zIndex: "1 !important",
    pointerEvents: "none",
  },
  // 검색 하이라이트
  ".cm-searchMatch": {
    backgroundColor: "var(--search-match-bg)",
    borderRadius: "2px",
  },
  ".cm-searchMatch.cm-searchMatch-selected": {
    backgroundColor: "var(--search-match-current-bg)",
  },
  // </> 로 열린 이미지 마크다운 코드 (숨김 파일과 같은 주황 계열)
  ".cm-img-code-text": {
    color: "var(--reverse-third-color)",
  },
  // B171. Only the code surface is tinted. The sticky gutter stays neutral.
  ".cm-line.cm-codeblock-line": {
    paddingLeft: "var(--editor-code-inset)",
    backgroundColor: "var(--editor-code-bg)",
  },
  ".cm-line.cm-codeblock-line.cm-activeLine": {
    backgroundColor: "var(--editor-code-focus)",
  },
  ".cm-code-gap": {
    height: "var(--editor-code-gap)",
    position: "relative",
  },
  ".cm-code-gap::before": {
    content: '""',
    position: "absolute",
    left: 0,
    right: 0,
    height: "var(--editor-code-edge)",
    backgroundColor: "var(--editor-code-bg)",
  },
  ".cm-code-gap-start::before": {
    bottom: 0,
  },
  ".cm-code-gap-end::before": {
    top: 0,
  },
  // B59. Keep both actions out of the line layout and connected to tiny images.
  ".cm-img-tools": {
    position: "absolute",
    display: "flex",
    bottom: "max(calc(100% - 34px), min(100%, 30px))",
    left: "max(0px, calc(100% - 70px))",
    zIndex: "3",
    pointerEvents: "none",
    opacity: "0",
    transition: "opacity 0.12s",
    backgroundColor: "var(--popup-bg-color)",
    border: "1px solid var(--border-color)",
    borderRadius: "5px",
    boxShadow: "var(--shadow-toast)",
  },
  ".cm-line[data-align=right] .cm-img-tools": { left: "auto", right: "min(6px, 10%)" },
  ".cm-inline-img-wrap:hover .cm-img-tools, .cm-img-tools:focus-within": {
    opacity: "1",
    pointerEvents: "auto",
  },
  ".cm-img-tools button": {
    display: "grid",
    placeItems: "center",
    padding: "0",
    width: "30px",
    height: "26px",
    font: "12px var(--font-mono)",
    border: "none",
    borderRadius: "4px",
    cursor: "pointer",
    background: "transparent",
    color: "var(--reverse-secondary-color)",
  },
  ".cm-img-tools .cm-img-properties-btn": { font: '16px "Segoe UI Symbol", sans-serif' },
  ".cm-img-tools button:hover, .cm-img-tools button:focus-visible": {
    backgroundColor: "var(--button-hover-bg-color)",
    color: "var(--reverse-primary-color)",
  },
});

/** 선택 영역을 마커로 감싸거나(볼드/이탤릭/코드/밑줄), 이미 감싸져 있으면 제거 */
function toggleWrap(v: EditorView, open: string, close: string = open): boolean {
  const openLen = open.length;
  const closeLen = close.length;
  v.dispatch(
    v.state.changeByRange((range) => {
      const { from, to } = range;
      const selText = v.state.sliceDoc(from, to);
      // 선택 안에 마커 포함: "**text**" 전체를 선택한 경우 → 마커 제거
      if (selText.length >= openLen + closeLen && selText.startsWith(open) && selText.endsWith(close)) {
        return {
          changes: { from, to, insert: selText.slice(openLen, selText.length - closeLen) },
          range: EditorSelection.range(from, to - openLen - closeLen),
        };
      }
      // 선택 밖에 마커가 감싸고 있는 경우: **|text|** → 마커 제거
      const before = v.state.sliceDoc(Math.max(0, from - openLen), from);
      const after = v.state.sliceDoc(to, Math.min(v.state.doc.length, to + closeLen));
      if (before === open && after === close) {
        return {
          changes: [
            { from: from - openLen, to: from },
            { from: to, to: to + closeLen },
          ],
          range: EditorSelection.range(from - openLen, to - openLen),
        };
      }
      // 감싸기
      return {
        changes: [
          { from, insert: open },
          { from: to, insert: close },
        ],
        range: EditorSelection.range(from + openLen, to + openLen),
      };
    }),
  );
  return true;
}

// --- 신택스 하이라이팅 (마크다운 + 코드블록 내부 언어) ---

export const innHighlight = HighlightStyle.define([
  { tag: tags.heading, color: "var(--accent-strong)", fontWeight: "700" },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: [tags.link, tags.url], color: "var(--accent-strong)" },
  { tag: tags.quote, color: "var(--code-comment)" },
  { tag: tags.keyword, color: "var(--code-keyword)" },
  { tag: [tags.string, tags.special(tags.string)], color: "var(--code-string)" },
  { tag: tags.comment, color: "var(--code-comment)", fontStyle: "italic" },
  { tag: tags.meta, color: "var(--muted-fg)" },
  { tag: [tags.number, tags.bool, tags.atom], color: "var(--code-number)" },
  { tag: [tags.function(tags.variableName), tags.function(tags.propertyName), tags.className], color: "var(--code-fn)" },
  { tag: [tags.typeName, tags.standard(tags.tagName), tags.tagName], color: "var(--code-type)" },
  { tag: tags.propertyName, color: "var(--code-prop)" },
  { tag: tags.operator, color: "var(--code-operator)" },
  { tag: tags.punctuation, color: "var(--muted-fg)" },
  // ```tree 박스 문자 전용 (macroName 태그를 커넥터 색으로 전용)
  { tag: tags.macroName, color: "var(--accent-color)" },
]);

// ```tree 전용 미니 하이라이터: 박스 문자(├ └ │ ─ …)와 ASCII 커넥터(+ - |)는
// 강조색, `xhci/` 처럼 /로 끝나는 디렉토리 이름은 타입 색으로 표시
const treeLanguage = StreamLanguage.define({
  token(stream) {
    if (stream.match(/^[│├└┌┬┴┼─┐┤┘┃┣┗┏━+|-]+/)) return "macroName";
    if (stream.match(/^\S+\//)) return "typeName";
    stream.next();
    return null;
  },
});

// ```hexdump 전용: 줄 시작 오프셋은 숫자 색, ASCII 컬럼(|..| 또는 맨 뒤
// 문자열)은 문자열 색, 컬럼 헤더/반복 표시(*)는 주석 색, 헥사 바이트는 기본 색
const hexdumpLanguage = StreamLanguage.define({
  token(stream) {
    // 컬럼 인덱스 헤더: "0  1  2  3 ... F  0123456789ABCDEF"
    if (stream.sol() && stream.match(/^\s*0\s+1\s+2\s+3\b.*$/)) return "comment";
    if (stream.sol() && stream.match(/^[0-9a-fA-F]{4,}:?/)) return "number";
    if (stream.sol() && stream.match(/^\*\s*$/)) return "comment";
    if (stream.match(/^\|[^|]*\|?/)) return "string";
    if (stream.eatSpace()) return null;
    // 헥사 바이트 (2자리 또는 xxd식 4자리 묶음)
    if (stream.match(/^[0-9a-fA-F]{2}(?:[0-9a-fA-F]{2})?(?=\s|$)/)) return null;
    // 그 외 비공백 덩어리 = ASCII 컬럼
    if (stream.match(/^\S+/)) return "string";
    stream.next();
    return null;
  },
});

// 펜스 언어 별칭: language-data에 없는 이름을 지원 언어로 매핑
const FENCE_LANG_ALIASES: Record<string, string> = {
  armasm: "gas",
  "arm-asm": "gas",
  asm: "gas",
  hex: "hexdump",
};

const CUSTOM_FENCE_LANGS: Record<string, Language> = {
  tree: treeLanguage,
  hexdump: hexdumpLanguage,
};

export function resolveFenceLanguage(info: string): { desc?: LanguageDescription; lang?: Language } | null {
  const name = (FENCE_LANG_ALIASES[info.toLowerCase()] ?? info).trim();
  if (!name) return null;
  const custom = CUSTOM_FENCE_LANGS[name.toLowerCase()];
  if (custom) return { lang: custom };
  const desc = LanguageDescription.matchLanguageName(languages, name, true);
  return desc ? { desc } : null;
}

// 프리뷰(비에디터)에서도 하이라이트 클래스가 동작하도록 스타일 모듈을 문서에 마운트
// (에디터 안에서는 CM이 자동으로 마운트하지만, 프리뷰는 CM 밖에서 렌더링된다)
if (innHighlight.module) {
  StyleModule.mount(document, innHighlight.module);
}

// 코드블록(``` 펜스) 줄에 배경을 입혀 옵시디언처럼 블록으로 보이게
const codeLine = Decoration.line({ class: "cm-codeblock-line" });
function buildCodeBlockDecorations(view: EditorView): DecorationSet {
  const offsets = new Set<number>();
  const { doc } = view.state;
  // B52. Hidden delimiters split visibleRanges. Visit each code block once,
  // even when it crosses a hidden boundary or extends beyond the viewport.
  const { from, to } = view.viewport;
  syntaxTree(view.state).iterate({
    from,
    to,
    enter: (node) => {
      if (node.name !== "FencedCode" && node.name !== "CodeBlock") return;
      const startLine = doc.lineAt(Math.max(node.from, from)).number;
      const endLine = doc.lineAt(Math.min(node.to, to)).number;
      for (let l = startLine; l <= endLine; l++) offsets.add(doc.line(l).from);
      return false;
    },
  });
  // B176. A jump can outrun the background parser. Apply the known code inset
  // before the block cursor is measured, without parsing the whole document.
  const pending = !syntaxTreeAvailable(view.state, to);
  if (pending) {
    const last = doc.lineAt(to).number;
    for (let n = doc.lineAt(from).number; n <= last; n++) {
      const offset = doc.line(n).from;
      if (!offsets.has(offset) && inCodeFence(view.state, offset)) offsets.add(offset);
    }
  }
  return Decoration.set(Array.from(offsets, pos => codeLine.range(pos)), pending);
}

const codeBlockPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = buildCodeBlockDecorations(view);
    }
    update(u: ViewUpdate) {
      // 파스 트리는 백그라운드에서 완성되므로 트리 갱신도 감지해야
      // 최초 표시 시(스크롤 전)에도 코드블록이 그려진다
      if (u.docChanged || u.viewportChanged || syntaxTree(u.state) !== syntaxTree(u.startState)) {
        this.decorations = buildCodeBlockDecorations(u.view);
      }
    }
  },
  { decorations: (v) => v.decorations },
);


// B51. Keep the panel lifecycle inside the editor and preserve CodeMirror's search bindings.
const findPanels = new WeakMap<EditorView, FindPanel>();

function createFindPanel(view: EditorView) {
  const dom = document.createElement("div");
  dom.className = "inn-find";
  const panel = new FindPanel({ target: dom, props: { view } });
  findPanels.set(view, panel);
  dom.addEventListener("keydown", panel.onKeydown);
  return {
    dom,
    top: true,
    mount: () => panel.focusFind(),
    update: (update: ViewUpdate) => panel.refresh(update),
    destroy() {
      dom.removeEventListener("keydown", panel.onKeydown);
      findPanels.delete(view);
      panel.$destroy();
    },
  };
}

function openReplacePanel(view: EditorView) {
  if (!searchPanelOpen(view.state)) openSearchPanel(view);
  findPanels.get(view)?.showReplace();
  return true;
}

export function markdownExtensions() {
  return [
    innTheme,
    lineNumbers(),
    highlightActiveLineGutter(),
    highlightActiveLine(),
    history(),
    yamlFrontmatter({ content: markdown({
      codeLanguages: (info) => {
        const resolved = resolveFenceLanguage(info);
        return resolved?.lang ?? resolved?.desc ?? null;
      },
    }) }),
    syntaxHighlighting(innHighlight),
    fenceLayout,
    fenceKeys,
    anchorSourceRow,
    codeBlockPlugin,
    EditorState.allowMultipleSelections.of(true),
    search({ top: true, createPanel: createFindPanel }),
    drawSelection(),
    indentUnit.of("  "),
    keymap.of([
      // 마크다운 서식 토글
      { key: "Mod-b", run: (v) => toggleWrap(v, "**") },
      { key: "Mod-i", run: (v) => toggleWrap(v, "*") },
      { key: "Mod-m", run: (v) => toggleWrap(v, "`") },
      // 밑줄은 md 표준에 없어 HTML 태그 사용
      { key: "Mod-u", run: (v) => toggleWrap(v, "<u>", "</u>") },
      // Tab/Shift+Tab: 줄 맨 앞 스페이스 2칸 추가/제거 (여러 줄 지원)
      { key: "Tab", run: indentMore, shift: indentLess },
      { key: "Mod-h", run: openReplacePanel, scope: "editor search-panel" },
      ...searchKeymap,
      ...defaultKeymap,
      ...historyKeymap,
    ]),
    EditorView.lineWrapping,
  ];
}
