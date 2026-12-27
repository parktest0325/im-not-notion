// B161/B162/B189. Only edit the fields advertised for this directory.
// Keep page bodies, YAML comments, aliases, custom values and line endings intact.
import { FolderField, type FolderCounts, type FolderDocument, type PostCounts } from "../types/generated";
import { header, updateField, type Field, type Publication } from "./frontmatter";

export interface FolderValues {
  title: string;
  description: string;
  weight: number | undefined;
  visibility: Publication;
  draft?: boolean;
}

export function folderSource({ text, fields }: Pick<FolderDocument, "text" | "fields">) {
  if (text !== undefined && (/^\uFEFF?\s*(?:---|\+\+\+|\{)/.test(text) || fields.includes(FolderField.Visibility))) return text;
  // A page may have a body and no front matter. Never wrap TOML/JSON or
  // malformed YAML in a second header. Those remain editable in source.
  const bom = text?.startsWith("\uFEFF") ? "\uFEFF" : "";
  const eol = text?.includes("\r\n") ? "\r\n" : "\n";
  const seed = fields.includes(FolderField.Visibility) ? "visibility: public" : "draft: false";
  return bom + ["---", seed, "---", text?.slice(bom.length) ?? ""].join(eol);
}

function parse(text: string) {
  const doc = header(text);
  if (!doc) throw new Error("폴더 속성은 YAML 머리말을 지원합니다. 원문에서 형식을 확인하세요.");
  return doc;
}

export function folderValues(text: string, fields: FolderField[]): FolderValues {
  const { map } = parse(text);
  const has = (field: FolderField) => fields.includes(field) && map.has(field);
  const visibility: unknown = has(FolderField.Visibility) ? map.get("visibility") : "public";
  const weight: unknown = has(FolderField.Weight) ? map.get("weight") : undefined;
  const draft: unknown = has(FolderField.Draft) ? map.get("draft") : false;
  if (visibility !== "public" && visibility !== "private" && visibility !== "draft") {
    throw new Error("폴더 파일의 공개 범위를 확인하세요.");
  }
  if (weight !== undefined && (typeof weight !== "number" || !Number.isInteger(weight))) {
    throw new Error("폴더 파일의 순서를 확인하세요.");
  }
  if (typeof draft !== "boolean") throw new Error("초안 값은 true 또는 false로 입력하세요.");
  return {
    title: has(FolderField.Title) ? String(map.get("title") ?? "") : "",
    description: has(FolderField.Description) ? String(map.get("description") ?? "") : "",
    ...(fields.includes(FolderField.Draft) ? {draft} : {}),
    visibility, weight,
  };
}

export function saveFolderValues(text: string, values: FolderValues, fields: FolderField[]) {
  const old = folderValues(text, fields);
  const set = (key: FolderField, options: Omit<Field, "key">, value: string | boolean) => {
    if (fields.includes(key)) text = updateField(parse(text), {key, ...options}, value);
  };
  if (fields.includes(FolderField.Visibility) && (!parse(text).map.has("visibility") || values.visibility !== old.visibility)) {
    set(FolderField.Visibility, {label: "공개 범위", kind: "text"}, values.visibility);
  }
  if (values.draft !== old.draft && values.draft !== undefined) {
    set(FolderField.Draft, {label: "초안", kind: "boolean"}, values.draft);
  }
  if (values.title !== old.title) {
    set(FolderField.Title, {label: "표시 이름", kind: "text", optionalTitle: true}, values.title.trim());
  }
  if (values.description !== old.description) {
    set(FolderField.Description, {label: "설명", kind: "text"}, values.description.trim());
  }
  if (values.weight !== old.weight) {
    set(FolderField.Weight, {label: "순서", kind: "number"}, String(values.weight ?? ""));
  }
  return text;
}

// B192. Preview this folder with its inherited and nested restrictions.
// An unreadable header stays unknown even if the folder is restricted.
export function appliedCounts(counts: FolderCounts, scope: Publication): PostCounts {
  const { nested } = counts;
  if (scope === "draft") {
    return { ...nested, public: 0, private: 0, draft: nested.public + nested.private + nested.draft };
  }
  if (scope === "private") {
    return { ...nested, public: 0, private: nested.public + nested.private };
  }
  return nested;
}

export function folderScope(parent: string, own: Publication): Publication {
  if (parent === "draft" || own === "draft") return "draft";
  if (parent === "private" || own === "private") return "private";
  return "public";
}
