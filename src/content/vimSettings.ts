// B173. Keyboard preferences follow the local editor, not the connected server.
import { derived, get, writable } from "svelte/store";
import { BUILTIN_DEFAULTS } from "../shortcut";

export type KeyOwner = "inn" | "vim";
export interface VimSettings {
  enabled: boolean;
  keys: Record<string, KeyOwner>;
}

const storageKey = "inn-vim";
export const vimDialog = writable(false);
export const vimMode = writable("");
// B178. Preview selection and yank feedback never put a document into edit mode.
export const vimReading = writable({ mode: "READ", detail: "" });

// The same normalized names as shortcut.ts are used for recording and dispatch.
export function validChord(id: string) {
  return id.length < 72 && /^(Ctrl|Meta|Alt|Shift\+Alt)\+/.test(id)
    && /^(?:Ctrl\+)?(?:Meta\+)?(?:Shift\+)?(?:Alt\+)?(?:[^+\s]+|\+)$/.test(id)
    && !/\+(control|alt|shift|meta|process|unidentified|dead|altgraph)$/i.test(id);
}

export function readSettings(raw: string | null): VimSettings {
  const value: VimSettings = { enabled: false, keys: {} };
  if (!raw) return value;
  try {
    const data = JSON.parse(raw);
    value.enabled = data?.enabled === true;
    if (data?.keys && typeof data.keys === "object") {
      for (const [key, owner] of Object.entries(data.keys)) {
        if (validChord(key) && (owner === "inn" || owner === "vim")) value.keys[key] = owner;
      }
    }
  } catch { /* A broken preference must not prevent editing. */ }
  return value;
}

function initialSettings() {
  if (typeof window === "undefined") return readSettings(null);
  try { return readSettings(localStorage.getItem(storageKey)); }
  catch { return readSettings(null); }
}

export const vimSettings = writable(initialSettings());
export const vimEnabled = derived(vimSettings, value => value.enabled);
export const vimApplying = writable(false);

// B179. Share one commit path between the status switch and the preferences
// dialog. A cold import or storage failure must leave the current keymap intact.
export async function applyVimSettings(value: VimSettings) {
  if (get(vimApplying)) return false;
  vimApplying.set(true);
  try {
    if (value.enabled) await loadVim();
    localStorage.setItem(storageKey, JSON.stringify(value));
    vimSettings.set(value);
    return true;
  } finally {
    vimApplying.set(false);
  }
}

// Keep startup and ordinary editing free of the engine unless Vim is enabled.
export let vimRuntime: typeof import("./vimEditor") | undefined;
export async function loadVim() {
  return vimRuntime ??= await import("./vimEditor");
}

// B173. A Windows IME may report the first physical keystroke as Process.
// Only use this in command mode, before composition or a literal character.
export function imeCommand(event: KeyboardEvent) {
  if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return;
  // B178. Some WebView2 key events report Shift+V with a lowercase key.
  if (event.shiftKey && /^[a-z]$/.test(event.key) && !event.getModifierState?.("CapsLock")) {
    return event.key.toUpperCase();
  }
  if (event.key !== "Process" && event.key !== "Unidentified") return;
  if (event.code === "Semicolon" && event.shiftKey) return ":";
  if (/^Key[A-Z]$/.test(event.code)) {
    return event.shiftKey ? event.code.slice(-1) : event.code.slice(-1).toLowerCase();
  }
}

// B174, B178. Keep standard editing shortcuts and resolve Ctrl+V by mode.
const commands = new Map<string, string>([
  ["s", "글 저장"], ["f", "현재 글 찾기"], ["h", "바꾸기"], ["g", "다음 일치 항목"],
  ["b", "굵게"], ["i", "기울임"], ["u", "밑줄"], ["m", "인라인 코드"],
  ["a", "전체 선택"], ["c", "복사"], ["v", "붙여넣기"], ["x", "잘라내기"],
  ["z", "실행 취소"], ["y", "다시 실행"], ["Shift+z", "다시 실행"],
  ["d", "다음 일치 항목 선택"],
]);

const vimCommands = new Map<string, string>([
  ["f", "한 화면 아래로"], ["b", "한 화면 위로"], ["d", "반 화면 아래로"],
  ["u", "반 화면 위로"], ["i", "다음 점프 위치"], ["o", "이전 점프 위치"],
  ["a", "숫자 증가"], ["x", "숫자 감소"], ["v", "블록 선택"], ["q", "블록 선택"],
  ["y", "한 줄 위로 스크롤"], ["e", "한 줄 아래로 스크롤"], ["r", "다시 실행"],
  ["c", "입력 취소"], ["[", "일반 모드"], ["w", "입력 중 앞 단어 삭제"],
  ["n", "아래 줄로"], ["p", "위 줄로"], ["t", "입력 중 들여쓰기"],
]);

function defaultCommand(id: string) {
  const key = id.replace(/^(Ctrl|Meta)\+/, "");
  return commands.get(key);
}

export function defaultOwner(id: string, bindings: ReadonlyMap<string, string>, insert = false): KeyOwner {
  // B178. Ctrl+V selects a rectangle in Vim command modes. Keep native paste
  // (including uploaded images) in Insert and respect configured bindings.
  if (id === "Ctrl+v" && !insert && !bindings.has(id)) return "vim";
  return defaultCommand(id) || bindings.has(id) ? "inn" : "vim";
}

export function controlV(event: KeyboardEvent) {
  return event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey &&
    (event.key.toLowerCase() === "v" ||
      (event.code === "KeyV" && (event.key === "Process" || event.key === "Unidentified")));
}

export function keyLabel(id: string) {
  return id.split("+").map(key => key.length === 1 ? key.toUpperCase() : key).join("+");
}

export function keyChoices(bindings: ReadonlyMap<string, string>, keys: VimSettings["keys"], recorded: string, mac: boolean) {
  const mod = mac ? "Meta+" : "Ctrl+";
  const ids = new Set([mod + "s", mod + "w"]);
  for (const key of commands.keys()) ids.add(mod + key);
  for (const key of vimCommands.keys()) ids.add("Ctrl+" + key);
  for (const id of bindings.keys()) {
    if (validChord(id) && (mac || !id.startsWith("Meta+"))) ids.add(id);
  }
  for (const id of Object.keys(keys)) ids.add(id);
  if (recorded) ids.add(recorded);
  return Array.from(ids, id => {
    const action = bindings.get(id);
    const inn = defaultCommand(id) || (action && (BUILTIN_DEFAULTS[action]?.description || action.replace(/^plugin:/, "")));
    const vim = id.startsWith("Ctrl+") && vimCommands.get(id.slice(5));
    return { id, label: keyLabel(id), inn, vim, owner: keys[id] ?? defaultOwner(id, bindings) };
  });
}
