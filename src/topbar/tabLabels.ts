// B185. Paths remain the identity. Labels are derived from the open documents only.
export interface TabLabel {
  path: string;
  name: string;
  detail: string;
  split: number;
}

function fileLabel(path: string, folderFilename?: string) {
  const parts = path.split("/").filter(Boolean);
  const name = parts.at(-1) ?? path;
  return name === folderFilename || name === "index.md" ? parts.slice(-2).join("/") : name;
}

// Let CSS elide the middle, keeping a part number or a short final word visible.
// Limit by grapheme, so a combined accent or emoji is never split across spans.
const segmenter = new Intl.Segmenter(undefined, { granularity: "grapheme" });
type DocumentLabel = { title?: string };
const splits = new WeakMap<DocumentLabel, { name: string; split: number }>();

function splitTitle(tab: DocumentLabel, name: string) {
  if (!tab.title || name.length < 11) return name.length;
  const previous = splits.get(tab);
  if (previous?.name === name) return previous.split;
  const segments = segmenter.segment(name);
  let index = name.length, size = 0;
  while (index > 0) {
    const prev = segments.containing(index - 1)!;
    size += /^[\x20-\x7e]$/.test(prev.segment) ? 1 : 2;
    if (size > 8) break;
    index = prev.index;
  }
  const space = name.indexOf(" ", index);
  const split = space > index && space < name.length - 2 && space <= index + 2 ? space : index;
  splits.set(tab, { name, split });
  return split;
}

function distinguish(group: TabLabel[]) {
  if (group.length < 2) return;
  const names = group.map(tab => {
    // Keep the distinguishing path legible even in a narrow tab.
    tab.split = tab.name.length;
    return tab.path.split("/");
  });
  // Omit a shared filename. In one folder it is the filename that distinguishes posts.
  if (names.every(parts => parts.at(-1) === names[0].at(-1))) {
    for (const parts of names) parts.pop();
  }
  let pending = group.map((tab, i) => ({ tab, parts: names[i] }));
  for (let depth = 1; pending.length; depth++) {
    const counts = new Map<string, number>();
    for (const { tab, parts } of pending) {
      tab.detail = parts.slice(-depth).join("/") || "/";
      counts.set(tab.detail, (counts.get(tab.detail) ?? 0) + 1);
    }
    pending = pending.filter(({ tab, parts }) => counts.get(tab.detail)! > 1 && depth < parts.length);
  }
}

export function documentLabels(tabs: ReadonlyMap<string, DocumentLabel>, folderFilename?: string): TabLabel[] {
  const groups = new Map<string, TabLabel[]>();
  const labels: TabLabel[] = [];
  for (const [path, entry] of tabs) {
    const name = entry.title || fileLabel(path, folderFilename);
    const tab = { path, name, split: splitTitle(entry, name), detail: "" };
    const key = name.normalize();
    const group = groups.get(key) ?? [];
    group.push(tab);
    groups.set(key, group);
    labels.push(tab);
  }
  for (const group of groups.values()) distinguish(group);
  return labels;
}
