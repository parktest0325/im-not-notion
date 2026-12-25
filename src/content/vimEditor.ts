// B173. This module is loaded only for editors that opted in.
import { Prec, type Extension } from "@codemirror/state";
import { EditorView, ViewPlugin, runScopeHandlers } from "@codemirror/view";
import { closeCompletion, completionStatus } from "@codemirror/autocomplete";
import { closeSearchPanel, openSearchPanel, searchPanelOpen } from "@codemirror/search";
import { Vim, getCM, vim } from "@replit/codemirror-vim";
import { get } from "svelte/store";
import { addToast } from "../stores";
import { eventToString, handleShortcutEvent, resolvedMap } from "../shortcut";
import { controlV, defaultOwner, imeCommand, vimMode, vimSettings } from "./vimSettings";
import type { ReaderCommand } from "./vimReader";
import { applyEdit, pasteRegister, resumeVisual, selectionKey } from "./vimEditorSelection";
export { yank, pasteRegister } from "./vimEditorSelection";

export type FileCommand = "write" | "writeQuit" | "quit" | "discard";
type Execute = (command: FileCommand) => void;

// Ex commands are registered once per WebView. Resolve the document at execution
// time so a closed tab or connection can never receive the next editor's save.
const commands = new WeakMap<object, Execute>();
function fileCommand(name: string, prefix: string, command: FileCommand) {
  Vim.defineEx(name, prefix, (cm, params) => {
    const args = params.argString?.trim();
    if (params.line != null || (args && !(args === "!" && command === "quit"))) {
      addToast("이 명령은 파일 이름이나 범위 없이 현재 글에만 사용할 수 있습니다.", "info");
      return;
    }
    commands.get(cm)?.(args === "!" ? "discard" : command);
  });
}
fileCommand("write", "w", "write");
fileCommand("quit", "q", "quit");
fileCommand("wq", "wq", "writeQuit");
fileCommand("xit", "x", "writeQuit");
fileCommand("exit", "exi", "writeQuit");

// B176. Vim parses :42, :$ and relative addresses as zero-based "move" targets.
// Use the source document, including front matter and collapsed fence markers.
Vim.defineEx("move", "move", (cm, { line, lineEnd }) => {
  if (!commands.has(cm) || line == null) return;
  const view: EditorView = cm.cm6;
  const doc = view.state.doc;
  const row = doc.line(Math.max(1, Math.min(doc.lines, (lineEnd ?? line) + 1)));
  const anchor = row.from + Math.max(0, row.text.search(/\S/));
  const from = cm.getCursor();
  const to = cm.posFromIndex(anchor);
  if (from.line !== to.line) Vim.getVimGlobalState_().jumpList.add(cm, from, to);
  cm.setCursor(to);
  // The Vim adapter issues its own nearest-edge scroll when the command ends.
  // Replace it after that operation, before the next layout and paint.
  queueMicrotask(() => {
    if (commands.has(cm) && view.state.doc === doc && view.state.selection.main.head === anchor) {
      view.dispatch({ effects: EditorView.scrollIntoView(anchor, { y: "center" }) });
    }
  });
});

// B174. Only intercept the editor's own modified keydowns. For INN keys,
// reuse the actual CodeMirror maps and workspace commands. Unhandled keys
// (e.g. clipboard shortcuts) must still reach the native WebView default.
function routeKey(view: EditorView, event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing || view.composing ||
      event.target !== view.contentDOM || !view.hasFocus) return;

  if (event.key === "Escape" && !event.ctrlKey && !event.metaKey && !event.altKey) {
    if (searchPanelOpen(view.state)) {
      event.stopImmediatePropagation();
      event.preventDefault();
      closeSearchPanel(view);
    } else if (completionStatus(view.state)) {
      closeCompletion(view);
    }
    return;
  }
  if (!(event.ctrlKey || event.metaKey || event.altKey)) {
    const key = imeCommand(event);
    const cm = getCM(view);
    const state = cm && cm.state.vim;
    const literal = key ?? event.key;
    if (state && !state.insertMode && !state.expectLiteralNext && selectionKey(view, literal, state)) {
      event.stopImmediatePropagation();
      event.preventDefault();
      return;
    }
    if (key && cm && state && !state.insertMode && !state.expectLiteralNext) {
      event.stopImmediatePropagation();
      event.preventDefault();
      Vim.handleKey(cm, key, "user");
    }
    return;
  }
  if (event.getModifierState("AltGraph")) return;
  const id = controlV(event) ? "Ctrl+v" : eventToString(event);
  const state = getCM(view)?.state.vim;
  const insert = !!state?.insertMode;
  const owner = get(vimSettings).keys[id] ?? defaultOwner(id, get(resolvedMap), insert);
  if (owner !== "inn") {
    if (id === "Ctrl+v" && state && !insert && !state.expectLiteralNext && selectionKey(view, "<C-v>", state)) {
      event.stopImmediatePropagation();
      event.preventDefault();
    }
    return;
  }
  event.stopImmediatePropagation();
  if (runScopeHandlers(view, event, "editor")) event.preventDefault();
  else handleShortcutEvent(event, () => openSearchPanel(view));
}

