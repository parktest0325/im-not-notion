<script lang="ts">
  // B60. Keep keyboard focus in the filter while browsing a compact grid.
  import { onMount, tick } from "svelte";
  import { EditorView } from "@codemirror/view";
  import { Clock3, CornerDownLeft, Search, Star, X } from "lucide-svelte";
  import {
    categories, characterList, characterHistory, initialCharacterCategory, toggleFavorite, type CharacterItem,
  } from "./characters";
  import { previewCharacter } from "./characterCompletion";

  export let editor: EditorView;
  export let pick: (item?: CharacterItem) => void;
  let dialog: HTMLDialogElement;
  let search: HTMLInputElement;
  let grid: HTMLDivElement;
  let history = characterHistory();
  let query = "";
  let category: string = initialCharacterCategory(history);
  let ready = false;
  let index = 0;
  $: items = characterList(category, query, history);
  $: current = items[index];
  $: favorite = !!current && history.favorites.includes(current.code);

  // B66. The selected option is shared by hover, keyboard navigation and search.
  $: if (ready) {
    editor.dispatch({ effects: previewCharacter.of(current?.value ?? null) });
    reveal();
  }

  // B64, B66. Follow the actual glyph when it wraps or replaces a selection.
  function anchor() {
    const preview = editor.contentDOM.querySelector(".cm-character-preview[data-main]");
    const { head, assoc } = editor.state.selection.main;
    return preview?.getBoundingClientRect() ?? editor.coordsAtPos(head, assoc || 1);
  }

  function place() {
    const caret = anchor();
    const pane = editor.scrollDOM.getBoundingClientRect();
    const edge = 8, gap = 5;
    const clamp = (y: number) => Math.min(innerHeight - edge, Math.max(edge, y));
    const below = clamp((caret?.bottom ?? pane.top) + gap);
    const above = clamp((caret?.top ?? pane.top) - gap);
    const room = innerHeight - edge - below;
    const down = room >= 250 || room >= above - edge;
    const height = Math.min(336, down ? room : above - edge);
    const left = Math.min(caret?.left ?? pane.left, innerWidth - dialog.offsetWidth - edge);
    dialog.style.left = Math.max(edge, left) + "px";
    // Small favorites and recent lists should cover only as much of the article as needed.
    dialog.style.top = down ? below + "px" : "auto";
    dialog.style.bottom = down ? "auto" : innerHeight - above + "px";
    dialog.style.maxHeight = height + "px";
  }

  function reveal() {
    // A window resize or a minimap scroll can move the caret out of the rendered range.
    const caret = anchor();
    const pane = editor.scrollDOM.getBoundingClientRect();
    if (!caret || caret.bottom < pane.top || caret.top > pane.bottom ||
        caret.left < pane.left || caret.left > pane.right) {
      const { from, head } = editor.state.selection.main;
      editor.dispatch({ effects: EditorView.scrollIntoView(current ? from : head) });
    }
    place();
  }

  onMount(() => {
    dialog.addEventListener("keydown", navigate);
    dialog.addEventListener("pointerdown", outside);
    dialog.showModal();
    ready = true;
    search.focus({ preventScroll: true });
    const observer = new ResizeObserver(reveal);
    observer.observe(editor.scrollDOM);
    observer.observe(editor.contentDOM);
    // A late inline image can shift the caret even when the editor still fits its pane.
    let frame = 0;
    function imageLayout() {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(reveal);
    }
    editor.contentDOM.addEventListener("load", imageLayout, true);
    editor.contentDOM.addEventListener("error", imageLayout, true);
    window.addEventListener("resize", reveal);
    editor.scrollDOM.addEventListener("scroll", place);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
      editor.contentDOM.removeEventListener("load", imageLayout, true);
      editor.contentDOM.removeEventListener("error", imageLayout, true);
      window.removeEventListener("resize", reveal);
      editor.scrollDOM.removeEventListener("scroll", place);
      dialog.removeEventListener("keydown", navigate);
      dialog.removeEventListener("pointerdown", outside);
      if (editor.dom.isConnected) editor.dispatch({ effects: previewCharacter.of(null) });
      dialog.close();
    };
  });

  function outside(event: PointerEvent) {
    if (event.target !== dialog) return;
    const r = dialog.getBoundingClientRect();
    if (event.clientX < r.left || event.clientX > r.right || event.clientY < r.top || event.clientY > r.bottom) {
      event.preventDefault(); // Avoid a follow-up mousedown blurring the restored CodeMirror focus.
      pick();
    }
  }

  function select(next: number) {
    index = Math.max(0, Math.min(items.length - 1, next));
    grid.children[index]?.scrollIntoView({ block: "nearest" });
  }

  function filter(name: string, value = "") {
    query = value;
    category = name;
    index = 0;
    grid.scrollTop = 0;
    search.focus();
  }

  function searchItems(value: string) {
    filter(value ? "전체" : initialCharacterCategory(history), value);
  }

  async function star() {
    if (!current) return;
    history = toggleFavorite(current);
    await tick();
    select(index);
    search.focus();
  }

  function navigate(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.isComposing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      pick();
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "d") {
      event.preventDefault();
      star();
    } else if (event.target === search) {
      const cols = Number(getComputedStyle(grid).getPropertyValue("--columns"));
      const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -cols, ArrowDown: cols }[event.key];
      if (step) {
        event.preventDefault();
        select(index + step);
      } else if (event.key === "Enter" && current) {
        event.preventDefault();
        pick(current);
      }
    }
  }
</script>

