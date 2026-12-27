// B189. This is a view preference, shared by all connections on this device.
import { writable } from "svelte/store";
import { NodeType, type FileSystemNode } from "../types/generated";

const key = "inn.tree.folderFiles";
function initialVisibility() {
  try { return localStorage.getItem(key) !== "off"; }
  catch { return true; }
}

export const folderFilesVisible = writable(initialVisibility());

export function setFolderFilesVisible(visible: boolean) {
  folderFilesVisible.set(visible);
  try { localStorage.setItem(key, visible ? "on" : "off"); }
  catch { /* Keep the choice for this run when storage is unavailable. */ }
}

// Preserve the unfiltered tree for moves, tab identity and explicit source access.
export function visibleFiles(nodes: FileSystemNode[], filename: string | undefined, visible: boolean): FileSystemNode[] {
  if (!filename || visible) return nodes;
  return nodes.flatMap(node => {
    if (node.type_ === NodeType.File) return node.name === filename ? [] : [node];
    return [{ ...node, children: visibleFiles(node.children, filename, false) }];
  });
}
