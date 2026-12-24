// B61. Reuse rendered line boxes and the editor's existing height map. The canvas
// is only as tall as the pane, even for documents much larger than a screen.
import { syntaxTree } from "@codemirror/language";
import type { EditorView } from "@codemirror/view";
import { highlightTree, tagHighlighter } from "@lezer/highlight";
import { fenceLayout, sourceRow } from "./codeFences";
import { innHighlight } from "./markdownEditor";
import type { MapLayout } from "./minimap";

// Off-screen CodeMirror lines have no DOM or computed styles. Use the same
// highlighting rules, with CSS variable names as the labels for canvas colors.
const colors = tagHighlighter(innHighlight.specs.flatMap(({ tag, color }) => {
  const key = /^var\((--[\w-]+)\)$/.exec(color)?.[1];
  return key ? [{ tag, class: key }] : [];
}));

// D2Coding uses two cells for Korean text. Return an offset that won't split
// a UTF-16 pair even when the last cell is occupied by an emoji.
function fit(text: string, from: number, cells: number) {
  let i = from;
  while (i < text.length && cells > 0) {
    const code = text.codePointAt(i)!;
    cells -= code >= 0x1100 && (code < 0x2000 || code >= 0x2e80) ? 2 : 1;
    i += code > 0xffff ? 2 : 1;
  }
  return i;
}

export type SmallImage = { bitmap: HTMLCanvasElement; width: number; left: number };

// Remember only a small raster, never the full attachment or a second image request.
function remember(pictures: Map<string, SmallImage>, img: HTMLImageElement, left: number, width: number) {
  const key = img.dataset.raw;
  if (!key || key.length > 2048 || !width) return;
  let bitmap = pictures.get(key)?.bitmap;
  if (!bitmap) {
    bitmap = document.createElement("canvas");
    const scale = Math.min(1, 160 / Math.max(img.naturalWidth, img.naturalHeight));
    bitmap.width = Math.ceil(img.naturalWidth * scale);
    bitmap.height = Math.ceil(img.naturalHeight * scale);
    bitmap.getContext("2d")?.drawImage(img, 0, 0, bitmap.width, bitmap.height);
    if (pictures.size >= 64) pictures.delete(pictures.keys().next().value!);
  }
  pictures.set(key, { bitmap, left, width });
}

