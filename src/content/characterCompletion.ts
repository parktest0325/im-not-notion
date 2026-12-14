// B60. Shortcodes are a typing aid, never a transformation on load, paste or save.
import {
  acceptCompletion, autocompletion, closeCompletion, completionStatus, moveCompletionSelection,
  pickedCompletion, type CompletionSource,
} from "@codemirror/autocomplete";
import { isolateHistory } from "@codemirror/commands";
import { syntaxTree } from "@codemirror/language";
import { Prec, type EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { fenceLayout, inCodeFence } from "./codeFences";
import { rememberCharacter, searchCharacters, type CharacterItem } from "./characters";

export function shortcodeAt(state: EditorState, pos: number) {
  if (state.selection.ranges.length !== 1 || !state.selection.main.empty) return;
  const line = state.doc.lineAt(pos);
  const prefix = line.text.slice(0, pos - line.from);
  const match = /(?:^|[\s([>]):([a-zA-Z0-9_+-]{1,40})$/.exec(prefix);
  if (!match) return;
  const from = pos - match[1].length - 1;
  if (from < state.field(fenceLayout).body || inCodeFence(state, from)) return;
  for (let n = syntaxTree(state).resolveInner(from, 1); n; n = n.parent!) {
    if (["InlineCode", "CodeBlock", "FencedCode", "URL", "LinkTitle", "Image", "HTMLTag", "Comment"].includes(n.name)) return;
  }
  // A user typing an inline example has not typed its closing backticks yet.
  let open = "";
  for (const run of prefix.matchAll(/\\.|`+/g)) {
    if (run[0][0] !== "`") continue;
    if (!open) open = run[0];
    else if (open === run[0]) open = "";
  }
  if (!open) return { from, query: match[1].toLowerCase() };
}

export function insertCharacter(view: EditorView, item: CharacterItem) {
  view.dispatch({
    ...view.state.replaceSelection(item.value), scrollIntoView: true,
    annotations: isolateHistory.of("full"), userEvent: "input.character",
  });
  rememberCharacter(item);
}

export const characterCompletions: CompletionSource = ({ state, pos }) => {
  const token = shortcodeAt(state, pos);
  if (!token) return null;
  const items = searchCharacters(token.query).slice(0, 12);
  if (!items.length) return null;
  return {
    from: token.from, filter: false,
    options: items.map(item => ({
      label: item.value + "  :" + item.code + ":", detail: item.name,
      apply(view, completion, from, to) {
        view.dispatch({
          changes: { from, to, insert: item.value }, selection: { anchor: from + item.value.length },
          annotations: [pickedCompletion.of(completion), isolateHistory.of("full")],
          userEvent: "input.complete", scrollIntoView: true,
        });
        rememberCharacter(item);
      },
    })),
  };
};

export const characterExtensions = [
  autocompletion({
    override: [characterCompletions], defaultKeymap: false, icons: false,
    activateOnTypingDelay: 45, interactionDelay: 0,
  }),
  // A pending completion on ordinary typing must not intercept Esc or Tab.
  Prec.high(keymap.of([
    { key: "Escape", run: view => {
      const { state } = view;
      if (completionStatus(state) !== "active" && !shortcodeAt(state, state.selection.main.head)) return false;
      return closeCompletion(view);
    } },
    { key: "ArrowDown", run: moveCompletionSelection(true) },
    { key: "ArrowUp", run: moveCompletionSelection(false) },
    { key: "Enter", run: acceptCompletion },
    { key: "Tab", run: acceptCompletion },
  ])),
  EditorView.inputHandler.of((view, from, to, input) => {
    if (input !== ":" || from !== to || view.composing) return false;
    const token = shortcodeAt(view.state, from);
    if (!token) return false;
    const item = searchCharacters(token.query).find(i => i.code === token.query);
    if (!item) return false;
    view.dispatch({
      changes: { from: token.from, to, insert: item.value },
      selection: { anchor: token.from + item.value.length }, scrollIntoView: true,
      annotations: isolateHistory.of("full"), userEvent: "input.complete",
    });
    rememberCharacter(item);
    return true;
  }),
  EditorView.theme({
    ".cm-tooltip-autocomplete": {
      background: "var(--popup-bg-color)", color: "var(--reverse-primary-color)",
      border: "1px solid var(--border-color)", boxShadow: "var(--shadow-popup)", borderRadius: "4px",
    },
    ".cm-tooltip-autocomplete > ul": { fontFamily: "var(--font-ui)", fontSize: "13px", maxHeight: "232px" },
    ".cm-tooltip-autocomplete > ul > li": { lineHeight: "26px", padding: "0 8px" },
    ".cm-tooltip-autocomplete > ul > li[aria-selected]": {
      background: "var(--list-selected)", color: "var(--list-selected-text)",
    },
    ".cm-completionDetail": { fontStyle: "normal", marginLeft: "18px", opacity: ".8" },
  }),
];
