// B43, CMS-06/08. Preserve front matter when updating a field or inserting an image.
import { isMap, isScalar, isSeq, parseDocument } from "yaml";
import { PostField } from "../types/generated";

type Kind = "text" | "tags" | "number" | "date" | "visibility" | "boolean" | "image";
export interface Field {
  key: string;
  label: string;
  kind: Kind;
  hint?: string;
  optionalTitle?: boolean;
}

// Hugo JSON headers have no delimiter. Find the end of the first object,
// ignoring braces inside strings, and check it before treating it as metadata.
function jsonBodyStart(text: string): number {
  const start = text.startsWith("\uFEFF") ? 1 : 0;
  if (text[start] !== "{") return 0;
  let depth = 1;
  let quoted = false;
  for (let i = start + 1; i < text.length; i++) {
    const c = text[i];
    if (quoted && c === "\\") { i++; continue; }
    if (c === '"') { quoted = !quoted; continue; }
    if (quoted) continue;
    if (c === "{") depth++;
    if (c !== "}") continue;
    depth--;
    if (depth) continue;
    const boundary = /^[ \t]*(?:\r?\n|$)/.exec(text.slice(i + 1));
    if (!boundary) return 0;
    try {
      JSON.parse(text.slice(start, i + 1));
      return i + 1 + boundary[0].length;
    } catch { return 0; }
  }
  return 0;
}

// CMS-06/08. Toolbar editing starts after the metadata, even when the document
// uses a Hugo header that can only be edited in source mode.
export function bodyStart(text: string): number {
  const opening = /^\uFEFF?(---|\+\+\+)[ \t]*\r?\n/.exec(text);
  if (!opening) return jsonBodyStart(text);
  const delimiter = opening[1] === "---" ? /^---[ \t]*(?:\r?\n|$)/m : /^\+\+\+[ \t]*(?:\r?\n|$)/m;
  const closing = delimiter.exec(text.slice(opening[0].length));
  return closing ? opening[0].length + closing.index + closing[0].length : 0;
}

export function imageChange(text: string, from: number, to: number, link: string | string[]) {
  const body = bodyStart(text);
  const start = Math.max(body, from);
  const end = from < body ? start : to;
  const prefix = body > 0 && start === body && text[start - 1] !== "\n" ? "\n\n" : "";
  const suffix = body > 0 && start === body && end === start && text[start] && !/[\r\n]/.test(text[start]) ? "\n\n" : "";
  const images = (Array.isArray(link) ? link : [link]).map(url => "![](" + url + ")").join("\n\n");
  return { from: start, to: end, insert: prefix + images + suffix };
}

// B54. Rust chooses the fields for this document. Only presentation lives here.
// The dictionary must handle every generated field, including read-only ones.
const inputs: Record<PostField, Field | null> = {
  [PostField.Title]: { key: "title", label: "제목", kind: "text" },
  [PostField.Date]: { key: "date", label: "작성일", kind: "date" },
  [PostField.Timestamp]: { key: "date", label: "작성일", kind: "text", hint: "기존 시간대와 시각 유지" },
  [PostField.Draft]: { key: "draft", label: "초안", kind: "boolean" },
  [PostField.Visibility]: { key: "visibility", label: "공개 범위", kind: "visibility" },
  [PostField.Protected]: { key: "protected", label: "공용 비밀번호 사용", kind: "boolean" },
  [PostField.Tags]: { key: "tags", label: "태그", kind: "tags", hint: "쉼표로 구분" },
  [PostField.Description]: { key: "description", label: "설명", kind: "text" },
  [PostField.Category]: { key: "category", label: "카테고리", kind: "text", hint: "예) 개발/Rust" },
  [PostField.Series]: { key: "series", label: "시리즈", kind: "text" },
  [PostField.SeriesOrder]: { key: "series_order", label: "시리즈 순서", kind: "number" },
  // B165, B166. Presentation of these values belongs to the site's theme.
  [PostField.CoverImage]: { key: "cover_image", label: "대표 이미지", kind: "image" },
  [PostField.Pinned]: { key: "pinned", label: "고정", kind: "boolean", hint: "고정한 글의 표시 위치와 순서는 테마에서 정합니다." },
  [PostField.Id]: null,
};