<dialog bind:this={dialog} aria-label="이모지와 특수문자" on:cancel|preventDefault={() => pick()}>
  <div class="filter">
    <Search size={16}/>
    <input type="text" aria-label="이모지와 특수문자 검색" placeholder="이름이나 기호 검색" autocomplete="off"
      role="combobox" aria-expanded="true" aria-autocomplete="list" aria-controls="character-list"
      aria-activedescendant={current ? "char-" + current.code : undefined}
      bind:this={search} value={query} on:input={(event) => searchItems(event.currentTarget.value)} />
    <button type="button" aria-label="닫기" title="닫기 (Esc)" on:click={() => pick()}><X size={16}/></button>
  </div>
  <nav aria-label="문자 종류">
    {#each ["즐겨찾기", "최근", "전체", ...categories] as name}
      <button type="button" aria-label={name} title={name} aria-pressed={category === name}
        on:click={() => filter(name)}>
        {#if name === "최근"}<Clock3 size={15}/>
        {:else if name === "즐겨찾기"}<Star size={15}/>
        {:else}{name}{/if}
      </button>
    {/each}
  </nav>
  <div class="grid" bind:this={grid} id="character-list" role="listbox" aria-label="문자 선택">
    {#each items as item, i (item.code)}
      <button type="button" role="option" id={"char-" + item.code}
        aria-label={item.name + " :" + item.code + ":"} title={item.name + " :" + item.code + ":"}
        tabindex="-1" aria-selected={i === index}
        class:lines={item.category === "트리"} on:pointermove={() => index = i} on:click={() => pick(item)}>
        {item.value}
      </button>
    {/each}
  </div>
  {#if !items.length}
    <div class="empty" role="status">
      {#if category === "즐겨찾기"}별을 눌러 자주 쓰는 문자를 추가하세요.
      {:else if category === "최근"}최근에 사용한 문자가 없습니다.
      {:else}일치하는 문자가 없습니다.{/if}
    </div>
  {/if}
  <footer>
    {#if current}
      <span class="sample">{current.value}</span>
      <span class="name">{current.name}</span>
      <span class="alias">:{current.code}:</span>
      <button type="button" aria-label={favorite ? "즐겨찾기 해제" : "즐겨찾기 추가"} aria-pressed={favorite}
        title={(favorite ? "즐겨찾기 해제" : "즐겨찾기 추가") + " (Ctrl+D)"} on:click={star}>
        <Star size={16} fill={favorite ? "currentColor" : "none"}/>
      </button>
      <button type="button" class="accept btn-primary" on:click={() => pick(current)}><CornerDownLeft size={13}/>삽입</button>
    {/if}
  </footer>
</dialog>

<style>
  dialog {
    position:fixed; inset:auto; width:min(436px,calc(100vw - 16px)); max-width:none;
    max-height:calc(100dvh - 16px); margin:0; padding:8px; overflow:auto; border-radius:4px;
    background:var(--popup-bg-color); color:var(--reverse-primary-color);
    border:1px solid var(--border-color); box-shadow:var(--shadow-popup);
    font:13px/1.5 var(--font-ui); user-select:none;
  }
  dialog[open] { display:flex; flex-direction:column; }
  dialog::backdrop { background:transparent; }
  button:not(.accept) { background:transparent; }
  button { border:0; display:inline-flex; align-items:center; justify-content:center; padding:0 6px; min-height:28px; border-radius:3px; }
  button:not(.accept):hover { background:var(--button-hover-bg-color); }
  button:focus-visible { outline:1px solid var(--accent-color); }
  .filter, nav, footer { flex:none; display:flex; align-items:center; }
  .filter { gap:7px; padding:1px 2px 1px 8px; border:1px solid var(--input-border); border-radius:3px; background:var(--input-bg-color); }
  .filter:focus-within { border-color:var(--accent-color); }
  .filter input { width:0; flex:1; border:0; padding:3px 0; outline:none; font:inherit; background:transparent; }
  nav { gap:1px; justify-content:space-between; padding:6px 0; overflow:auto hidden; white-space:nowrap; }
  nav button { min-width:29px; flex:none; }
  nav button[aria-pressed=true] { background:var(--accent-tint); color:var(--accent-strong); }
  .grid {
    --columns:9; display:grid; grid-template-columns:repeat(var(--columns), minmax(0,1fr));
    gap:2px; align-content:start; flex:0 1 auto; min-height:44px; overflow:auto;
    padding:3px 1px; border-top:1px solid var(--border-color); overscroll-behavior:contain;
  }
  .grid:empty { display:none; }
  .empty { min-height:44px; display:grid; place-items:center; color:var(--muted-fg); }
  .grid button, .sample { font:22px/1.1 "Segoe UI Emoji","Apple Color Emoji",sans-serif; }
  .grid button { height:39px; padding:0; }
  .grid button.lines { font:18px/1 var(--font-mono); }
  .grid button[aria-selected=true] { color:var(--list-selected-text); background:var(--list-selected); outline:1px solid var(--accent-color); }
  footer { border-top:1px solid var(--border-color); padding-top:8px; gap:9px; min-height:37px; }
  .sample { text-align:center; min-width:32px; }
  .name { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  .alias { flex:1; font:12px/1.5 var(--font-mono); color:var(--muted-fg); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  footer button[aria-pressed=true] { color:var(--warning-color); }
  .accept { gap:5px; padding-inline:10px; flex:none; }
  @media (max-height:440px) {
    nav { padding:2px 0; }
    footer { padding-top:3px; min-height:31px; }
  }
  @media (max-width:440px) {
    .grid { --columns:7; }
    nav { flex-wrap:wrap; justify-content:start; }
    nav button { flex:auto; }
  }
  @media (max-width:360px) { .grid { --columns:6; } }
</style>