const style = EditorView.theme({
  ".cm-vimMode .cm-fat-cursor": {
    background: "var(--reverse-primary-color)",
    color: "var(--content-bg-color) !important",
  },
  "&:not(.cm-focused) .cm-vimMode .cm-fat-cursor": {
    background: "transparent",
    outlineColor: "var(--reverse-secondary-color)",
  },
  ".cm-panels-bottom:has(.cm-vim-panel)": {
    background: "var(--secondary-color)",
    color: "var(--reverse-primary-color)",
    borderTop: "1px solid var(--border-color)",
  },
  ".cm-vim-panel": {
    font: "13px/22px var(--font-mono)",
    minHeight: "26px",
    padding: "2px 10px",
    alignItems: "center",
    overflowWrap: "anywhere",
  },
  ".cm-vim-panel div, .cm-vim-panel span": { minWidth: 0 },
  ".cm-vim-panel input": {
    color: "inherit", caretColor: "var(--accent-strong)", minWidth: 0,
    padding: "0 4px", font: "inherit", backgroundColor: "transparent",
  },
  ".cm-vim-panel pre": { whiteSpace: "pre-wrap", maxHeight: "24vh", overflow: "auto" },
});

export function vimExtensions(execute: Execute): Extension {
  return [
    Prec.high(vim()),
    style,
    ViewPlugin.define(view => {
      const cm = getCM(view)!;
      commands.set(cm, execute);
      const syncMode = () => {
        const { dialog, vim } = cm.state;
        const input = dialog?.querySelector("input");
        if (input) {
          const ex = dialog?.textContent?.trimStart().startsWith(":");
          input.setAttribute("aria-label", ex ? "Vim 명령" : "Vim 검색");
          vimMode.set(ex ? "COMMAND" : "SEARCH");
        } else vimMode.set((vim?.mode || "normal").toUpperCase());
      };
      const keydown = (event: KeyboardEvent) => routeKey(view, event);
      view.contentDOM.addEventListener("keydown", keydown, true);
      cm.on("vim-mode-change", syncMode);
      cm.on("dialog", syncMode);
      syncMode();
      return {
        destroy() {
          view.contentDOM.removeEventListener("keydown", keydown, true);
          cm.off("vim-mode-change", syncMode);
          cm.off("dialog", syncMode);
          commands.delete(cm);
          // B176. Jump marks retain the editor they belong to. Only text
          // registers and histories should outlive this document's view.
          const { registerController, searchHistoryController, exCommandHistoryController } = Vim.getVimGlobalState_();
          Vim.resetVimGlobalState_();
          Object.assign(Vim.getVimGlobalState_(), { registerController, searchHistoryController, exCommandHistoryController });
          vimMode.set("");
        },
      };
    }),
  ];
}

export function firstKey(view: EditorView, key: ReaderCommand) {
  const cm = getCM(view);
  if (!cm) return;
  if (typeof key === "string") {
    Vim.handleKey(cm, key, "user");
    return;
  }
  // B178. The preview hands over either a command, a complete edit or the
  // original two ends of the selection when the user presses Enter.
  if ("plan" in key) return applyEdit(view, key.plan);
  if ("selection" in key) return resumeVisual(view, key.selection);
  const { count } = key;
  if (key.emptyFence) {
    // The preview's empty row represents two adjacent delimiters. Create the
    // first content line and paste in one undo step without touching either.
    const from = view.state.selection.main.head;
    const insert = "\n" + pasteRegister().text.repeat(count);
    view.dispatch({ changes: { from, insert }, selection: { anchor: from + insert.length - 1 },
      userEvent: "input.paste", scrollIntoView: true });
    return;
  }
  if (count > 1) for (const digit of String(count)) Vim.handleKey(cm, digit, "user");
  Vim.handleKey(cm, key.key, "user");
}

// Registers, macros and search history can be shared by tabs in one workspace.
export function clearWorkspace() {
  Vim.resetVimGlobalState_();
}
