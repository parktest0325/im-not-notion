import { get, writable } from 'svelte/store';
import type { TabDocument } from './content/tabDocument';
import type { ReadingPosition } from './content/readingPosition';

// ---------- 상태 ----------
export const relativeFilePath = writable<string>("");
export const selectedCursor = writable<string>("");
export const isConnected = writable(false);
export const activeServerName = writable<string>("");
export const fullFilePath = writable<string>("");
export const draggingInfo = writable<{
  path: string;
} | null>(null);
// Indicates whether any filename is currently being edited.
export const isEditingFileName = writable(false);
// Indicates whether content editor is active.
export const isEditingContent = writable(false);
// Set to a file path to trigger rename mode on the matching TreeNode.
export const renamingPath = writable<string>("");
// B46, B185. A delayed search result may only move its own document.
export const gotoLine = writable<{ path: string; line: number } | null>(null);
// 마지막 저장 시각 (상태바 표시용)
export const lastSavedAt = writable<Date | null>(null);
// ---------- 탭 ----------

// B185. Only open documents own a position. A rename reuses the same entry,
// including when the active document has not yet recorded its final position.
export interface DocumentTab {
  title?: string;
  position?: ReadingPosition;
  // B196. Only editors keep a buffer. Reading tabs remain lightweight.
  buffer?: TabDocument;
}
export const openTabs = writable(new Map<string, DocumentTab>());

export function openDocumentTab(path: string): DocumentTab {
  const tabs = get(openTabs);
  const existing = tabs.get(path);
  if (existing) return existing;
  const tab: DocumentTab = {};
  openTabs.set(new Map([[path, tab], ...tabs]));
  return tab;
}

export function setTabTitle(path: string, title?: string) {
  const tabs = get(openTabs);
  const tab = tabs.get(path);
  if (!tab || tab.title === title) return;
  tab.title = title;
  openTabs.set(tabs);
}

export function keepOpenTabs(keep: (path: string) => boolean) {
  openTabs.update(tabs => new Map([...tabs].filter(([path]) => keep(path))));
}

/** 파일/폴더 이름변경·이동 시 탭 경로 갱신 (폴더면 하위 탭도 prefix 치환) */
export function renameOpenTabs(oldPath: string, newPath: string) {
  const moved = (path: string) => path === oldPath || path.startsWith(oldPath + "/")
    ? newPath + path.slice(oldPath.length) : path;
  openTabs.update(tabs => new Map([...tabs].map(([path, tab]) => [moved(path), tab])));
  // B47. A recently closed tab must also reopen under the new path.
  for (let i = 0; i < closedTabHistory.length; i++) closedTabHistory[i] = moved(closedTabHistory[i]);
}

/** 삭제된 파일/폴더의 탭 제거 (복원 히스토리에는 넣지 않음 — 파일이 사라졌으므로) */
export function closeTabsUnder(path: string) {
  const keep = (t: string) => t !== path && !t.startsWith(path + "/");
  keepOpenTabs(keep);
  for (let i = closedTabHistory.length - 1; i >= 0; i--) {
    if (!keep(closedTabHistory[i])) closedTabHistory.splice(i, 1);
  }
}

// 최근 닫은 탭 히스토리 (Mod+Shift+T 복원용, LIFO)
const closedTabHistory: string[] = [];

export function pushClosedTab(path: string) {
  closedTabHistory.push(path);
  if (closedTabHistory.length > 50) closedTabHistory.shift();
}

/** 현재 열려있지 않은 가장 최근 닫은 탭을 꺼냄 */
export function popClosedTab(openNow: string[]): string | undefined {
  while (closedTabHistory.length > 0) {
    const p = closedTabHistory.pop()!;
    if (!openNow.includes(p)) return p;
  }
  return undefined;
}

export function clearClosedTabs() {
  closedTabHistory.length = 0;
}

// 트리 우클릭 컨텍스트 메뉴 (null이면 닫힘). isSection이면 생성 메뉴만 표시.
export const treeContextMenu = writable<{ x: number; y: number; path: string; isDir: boolean; isSection?: boolean } | null>(null);
// Set to trigger a plugin via shortcut: { pluginName, triggerLabel, inputFields }
export const triggerPluginShortcut = writable<{
  pluginName: string;
  triggerLabel: string;
} | null>(null);

// ---------- 토스트 ----------

export interface ToastItem {
  id: number;
  message: string;
  type: "error" | "success" | "info";
}

export const toasts = writable<ToastItem[]>([]);

let toastId = 0;
export function addToast(message: string, type: ToastItem["type"] = "error") {
  const id = ++toastId;
  toasts.update(t => [...t, { id, message, type }]);
}
