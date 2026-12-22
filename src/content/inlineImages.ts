// B39, B43, B59. Both views use the same Markdown tokens and UTF-16 offsets.
import { markdownLanguage } from "@codemirror/lang-markdown";
import { ImageSyntax } from "../types/generated";

export type Alignment = "left" | "center" | "right" | "float-left" | "float-right";
export interface ImageFields {
  alt: string;
  title: string;
  width?: string;
  maxWidth?: string;
  align?: Alignment;
}

export interface InlineImage extends ImageFields {
  type: "img";
  from: number;
  raw: string;
  src: string;
  layout?: ImageSyntax.Attributes | ImageSyntax.Fragment;
  // Preserve the original quoting, escapes, whitespace and unedited fields.
  parts: {
    alt: string;
    gap: string;
    url: string;
    fragment: string;
    title: string;
    end: string;
    attributes: string;
  };
}

export function imageLength(raw: string) {
  const match = /^(\d+)(px|%)?$/.exec(raw);
  if (!match) return;
  const n = Number(match[1]);
  if (!n || n > (match[2] === "%" ? 100 : 0xffffffff)) return;
  return n + (match[2] || "px");
}

function readAttributes(raw: string) {
  const layout: Partial<ImageFields> = {};
  for (const pair of raw.trim().split(/\s+/)) {
    const [name, value, rest] = pair.split("=");
    if (!value || rest !== undefined) return;
    if (name === "align" && (value === "left" || value === "center" || value === "right")) {
      layout.align = value;
    } else if (name === "width" || name === "max-width") {
      const size = imageLength(value);
      if (!size) return;
      layout[name === "width" ? "width" : "maxWidth"] = size;
    } else return;
  }
  return layout;
}

function readFragment(fragment: string) {
  const match = /^#(default|center|left|right|float-left|float-right)(?:-size([1-9]\d{0,9}(?:px)?))?(?:-w([1-9]\d{0,9}(?:px)?))?$/.exec(fragment);
  if (!match) return;
  const length = (s: string) => s && imageLength(s.endsWith("px") ? s : s + "%");
  const [, alignment, size, max] = match;
  const width = length(size), maxWidth = length(max);
  if ((size && !width) || (max && !maxWidth)) return;
  const align = alignment === "default" ? undefined : alignment as Alignment;
  return { align, width, maxWidth };
}

function unescapeMarkdown(s: string) {
  return s.replace(/\\([!-/:-@[-`{-~])/g, "$1");
}

// Lezer distinguishes literal examples, escaped brackets, nested destinations and
// titles. Reference-style links can be shared, so only fold editable inline syntax.
export function inlineImages(text: string, syntax: ImageSyntax): InlineImage[] {
  const result: InlineImage[] = [];
  if (!text.includes("![")) return result;
  const attributes = /\{([^{}\n]+)\}/y;
  markdownLanguage.parser.parse(text).iterate({
    enter(ref) {
      if (ref.name !== "Image") return;
      const node = ref.node;
      const url = node.getChild("URL");
      const title = node.getChild("LinkTitle");
      const marks = node.getChildren("LinkMark");
      if (!url || marks.length !== 4 || /[\r\n]/.test(text.slice(ref.from, ref.to))) return false;
      const angle = text[url.from] === "<" ? 1 : 0;
      const alt = text.slice(ref.from + 2, marks[1].from);
      const path = text.slice(url.from + angle, url.to - angle);
      const parts: InlineImage["parts"] = {
        alt, gap: text.slice(marks[1].from, url.from + angle),
        url: path, fragment: "", title: title ? text.slice(url.to, title.to) : "",
        end: text.slice(title?.to ?? url.to, ref.to), attributes: "",
      };
      const token: InlineImage = {
        type: "img", from: ref.from, raw: text.slice(ref.from, ref.to), parts,
        alt: unescapeMarkdown(alt), src: unescapeMarkdown(path),
        title: title ? unescapeMarkdown(text.slice(title.from + 1, title.to - 1)) : "",
      };
      if (syntax === ImageSyntax.Attributes) {
        attributes.lastIndex = ref.to;
        const suffix = attributes.exec(text);
        const fields = suffix ? readAttributes(suffix[1]) : {};
        if (fields && (suffix || text[ref.to] !== "{")) {
          token.layout = syntax;
          Object.assign(token, fields);
          parts.attributes = suffix?.[0] ?? "";
          token.raw += parts.attributes;
        }
      } else if (syntax === ImageSyntax.Fragment) {
        const hash = path.indexOf("#");
        const fields = hash < 0 ? {} : readFragment(path.slice(hash));
        if (fields) {
          token.layout = syntax;
          Object.assign(token, fields);
          if (hash >= 0) {
            parts.fragment = path.slice(hash);
            parts.url = path.slice(0, hash);
            token.src = unescapeMarkdown(parts.url);
          }
        }
      }
      result.push(token);
      return false;
    },
  });
  return result;
}

export function imageMarkdown(token: InlineImage, fields: ImageFields, replacement?: string) {
  const p = token.parts;
  const alt = fields.alt === token.alt ? p.alt : fields.alt.replace(/[\\[\]]/g, "\\$&");
  const title = fields.title === token.title ? p.title
    : fields.title ? ' "' + fields.title.replace(/[\\"]/g, "\\$&") + '"' : "";
  const { align, width, maxWidth } = fields;
  let { fragment, attributes } = p;
  if (token.layout && (align !== token.align || width !== token.width || maxWidth !== token.maxWidth)) {
    if ([width, maxWidth].some(size => size && !imageLength(size))) throw new Error("이미지 너비를 확인하세요.");
    if (token.layout === ImageSyntax.Attributes) {
      const values = [width && "width=" + width, maxWidth && "max-width=" + maxWidth, align && "align=" + align];
      const content = values.filter(Boolean).join(" ");
      attributes = content ? "{" + content + "}" : "";
    } else {
      fragment = align || width || maxWidth ? "#" + (align ?? "default") : "";
      if (width) fragment += "-size" + width.replace(/%$/, "");
      if (maxWidth) fragment += "-w" + maxWidth.replace(/%$/, "");
    }
  }
  const path = (replacement ?? p.url) + fragment;
  return "![" + alt + p.gap + path + (p.gap.endsWith("<") ? ">" : "") + title + p.end + attributes;
}

// B165. Store the attachment key, not a filename-derived .assets prefix that
// changes on rename. The server independently checks actual files and ownership.
export function coverOptions(body: string, path: string) {
  const options = new Map<string, string>();
  const file = path.slice(path.lastIndexOf("/") + 1);
  const prefix = file.slice(0, -3) + ".assets/";
  for (const image of inlineImages(body, ImageSyntax.Attributes)) {
    let local: string;
    try { local = decodeURIComponent(image.src).replace(/^\.\//, ""); }
    catch { continue; }
    if (local.split("/").some(part => !part || part.startsWith(".") || /[\\:\u0000-\u001f]|[ .]$/.test(part))) continue;
    if (!/\.(png|jpe?g|gif|webp|svg)$/i.test(local)) continue;
    if (file === "index.md") {
      if (local.includes("/") && !local.startsWith("images/")) continue;
    } else {
      if (!local.startsWith(prefix)) continue;
      local = local.slice(prefix.length);
    }
    if (!options.has(local)) {
      const name = image.alt.trim() || image.title.trim();
      options.set(local, name ? name + " · " + local : local);
    }
  }
  return options;
}
