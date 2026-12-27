// B195. One interval for this client's workspaces. Only publish changes
// to running timers after the client file was successfully updated.
import { invoke } from "@tauri-apps/api/core";
import { writable } from "svelte/store";

export const defaultSeconds = 5;
export const autoSaveSeconds = writable(defaultSeconds);

export async function syncAutoSave(seconds?: number) {
  const saved = await invoke<number>("client_autosave_seconds", { seconds });
  autoSaveSeconds.set(saved);
}