export function fields(keys: PostField[]): Field[] {
  return keys.map(key => inputs[key]).filter((field): field is Field => !!field);
}

export function header(text: string) {
  const start = /^\uFEFF?---[ \t]*\r?\n/.exec(text)?.[0];
  if (!start) return null;
  const rest = text.slice(start.length);
  const end = /^---[ \t]*(?=\r?$)/m.exec(rest);
  if (!end) return null;
  const yaml = rest.slice(0, end.index);
  const parsed = parseDocument(yaml, { prettyErrors: false });
  if (parsed.errors.length || !isMap(parsed.contents) || parsed.contents.flow) return null;
  return { start, yaml, map: parsed.contents, tail: rest.slice(end.index), eol: start.endsWith("\r\n") ? "\r\n" : "\n" };
}

export type Header = NonNullable<ReturnType<typeof header>>;

export function valueOf(doc: Header, field: Field): string | boolean | number | undefined {
  const node = doc.map.get(field.key, true);
  if (isSeq(node) && field.kind === "tags" && node.items.every(n => isScalar(n) && typeof n.value === "string")) {
    return node.items.map(n => isScalar(n) ? n.value : "").join(", ");
  }
  if (isScalar(node)) {
    const value: unknown = node.value;
    if (typeof value === "boolean" || typeof value === "string" || typeof value === "number") return value;
  }
  if (field.kind === "visibility") return "draft";
  if (field.kind === "boolean") return false;
  return "";
}

export function updateField(doc: Header, field: Field, input: string | boolean): string {
  const { start, yaml, map, tail, eol } = doc;
  const { key, kind } = field;
  const previous = map.get(key, true);
  const keyNode = map.items.find(pair => isScalar(pair.key) && pair.key.value === key)?.key;
  const uneditable = new Error("이 속성은 Markdown 원문에서 수정하세요. 다른 속성은 그대로 유지됩니다.");
  const current = valueOf(doc, field);
  if (current !== undefined && (input === String(current) || input === current)) return start + yaml + tail;
  let next: string | boolean | number | string[] = input;
  if (kind === "number" && input !== "") {
    next = Number(input);
    if (key === "weight") {
      if (!Number.isInteger(next) || next < -2147483648 || next > 2147483647) {
        throw new Error("폴더 순서는 -2147483648부터 2147483647까지의 정수로 입력하세요.");
      }
    } else if (!Number.isInteger(next) || next < 1 || next > 4294967295) throw new Error("순서는 1 이상의 정수로 입력하세요.");
  }
  if (kind === "tags") {
    next = String(input).split(",").map(word => word.trim()).filter(Boolean);
  }
  const clear = input === "" && (key !== "title" || field.optionalTitle) && kind !== "tags";
  const serialized = JSON.stringify(next);
  let updated = yaml;
  if (!map.has(key)) {
    if (!clear) updated += key + ": " + serialized + eol;
  } else {
    if (!isScalar(keyNode) || !keyNode.range ||
        !(isScalar(previous) || (kind === "tags" && isSeq(previous))) ||
        !previous.range || previous.anchor || previous.tag) throw uneditable;
    const [from, to] = previous.range;
    const raw = yaml.slice(from, to);
    const lineStart = yaml.lastIndexOf("\n", keyNode.range[0] - 1) + 1;
    // A flow list can contain maps, anchors and aliases just like a block list.
    // Flattening those to comma-separated text would silently discard structure.
    if (isSeq(previous) && !previous.items.every(item =>
      isScalar(item) && typeof item.value === "string" && !item.value.includes(",") &&
      !item.anchor && !item.tag && !item.comment && !item.commentBefore
    )) throw uneditable;
    if (isSeq(previous) && !previous.flow && Array.isArray(next)) {
      if (raw.includes("#")) throw uneditable;
      // Keep existing block indentation and line endings.
      const indent = yaml.slice(yaml.lastIndexOf("\n", from - 1) + 1, from);
      const list = next.map(item => "- " + JSON.stringify(item)).join(eol + indent) || "[]";
      updated = yaml.slice(0, from) + list + (raw.endsWith("\n") ? eol : "") + yaml.slice(to);
    } else if (raw.includes("\n") || yaml.slice(keyNode.range[1], from).includes("\n")) {
      throw uneditable;
    } else if (clear) {
      const lineEnd = yaml.indexOf("\n", to) + 1;
      if (!lineEnd) throw uneditable;
      const trailing = yaml.slice(to, lineEnd);
      if (trailing.includes("#") && key !== "password_hash") throw uneditable;
      // B79. Preserve an inline note as a standalone comment when deleting the hash.
      const note = trailing.includes("#") ? trailing.trimStart() : "";
      updated = yaml.slice(0, lineStart) + note + yaml.slice(lineEnd);
    } else {
      const space = from === to && yaml[from - 1] === ":" ? " " : "";
      updated = yaml.slice(0, from) + space + serialized + yaml.slice(to);
    }
  }
  const result = start + updated + tail;
  if (!header(result)) throw uneditable;
  return result;
}

