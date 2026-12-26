import type { ContentSection, ExplorerRoot, ExplorerSection } from "../types/generated";

// B186. Only an old list of additions needs the engine's initial labels.
// "." represents unassigned files. It never becomes part of a file path.
export const ROOT_VIEW = ".";

export type ExplorerSource = {
  content_dir: string;
  content_sections?: ContentSection[];
};

export function folderSections(source: ExplorerSource, saved: ExplorerSection[] = [], root?: ExplorerRoot, foldersOnly = false): ExplorerSection[] {
  // B187. An explicit folder-only layout may intentionally omit public sections.
  if (foldersOnly) return saved.slice();
  if (root) {
    const rows = saved.slice();
    // An older client may have removed folders since the last layout save.
    rows.splice(Math.min(rows.length, root.position), 0, { folder: ROOT_VIEW, label: root.label });
    return rows;
  }
  const labels = new Map<string, string>();
  for (const item of source.content_sections ?? []) labels.set(item.folder || ROOT_VIEW, item.label);
  if (!labels.size) labels.set(ROOT_VIEW, source.content_dir || "Markdown");
  for (const item of saved) labels.set(item.folder, item.label);
  return [...labels].map(([folder, label]) => ({ folder, label }));
}

// Keep virtual rows out of folder paths. Earlier INN versions reject ".".
export function splitLayout(rows: ExplorerSection[], registered: boolean) {
  const sections = rows.map(({folder, label}) => ({folder: folder.trim(), label: label.trim()}));
  if (registered) return { sections, root: undefined };
  const position = sections.findIndex(row => row.folder === ROOT_VIEW);
  if (!sections.length) throw new Error("표시할 글 폴더를 하나 이상 등록하세요.");
  if (position < 0) return { sections, root: undefined };
  const [{label}] = sections.splice(position, 1);
  return { sections, root: { label, position } };
}

// A registered Hugo site enumerates only selected paths, including its
// hidden counterpart for each. Keep existing scope separate from display.
export function hugoSections(paths: string[], saved: ExplorerSection[] = []): ExplorerSection[] {
  const labeled = new Set(saved.map(item => item.folder));
  const initial = [...new Set(paths)].filter(path => !labeled.has(path));
  return [...initial.map(folder => ({folder, label: folder})), ...saved];
}

// Do not silently add new explorer-only folders to an existing Hugo plugin's
// image/cleanup scope. New sites start with the outermost selected paths.
export function hugoPaths(paths: string[], rows: ExplorerSection[], initializing: boolean) {
  const folders = rows.map(({folder}) => folder);
  if (!initializing) {
    const previous = new Set(paths);
    return folders.filter(folder => previous.has(folder));
  }
  return folders.filter(folder => !folders.some(other => folder.startsWith(other + "/")));
}