export function paintMinimap(
  canvas: HTMLCanvasElement, pane: HTMLElement, map: MapLayout, view: EditorView | null,
  pictures: Map<string, SmallImage>,
) {
  const ctx = canvas.getContext("2d");
  if (!ctx || !map.scale || !map.length) return;
  // Supersample the tiny glyphs, keeping memory bounded on high-DPI displays.
  const ratio = Math.min(4, Math.max(2, window.devicePixelRatio * 2));
  const width = canvas.clientWidth, height = canvas.clientHeight;
  canvas.width = Math.ceil(width * ratio);
  canvas.height = Math.ceil(height * ratio);
  const yScale = map.length / pane.scrollHeight;
  const style = getComputedStyle(pane);
  const lineHeight = parseFloat(style.lineHeight);
  const ink = style.color;
  const cell = view?.defaultCharacterWidth || parseFloat(style.fontSize) / 2;
  const readable = lineHeight * yScale >= 1.5;
  ctx.setTransform(map.scale * ratio, 0, 0, yScale * ratio, 5 * ratio, 0);
  ctx.font = style.fontSize + " " + style.fontFamily;
  ctx.textBaseline = "middle";
  ctx.imageSmoothingQuality = "high";

  const run = (text: string, left: number, middle: number, color: string) => {
    if (!text.trim()) return;
    ctx.fillStyle = color;
    if (readable) {
      ctx.fillText(text, left, middle);
    } else {
      // Below one glyph of height keep the spaces between words and their colors.
      let x = left;
      for (const word of text.matchAll(/\S+|\s+/g)) {
        const w = word[0].replace(/[^\x00-\xff]/gu, "xx").length * cell;
        if (word[0].trim()) ctx.fillRect(x, middle - lineHeight * .31, w, lineHeight * .62);
        x += w;
        if (x * map.scale > width) break;
      }
    }
  };

  const top = pane.getBoundingClientRect().top - pane.scrollTop;
  const indent = view ? 0 : parseFloat(style.getPropertyValue("--editor-indent"));
  const range = document.createRange();
  const palette = new Map<string, string>();
  const rendered = new Set<number>();
  const rows = pane.querySelectorAll<HTMLElement>(view ? ".cm-content > .cm-line" : ".preview-body [data-number]");
  for (const row of rows) {
    if (view) rendered.add(view.posAtDOM(row));
    const rect = row.getBoundingClientRect();
    const start = rect.left + indent;
    for (const child of row.childNodes) {
      if (child instanceof HTMLElement && child.classList.contains("inline-picture")) {
        const img = child.querySelector("img");
        if (img?.complete && img.naturalWidth) {
          const box = img.getBoundingClientRect();
          ctx.drawImage(img, box.left - start, box.top - top, box.width, box.height);
          remember(pictures, img, (box.left - start) / rect.width, box.width);
        }
        continue;
      }
      const text = child.textContent;
      if (!text?.trim()) continue;
      let color = ink;
      if (child instanceof HTMLElement) {
        const key = child.className;
        if (!palette.has(key)) palette.set(key, getComputedStyle(child).color);
        color = palette.get(key)!;
      }
      range.selectNodeContents(child);
      const boxes = range.getClientRects();
      let from = 0;
      for (const box of boxes) {
        if (!box.width || !box.height) continue;
        const to = boxes.length === 1 ? text.length : fit(text, from, Math.round(box.width / cell));
        run(text.slice(from, to), box.left - start, box.top - top + box.height / 2, color);
        from = to;
      }
    }
  }
  if (!view) return;

  // A virtualized editor renders only the rows around the viewport. Fill the
  // remaining rows from the document, without moving the cursor or parsing again.
  const { state } = view;
  const spans: { from: number; to: number; color: string }[] = [];
  highlightTree(syntaxTree(state), colors, (from, to, key) => {
    if (!palette.has(key)) palette.set(key, style.getPropertyValue(key.split(" ").pop()!).trim() || ink);
    spans.push({ from, to, color: palette.get(key)! });
  });
  // B171. Continue the same code inset above and below the rendered viewport.
  // Both lists are in source order, so one pass suffices for long documents.
  const { blocks, body } = state.field(fenceLayout);
  const codeInset = parseFloat(style.getPropertyValue("--editor-code-inset")) || 0;
  let pos = 0, token = 0, line = -1, fence = 0;
  const padding = view.documentPadding.top;
  const size = (width - 10) / map.scale;
  for (const text of state.doc.iterLines()) {
    line++;
    const start = pos;
    pos += text.length + 1;
    if (!text || rendered.has(start)) continue;
    const block = sourceRow(view, start);
    if (!block?.height || block.from !== start) continue;
    while (fence < blocks.length && blocks[fence].end < line) fence++;
    const inCode = fence < blocks.length && blocks[fence].start <= line;
    const picture = text.includes("![") && pictures.get(text.trim());
    if (picture && start >= body && !inCode) {
      const x = picture.left * size;
      const w = Math.min(picture.width, size - x);
      const h = Math.min(block.height, w * picture.bitmap.height / picture.bitmap.width);
      ctx.drawImage(picture.bitmap, x, padding + block.top, w, h);
      continue;
    }
    const inset = inCode ? codeInset : 0;
    const columns = Math.max(1, Math.floor((size - inset) / cell));
    const lines = Math.max(1, Math.round(block.height / lineHeight));
    let from = 0;
    for (let i = 0; i < lines && from < text.length; i++) {
      const end = fit(text, from, columns);
      const y = padding + block.top + (i + .5) * lineHeight;
      let x = inset;
      while (from < end) {
        while (token < spans.length && spans[token].to <= start + from) token++;
        const span = spans[token];
        const inside = span && span.from <= start + from;
        const to = span ? Math.min(end, (inside ? span.to : span.from) - start) : end;
        const part = text.slice(from, to).replace(/\t/g, " ".repeat(state.tabSize));
        run(part, x, y, inside ? span.color : ink);
        x += part.replace(/[^\x00-\xff]/gu, "xx").length * cell;
        from = to;
      }
    }
  }
}
