// B50. One preference controls the workbench, native title bar and terminal.
import { derived, readable, writable } from "svelte/store";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export type Theme = "system" | "light" | "dark";
const STORAGE_KEY = "inn-theme";
const stored = localStorage.getItem(STORAGE_KEY);
const system = window.matchMedia("(prefers-color-scheme: dark)");

export const currentTheme = writable<Theme>(
  stored === "light" || stored === "dark" ? stored : "system",
);

const prefersDark = readable(system.matches, (set) => {
  const update = () => set(system.matches);
  system.addEventListener("change", update);
  return () => system.removeEventListener("change", update);
});

export const darkTheme = derived([currentTheme, prefersDark], ([choice, dark]) =>
  choice === "system" ? dark : choice === "dark"
);

darkTheme.subscribe((dark) => document.documentElement.classList.toggle("dark", dark));

currentTheme.subscribe((theme) => {
  localStorage.setItem(STORAGE_KEY, theme);
  if (isTauri()) {
    getCurrentWindow().setTheme(theme === "system" ? null : theme)
      .catch((error) => console.warn("Could not set the native window theme.", error));
  }
});

export function cycleTheme() {
  currentTheme.update((theme) => theme === "system" ? "light" : theme === "light" ? "dark" : "system");
}
