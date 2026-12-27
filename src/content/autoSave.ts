// B195. One interval for this client's workspaces. Only publish changes
// to running timers after the client file was successfully updated.
import { invoke } from "@tauri-apps/api/core";
import { writable } from "svelte/store";

export const defaultSeconds = 5;
export const autoSaveSeconds = writable(defaultSeconds);

// B197. Closing a tab, disconnecting and quitting share one preference.
export const saveOnExit = writable(false);
interface SaveSettings { autosave_seconds: number; save_on_exit: boolean }

export async function syncAutoSave(settings?: SaveSettings) {
  const saved = await invoke<SaveSettings>("client_save_settings", { settings });
  autoSaveSeconds.set(saved.autosave_seconds);
  saveOnExit.set(saved.save_on_exit);
}
