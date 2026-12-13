// CMS-04. The legacy section tree belongs to one registered Hugo workspace.
import { invoke } from "@tauri-apps/api/core";
import { get, writable, type Writable } from "svelte/store";
import { isConnected, addToast, openTabs } from "../stores";
import { NodeType, type FileSystemNode } from "../types/setting";

function collectFilePaths(nodes: FileSystemNode[], parent: string, out: Set<string>) {
  for (const node of nodes) {
    const path = `${parent}/${node.name}`;
    if (node.type_ === NodeType.Directory) collectFilePaths(node.children, path, out);
    else out.add(path);
  }
}

type TreeCommand = "new_content_for_hugo" | "move_file_or_folder" | "remove_file" | "toggle_hidden_file";

export function createHugoTree(busy: Writable<boolean>, dirty: Writable<boolean>) {
  const directoryStructure = writable<FileSystemNode[]>([]);
  let sequence = 0;
  let closed = false;

  async function refreshList() {
    if (closed) return;
    const request = ++sequence;
    try {
      const data: FileSystemNode[] = await invoke("get_file_tree");
      if (request !== sequence) return;
      directoryStructure.set(data);
      isConnected.set(true);
      const valid = new Set<string>();
      for (const section of data) collectFilePaths(section.children, "/" + section.name, valid);
      openTabs.update(tabs => tabs.filter(tab => valid.has(tab)));
    } catch {
      if (request !== sequence) return;
      const connected: boolean = await invoke<boolean>("check_connection").catch(() => false);
      if (request !== sequence) return;
      isConnected.set(connected);
      addToast(connected ? "Failed to load file list." : "SSH connection lost.");
    }
  }

  function canChange() {
    if (closed || get(busy)) return false;
    if (!get(dirty)) return true;
    addToast("열린 글을 저장한 뒤 다시 시도하세요.", "info");
    return false;
  }

  async function mutate<T = void>(command: TreeCommand, args: Record<string, unknown>): Promise<T> {
    busy.set(true);
    try {
      return await invoke<T>(command, args);
    } finally {
      busy.set(false);
    }
  }

  function dispose() {
    closed = true;
    sequence++;
  }

  return { directoryStructure, refreshList, canChange, mutate, dispose };
}
