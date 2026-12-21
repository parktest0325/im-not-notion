// B67. File paths start with "/" and stay in the document history.
// Tool instances and the active selection live only as long as this workspace.
import { get, writable } from "svelte/store";
import { Bell, MessagesSquare, ChartColumn, FolderOpen, Puzzle, SquareTerminal } from "lucide-svelte";

export const toolDefinitions = {
  terminal: { label: "터미널", icon: SquareTerminal },
  files: { label: "원격 파일 탐색기", icon: FolderOpen },
  plugins: { label: "플러그인", icon: Puzzle },
  community: { label: "댓글·방명록", icon: MessagesSquare },
  visits: { label: "방문 통계", icon: ChartColumn },
  notifications: { label: "알림 설정", icon: Bell },
};

export type ToolName = keyof typeof toolDefinitions;
export function isTool(name: string): name is ToolName {
  return Object.hasOwn(toolDefinitions, name);
}

export function createToolTabs() {
  const opened = writable<ToolName[]>([]);
  const active = writable<ToolName | null>(null);
  const recent: (ToolName | null)[] = [];

  function select(name: ToolName | null) {
    if (name && !get(opened).includes(name)) opened.update(items => [name, ...items]);
    const i = recent.indexOf(name);
    if (i >= 0) recent.splice(i, 1);
    recent.unshift(name);
    active.set(name);
  }

  function close(name: ToolName) {
    opened.update(items => items.filter(item => item !== name));
    const i = recent.indexOf(name);
    if (i >= 0) recent.splice(i, 1);
    if (get(active) === name) active.set(recent[0] ?? null);
  }

  return { opened, active, select, close };
}
