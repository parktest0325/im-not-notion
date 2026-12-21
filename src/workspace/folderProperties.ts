// B161, B162. Change just the four editable fields. In particular, aliases,
// comments, line endings and optional notes after the header must survive.
import { header, updateField, type Field, type Publication } from "./frontmatter";

export const newFolder = "---\nvisibility: public\n---\n";

export interface FolderValues {
  title: string;
  description: string;
  weight: number | undefined;
  visibility: Publication;
}

function parse(text: string) {
  const doc = header(text);
  if (!doc) throw new Error("_index.md의 YAML 머리말을 확인하세요.");
  return doc;
}

export function folderValues(text: string): FolderValues {
  const { map } = parse(text);
  const visibility: unknown = map.has("visibility") ? map.get("visibility") : "public";
  const weight: unknown = map.has("weight") ? map.get("weight") : undefined;
  if (visibility !== "public" && visibility !== "private" && visibility !== "draft") {
    throw new Error("_index.md의 공개 범위를 확인하세요.");
  }
  if (weight !== undefined && (typeof weight !== "number" || !Number.isInteger(weight))) {
    throw new Error("_index.md의 순서를 확인하세요.");
  }
  return {
    title: String(map.get("title") ?? ""),
    description: String(map.get("description") ?? ""),
    visibility, weight,
  };
}

export function saveFolderValues(text: string, values: FolderValues) {
  const old = folderValues(text);
  const set = (field: Field, value: string) => {
    text = updateField(parse(text), field, value);
  };
  // Unlike article visibility, an unset folder policy allows public items.
  if (!parse(text).map.has("visibility") || values.visibility !== old.visibility) {
    set({ key: "visibility", label: "공개 범위", kind: "text" }, values.visibility);
  }
  if (values.title !== old.title) {
    set({ key: "title", label: "표시 이름", kind: "text", optionalTitle: true }, values.title.trim());
  }
  if (values.description !== old.description) {
    set({ key: "description", label: "설명", kind: "text" }, values.description.trim());
  }
  if (values.weight !== old.weight) {
    set({ key: "weight", label: "순서", kind: "number" }, String(values.weight ?? ""));
  }
  return text;
}

export function folderScope(parent: string, own: Publication): Publication {
  if (parent === "draft" || own === "draft") return "draft";
  if (parent === "private" || own === "private") return "private";
  return "public";
}
