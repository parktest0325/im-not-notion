import { invoke } from "@tauri-apps/api/core";
import type { WorkspaceDocument, WorkspaceEntry, WorkspaceError, WorkspaceSave, WorkspaceInfo } from "../types/generated";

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
    list: (directory: string) => invoke<WorkspaceEntry[]>("workspace_list", { id, directory }),
    read: (path: string) => invoke<WorkspaceDocument>("workspace_read", { id, path }),
    image: (path: string, link: string) => invoke<string>("workspace_image", { id, path, link }),
    create: (path: string, title: string) => invoke<WorkspaceDocument>("workspace_create", { id, path, title }),
    save: (doc: WorkspaceDocument, text: string, manual: boolean) => invoke<WorkspaceSave>("workspace_save", { ...current(doc), text, manual }),
    move: (doc: WorkspaceDocument, destination: string) => invoke<WorkspaceDocument>("workspace_move", { ...current(doc), destination }),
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
