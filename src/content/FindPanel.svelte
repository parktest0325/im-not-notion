<script lang="ts">
  // B51, CMS-18. CodeMirror owns the query, document, selection and undo history.
  import { tick } from "svelte";
  import { ArrowDown, ArrowUp, CaseSensitive, ChevronRight, Regex, Replace, ReplaceAll, TextSelect, WholeWord, X } from "lucide-svelte";
  import { EditorSelection } from "@codemirror/state";
  import { EditorView, runScopeHandlers, type ViewUpdate } from "@codemirror/view";
  import {
    closeSearchPanel, findNext, findPrevious, getSearchQuery, replaceAll, replaceNext,
    SearchQuery, selectMatches, setSearchQuery,
  } from "@codemirror/search";

  export let view: EditorView;
  let query = getSearchQuery(view.state);
  let expanded = false;
  let searchField: HTMLInputElement;
  let replaceField: HTMLInputElement;
  const options = [
    { key: "caseSensitive", label: "대소문자 구분", icon: CaseSensitive },
    { key: "wholeWord", label: "단어 단위로 찾기", icon: WholeWord },
    { key: "regexp", label: "정규식 사용", icon: Regex },
  ] as const;

  // selectMatches supports 1,000 ranges. Count up to that limit, even on a very long post.
  const limit = 1000;
  function collect(spec: SearchQuery) {
    const hits: { from: number; to: number }[] = [];
    if (spec.valid) {
      const cursor = spec.getCursor(view.state);
      while (hits.length <= limit) {
        const next = cursor.next();
        if (next.done) break;
        hits.push(next.value);
      }
    }
    return hits;
  }

  let hits = collect(query);
  let selection = view.state.selection.main;
  $: current = hits.findIndex(m => m.from === selection.from && m.to === selection.to) + 1;
  $: count = hits.length > limit ? "1000+" : String(hits.length);
  $: invalid = !!query.search && !query.valid;
  $: status = !query.search ? "" : invalid ? "정규식 오류" : !hits.length ? "결과 없음"
    : current && current <= limit ? `${current} / ${count}` : `${count}개`;

  export function refresh(update: ViewUpdate) {
    const next = getSearchQuery(update.state);
    const changed = !next.eq(query);
    if (update.docChanged || changed) hits = collect(next);
    if (changed) query = next;
    selection = update.state.selection.main;
  }

  // Apply the first selection in the same transaction. Moving to it must not select the
  // contents of the search field while the user is still composing a query.
  function change(patch: Partial<SearchQuery>) {
    const next = new SearchQuery({ ...query, ...patch });
    if (query.eq(next)) return;
    const effect = setSearchQuery.of(next);
    if (next.valid && patch.replace === undefined) {
      const state = view.state;
      const hit = next.getCursor(state, state.selection.main.from).next();
      const first = hit.done ? next.getCursor(state).next() : hit;
      if (!first.done) {
        const match = EditorSelection.range(first.value.from, first.value.to);
        view.dispatch({ selection: match, effects: [effect, EditorView.scrollIntoView(match)] });
        return;
      }
    }
    view.dispatch({ effects: effect });
  }

  export function focusFind() {
    searchField.setAttribute("main-field", "true");
    searchField.focus();
    searchField.select();
  }

  export async function showReplace() {
    expanded = true;
    await tick();
    replaceField?.focus();
    replaceField?.select();
  }

  function toggleReplace() {
    if (expanded) {
      expanded = false;
      focusFind();
    } else showReplace();
  }

  export function onKeydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === "Enter" && (event.target === searchField || event.target === replaceField)) {
      if (hits.length) {
        if (event.target === replaceField) replaceNext(view);
        else (event.shiftKey ? findPrevious : findNext)(view);
      }
    } else if (!runScopeHandlers(view, event, "search-panel")) return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<div class="find-widget" role="search" aria-label="현재 글 검색">
  <button class="editor-icon expander" aria-label="바꾸기 표시" title="바꾸기 표시 (Ctrl+H)"
    aria-expanded={expanded} on:click={toggleReplace}><ChevronRight size={16}/></button>
  <div class="find-row">
    <div class="field" class:invalid>
      <input bind:this={searchField} aria-label="찾기" aria-invalid={invalid}
        name="search" placeholder="찾기" spellcheck="false" autocomplete="off" value={query.search}
        on:input={(e) => { if (!(e instanceof InputEvent && e.isComposing)) change({ search: e.currentTarget.value }); }}
        on:compositionend={(e) => change({ search: e.currentTarget.value })} />
      {#each options as option}
        <button class="editor-icon" title={option.label} aria-label={option.label}
          aria-pressed={query[option.key]} on:click={() => { change({ [option.key]: !query[option.key] }); searchField.focus(); }}>
          <svelte:component this={option.icon} size={16}/>
        </button>
      {/each}
    </div>
    <span class="count" class:empty={query.search && !hits.length} role="status">{status}</span>
    <div class="tools">
      <button class="editor-icon" title="이전 일치 항목 (Shift+Enter)" aria-label="이전 일치 항목" disabled={!hits.length}
        on:click={() => findPrevious(view)}><ArrowUp size={16}/></button>
      <button class="editor-icon" title="다음 일치 항목 (Enter)" aria-label="다음 일치 항목" disabled={!hits.length}
        on:click={() => findNext(view)}><ArrowDown size={16}/></button>
      <button class="editor-icon" title={hits.length > limit ? "1,000개까지 선택할 수 있습니다" : "일치 항목 모두 선택"}
        aria-label="일치 항목 모두 선택" disabled={!hits.length || hits.length > limit}
        on:click={() => { if (selectMatches(view)) view.focus(); }}><TextSelect size={15}/></button>
      <button class="editor-icon" title="찾기 닫기 (Esc)" aria-label="찾기 닫기"
        on:click={() => closeSearchPanel(view)}><X size={16}/></button>
    </div>
  </div>
  {#if expanded}
    <div class="find-row replace-row">
      <div class="field">
        <input bind:this={replaceField} name="replace" aria-label="바꿀 내용" placeholder="바꿀 내용" autocomplete="off"
          spellcheck="false" value={query.replace} on:input={(e) => change({ replace: e.currentTarget.value })} />
      </div>
      <div class="tools">
        <button class="editor-icon" title="바꾸기 (Enter)" aria-label="바꾸기" disabled={!hits.length}
          on:click={() => replaceNext(view)}><Replace size={16}/></button>
        <button class="editor-icon" title="모두 바꾸기" aria-label="모두 바꾸기" disabled={!hits.length}
          on:click={() => replaceAll(view)}><ReplaceAll size={16}/></button>
      </div>
    </div>
  {/if}
</div>

<style>
  /* The widget floats over wide documents. Reserve a row if it would cover the first lines. */
  :global(.cm-editor:has(> .cm-panels-top > .inn-find)) { container-type:inline-size; }
  :global(.cm-editor .cm-panels-top:has(> .inn-find)) {
    position:absolute;
    left:auto;
    right:min(16px, 3%);
    width:min(452px, 95%);
    z-index:6;
    overflow:visible;
    background:var(--search-bar-bg);
    border:1px solid var(--search-bar-border);
    border-top:0;
    border-radius:0 0 4px 4px;
    box-shadow:var(--shadow-popup);
  }
  :global(.inn-find) { container-type:inline-size; }
  @container (max-width: 600px) {
    :global(.cm-editor .cm-panels-top:has(> .inn-find)) {
      position:relative;
      right:auto;
      width:100%;
      flex:none;
      border-radius:0;
      box-shadow:none;
    }
  }
  .find-widget {
    display:grid;
    grid-template-columns:18px minmax(0,1fr);
    gap:4px;
    padding:4px 6px 5px 2px;
    color:var(--reverse-primary-color);
    font:13px/1.4 var(--font-ui);
  }
  .find-widget .editor-icon { width:23px; height:23px; border-radius:3px; }
  .find-widget .expander { width:18px; height:auto; }
  .expander[aria-expanded=true] { grid-row:1 / span 2; }
  .expander[aria-expanded=true] :global(svg) { transform:rotate(90deg); }
  .find-row {
    display:grid;
    grid-template-columns:minmax(0,1fr) 76px 95px;
    gap:5px;
    align-items:center;
  }
  .field {
    display:flex;
    align-items:center;
    min-width:0;
    height:28px;
    background:var(--input-bg-color);
    border:1px solid var(--input-border);
    border-radius:2px;
    padding:1px 2px 1px 0;
  }
  .field:focus-within { border-color:var(--accent-color); }
  .field.invalid { border-color:var(--error-color); }
  .field input {
    min-width:0;
    flex:1;
    background:transparent;
    font:inherit;
    padding:2px 6px;
    border:0;
    outline:none;
  }
  .count { text-align:center; font-size:12px; font-variant-numeric:tabular-nums; white-space:nowrap; }
  .count.empty { color:var(--error-color); }
  .tools { display:flex; gap:1px; }
  .replace-row .tools { grid-column:2 / -1; }
  @container (max-width: 372px) {
    .find-row { grid-template-columns:minmax(0,1fr) auto; row-gap:2px; }
    .find-row:not(.replace-row) .field { grid-column:1 / -1; }
    .count { text-align:left; padding-left:5px; }
  }
</style>
