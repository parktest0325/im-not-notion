// B43, B52, B59. Keep image layout and source folding independent of the active site.
import { EditorView, Decoration, ViewPlugin, WidgetType, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { RangeSetBuilder, StateEffect, StateField } from "@codemirror/state";
import { searchPanelOpen } from "@codemirror/search";
import { fenceLayout, inCodeFence } from "./codeFences";
import { inlineImages, type InlineImage } from "./inlineImages";
import { previewCache } from "./previewCache";
import { relative, type WorkspaceApi } from "../workspace/api";
import type { WorkspaceInfo } from "../types/generated";

export function imageAlignment(token: InlineImage) {
  return token.align?.replace(/^float-/, "");
}

export function imageView(
  site: WorkspaceInfo,
  api: WorkspaceApi,
  currentPath: () => string,
  edit: (token: InlineImage, offset: number, target: HTMLElement) => void,
) {
  // CMS-08. Load local/remote attachments from the open workspace, including drafts.
  const previews = previewCache(api.image);
  type PreviewSource = { token: InlineImage; path: string };
  function loadPreview(image: HTMLImageElement, source: PreviewSource) {
    let generation = 0;
    let active: string | undefined;
    async function update({ token, path }: PreviewSource) {
      const link = token.src;
      const box = image.parentElement!;
      image.title = token.title ?? "";
      image.alt = token.alt;
      box.style.width = token.width ?? "";
      box.style.maxWidth = token.maxWidth ? `min(100%, ${token.maxWidth})` : "";
      box.classList.toggle("sized", !!token.width);
      // B95. Attribute-only changes must not reset the source or restart decoding.
      const key = JSON.stringify([path, link]);
      if (key === active && !image.classList.contains("preview-img-broken")) return;
      active = key;
      const request = ++generation;
      image.classList.remove("preview-img-broken");
      if (/^(https?:)?\/\//.test(link) || link.startsWith("data:image/")) {
        image.src = link;
        return;
      }
      try {
        const value = previews.source(relative(path), link);
        if (typeof value === "string") {
          image.src = value;
          return;
        }
        const src = await value;
        if (generation === request && path === currentPath()) image.src = src;
      } catch {
        if (generation !== request || path !== currentPath()) return;
        active = undefined;
        const base = site.site_url;
        if (site.capabilities.sync_images && base) {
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
    // Keep the toolbar available for replacing a missing image.
    img.classList.add("preview-img-broken");
    img.alt = img.dataset.raw ?? img.alt;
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
    constructor(
      readonly token: InlineImage,
      readonly path: string,
      readonly withButton: boolean,
    ) {
      super();
    }
    eq(other: InlineImageWidget) {
      return other.path === this.path && other.token.raw === this.token.raw && other.withButton === this.withButton;
    }
    toDOM(view: EditorView) {
      const wrap = document.createElement("span");
      wrap.className = "inline-picture cm-inline-img-wrap";
      const img = document.createElement("img");
      img.className = "cm-inline-img";
      img.alt = this.token.alt;
      img.dataset.raw = this.token.raw;
      img.loading = "lazy";
      img.onload = () => { if (img.isConnected) view.requestMeasure(); };
      img.onerror = (event) => {
        if (event instanceof Event) onPreviewImgError(event);
        if (wrap.isConnected) view.requestMeasure();
      };
      wrap.append(img);
      loadPreview(img, { token: this.token, path: this.path });

      if (this.withButton) {
        // B59. Only explicit actions open source or properties, never the image itself.
        const tools = document.createElement("span");
        tools.className = "cm-img-tools";
        const action = (name: string, label: string, title: string, run: (pos: number) => void) => {
          const button = document.createElement("button");
          button.type = "button";
          button.className = name;
          button.textContent = label;
          button.title = title;
          button.setAttribute("aria-label", title);
          button.addEventListener("mousedown", event => event.preventDefault());
          button.addEventListener("click", event => {
            event.stopPropagation();
            run(view.posAtDOM(wrap));
          });
          tools.append(button);
        };
        action("cm-img-code-btn", "</>", "Markdown 원문 편집", pos => {
          view.dispatch({
            effects: revealImage.of({ from: pos, to: pos + this.token.raw.length }),
            selection: { anchor: pos },
          });
          view.focus();
        });
        action("cm-img-properties-btn", "⚙︎", "이미지 속성 편집", pos => edit(this.token, pos, wrap));
        wrap.append(tools);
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
    const finding = searchPanelOpen(state);
    for (const { from, to } of view.visibleRanges) {
      const text = state.doc.sliceString(from, to);
      for (const token of inlineImages(text, site.capabilities.image_syntax)) {
        const start = from + token.from;
        if (start < state.field(fenceLayout).body || inCodeFence(state, start)) continue;
        const end = start + token.raw.length;
        // B51. A selected match in the alt text, link or size needs to be visible.
        if (finding && state.selection.ranges.some(r => !r.empty && r.from < end && r.to > start)) continue;
        const revealedHere = revealed != null && revealed.from < end && revealed.to > start;
        if (revealedHere) {
          // 열린 코드는 주황 계열로 구분해서 표시
          deco.add(start, end, Decoration.mark({ class: "cm-img-code-text" }));
          // 코드가 열린 동안에도 이미지는 문법 아래에 같이 표시
          deco.add(
            end,
            end,
            Decoration.widget({
              widget: new InlineImageWidget(token, currentPath(), false),
              side: 1,
            }),
          );
        } else {
          const row = state.doc.lineAt(start);
          const align = imageAlignment(token);
          if (align && row.text.trim() === token.raw) {
            deco.add(row.from, row.from, Decoration.line({ attributes: { "data-align": align } }));
          }
          const collapsed = Decoration.replace({
            widget: new InlineImageWidget(token, currentPath(), true),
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
        // B95. Moving the caret only matters for search matches and revealed Markdown.
        const finding = searchPanelOpen(u.state);
        if (u.docChanged || u.viewportChanged || (finding && u.selectionSet) ||
            finding !== searchPanelOpen(u.startState) ||
            u.state.field(revealedImageRange) !== u.startState.field(revealedImageRange)) {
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

  return { loadPreview, clearPreviews: previews.clear, onPreviewImgError, extensions: [revealedImageRange, inlineImagePlugin] };
}
