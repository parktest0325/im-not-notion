import type { DocumentChanges } from "../content/documentChanges";
import { invoke } from "@tauri-apps/api/core";
import type { FolderDocument, FolderStats, WorkspaceDocument, FileSystemNode, WorkspaceError, WorkspaceSave, WorkspaceInfo, WorkspaceMatch } from "../types/generated";

export function describe(error: unknown): string {
  if (typeof error === "object" && error && "message" in error) return String(error.message);
  return String(error);
}

export function conflict(error: unknown): boolean {
  return (error as WorkspaceError | undefined)?.conflict === true;
}

export function workspaceApi({ id }: WorkspaceInfo) {
  const current = ({ path, revision }: WorkspaceDocument) => ({ id, path, revision });
  return {
    // B54. The server resolves folders or registered sections after checking the ID.
    list: (directory: string) => invoke<FileSystemNode[]>("workspace_list", { id, directory }),
    // B161/B189. The form asks for a directory. Explicit source tabs use the same underlying file.
    folder: (directory: string) => invoke<FolderDocument>("workspace_folder", { id, directory }),
    // B192. Keep counts separate from the editable snapshot and its revision.
    folderStats: (directory: string, ticket: string) =>
      invoke<FolderStats>("workspace_folder_stats", { id, directory, ticket }),
    cancelFolderStats: (ticket: string) => invoke<void>("workspace_cancel_folder_stats", { ticket }),
    saveFolder: (directory: string, revision: string, text: string) =>
      invoke<void>("workspace_save_folder", { id, directory, revision, text }),
    connected: () => invoke<boolean>("check_connection", { id }),
    setHidden: (path: string, state: boolean) => invoke<void>("toggle_hidden_file", { id, path, state }),
    syncPastedRefs: (filePath: string, pastedText: string) =>
      invoke<string>("sync_pasted_refs", { id, filePath, pastedText }),
    // B46, B47. Every request is scoped to this opened workspace, including search and drops.
    search: (query: string, tags: string[], matchAll: boolean) =>
      invoke<WorkspaceMatch[]>("workspace_search", { id, query, tags, matchAll }),
    create: (path: string, directory: boolean, title?: string) =>
      invoke<string>("workspace_create", { id, path, directory, title }),
    move: (path: string, destination: string, directory: boolean, revision?: string) =>
      invoke<void>("workspace_move", { id, path, destination, directory, revision }),
    remove: (path: string, directory: boolean, revision?: string) =>
      invoke<void>("workspace_remove", { id, path, directory, revision }),
    read: (path: string) => invoke<WorkspaceDocument>("workspace_read", { id, path }),
    // B79. The server only receives the hash through the normal document save.
    hashPostPassword: (password: string) => invoke<string>("workspace_hash_post_password", { id, password }),
    image: (path: string, link: string) => invoke<string>("workspace_image", { id, path, link }),
    discardImages: (path: string) => invoke<void>("workspace_discard_images", { id, path }),
    // B53. Rust returns the text only if it changed the submitted document.
    save: async (doc: WorkspaceDocument, { edits, input }: DocumentChanges, manual: boolean) => {
      const { title, revision, hidden, page_url, text, synced } = await invoke<WorkspaceSave>("workspace_save", {
        ...current(doc), edits, manual,
      });
      return { document: { ...doc, title, revision, hidden, page_url, text: text ?? input }, synced };
    },
    attach: async (doc: WorkspaceDocument, file: File) => {
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      return invoke<string>("workspace_attach", { ...current(doc), bytes });
    },
    close: () => invoke<void>("workspace_close", { id }),
  };
}

export type WorkspaceApi = ReturnType<typeof workspaceApi>;

// The existing tree uses a leading slash. The storage API only accepts relative paths.
export function relative(path: string) { return path.replace(/^\//, ""); }
