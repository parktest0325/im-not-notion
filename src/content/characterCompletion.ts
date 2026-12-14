// B60. Shortcodes are a typing aid, never a transformation on load, paste or save.
import {
  acceptCompletion, autocompletion, closeCompletion, completionStatus, moveCompletionSelection,
  pickedCompletion, type CompletionSource,
} from "@codemirror/autocomplete";
import { isolateHistory } from "@codemirror/commands";
import { syntaxTree } from "@codemirror/language";
import { Prec, StateEffect, StateField, type EditorState } from "@codemirror/state";
import { Decoration, EditorView, keymap, WidgetType, type DecorationSet } from "@codemirror/view";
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

// B66. Draw candidates at exactly the ranges that replaceSelection would change.
// Browsing never edits the document, maps the selection or adds an undo step.
class CharacterWidget extends WidgetType {
  constructor(readonly value: string, readonly main: boolean) { super(); }
  eq(other: CharacterWidget) { return this.value === other.value && this.main === other.main; }
  toDOM() {
    const node = document.createElement("span");
    node.className = "cm-character-preview";
    if (this.main) node.dataset.main = "";
    node.setAttribute("aria-hidden", "true");
    node.textContent = this.value;
    return node;
  }
}

export const previewCharacter = StateEffect.define<string | null>();
export const characterPreview = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(previous, tr) {
    for (const effect of tr.effects) {
      if (!effect.is(previewCharacter)) continue;
      const value = effect.value;
      if (!value) return Decoration.none;
      const { ranges, mainIndex } = tr.state.selection;
      return Decoration.set(ranges.map(({ from, to }, i) => {
        const widget = new CharacterWidget(value, i === mainIndex);
        const item = from === to ? Decoration.widget({ widget, side: 1 }) : Decoration.replace({ widget });
        return item.range(from, to);
      }));
    }
    return tr.docChanged || tr.selection ? Decoration.none : previous;
  },
  provide: field => EditorView.decorations.from(field),
});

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
  characterPreview,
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
    ".cm-character-preview": {
      backgroundColor: "var(--accent-tint)", color: "var(--reverse-primary-color)",
      outline: "1px solid var(--accent-color)", outlineOffset: "1px", borderRadius: "2px",
      whiteSpace: "pre", userSelect: "none", pointerEvents: "none",
    },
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