// B69/B80. The target is explicit so a hidden post never passes through public on the way to draft.
export type Publication = "public" | "private" | "draft";
export function publication(text: string): Publication | null {
  return publicationOf(header(text));
}

export function publicationOf(doc: Header | null): Publication | null {
  if (!doc) return null;
  const value: unknown = doc.map.has("visibility") ? doc.map.get("visibility") : "draft";
  return value === "public" || value === "private" || value === "draft" ? value : null;
}

export function togglePublication(text: string, next: Publication) {
  const doc = header(text);
  if (!doc || !publicationOf(doc) || !["public", "private", "draft"].includes(next)) {
    throw new Error("원문에서 공개 범위를 확인하세요.");
  }
  return updateField(doc, inputs[PostField.Visibility]!, next);
}

// B79. Match innk's precedence. A malformed individual setting must not fall back to shared.
export type Protection = "open" | "shared" | "individual";
export type ProtectionChange = "open" | "shared" | { hash: string };
const passwordHash: Field = { key: "password_hash", label: "개인 비밀번호", kind: "text" };

// Check the shape before offering to replace a value. Rust validates the PHC on save.
function isPostHash(value: unknown): value is string {
  return typeof value === "string"
    && /^\$argon2id\$(?:v=\d+\$)?[a-z0-9=,+/.-]+\$[A-Za-z0-9+/]+\$[A-Za-z0-9+/]+$/.test(value);
}

export function protection(doc: Header | null): Protection | null {
  if (!doc) return null;
  const shared = doc.map.has("protected") ? doc.map.get("protected") : false;
  if (typeof shared !== "boolean") return null;
  if (doc.map.has(passwordHash.key)) {
    return isPostHash(doc.map.get(passwordHash.key)) ? "individual" : null;
  }
  return shared ? "shared" : "open";
}

export function setProtection(text: string, next: ProtectionChange): string {
  let doc = header(text);
  const current = protection(doc);
  if (!doc || !current) throw new Error("원문에서 비밀번호 보호 설정을 확인하세요.");
  if (typeof next === "object") {
    if (!isPostHash(next.hash)) throw new Error("개인 비밀번호 해시를 확인하세요.");
    return updateField(doc, passwordHash, next.hash);
  }
  // An existing hash takes precedence even when protected is false. Remove both in one save.
  if (current === "individual") doc = header(updateField(doc, passwordHash, ""))!;
  return updateField(doc, inputs[PostField.Protected]!, next === "shared");
}
