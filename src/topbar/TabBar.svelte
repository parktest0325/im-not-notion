<script lang="ts">
  import { afterUpdate, onMount, onDestroy } from "svelte";
  import { ChevronDown, FileCog, X } from "lucide-svelte";
  import MarkdownIcon from "../resource/MarkdownIcon.svelte";
  import { documentLabels } from "./tabLabels";
  import { openTabs, keepOpenTabs, relativeFilePath, selectedCursor, pushClosedTab, popClosedTab, isEditingFileName } from "../stores";
  import { registerAction, unregisterAction } from "../shortcut";
  import { session } from "../workspace/session";
  export let confirmClose: (path: string) => Promise<boolean>;
  export let focusDocument: () => void;
  import { isTool, toolDefinitions } from "../workspace/toolTabs";
  const { busy, tabs, site, tree } = session();
  const { active, opened } = tabs;
  $: selected = $active ?? $relativeFilePath;

  let tabsEl: HTMLDivElement | null = null;
  let overflowing = false;
  let showList = false;

  // B67, B185. Use the same labels in the strip, overflow list and close actions.
  $: allTabs = [
    ...$opened.map(path => {
      const name = toolDefinitions[path].label;
      return { path, name, split: name.length, detail: "" };
    }),
    ...documentLabels($openTabs, site.capabilities.folder?.filename),
  ];

  function activate(path: string) {
    if (isTool(path)) return tabs.select(path);
    if ($busy && path !== $relativeFilePath) return;
    tabs.select(null);
    if (path === $relativeFilePath) return;
    // B196. Select the same document as a sidebar click, keeping each tab's edits.
    selectedCursor.set(tree.cursorFor(path));
    relativeFilePath.set(path);
  }

  export async function closeTab(path: string, keyboard = false) {
    if (isTool(path)) {
      tabs.close(path);
      if (keyboard && !$active) focusDocument();
      return;
    }
    if ($busy || !await confirmClose(path)) return;
    const idx = [...$openTabs.keys()].indexOf(path);
    if (idx < 0) return;
    pushClosedTab(path); // Mod+Shift+T 복원용
    keepOpenTabs(tab => tab !== path);
    if (path === $relativeFilePath) {
      const next = [...$openTabs.keys()];
      const fallback = next[idx] ?? next[idx - 1];
      if (fallback) {
        activate(fallback);
        if (keyboard) focusDocument();
      } else {
        relativeFilePath.set("");
        if (!$active && $opened.length) tabs.select($opened[0]);
        selectedCursor.set("");
      }
    }
  }

  function onAuxClick(e: MouseEvent, path: string) {
    if (e.button === 1) {
      e.preventDefault();
      closeTab(path);
    }
  }

  // 세로 휠로 탭 가로 스크롤 (스크롤바는 숨김)
  function onWheel(e: WheelEvent) {
    if (!tabsEl) return;
    const delta = Math.abs(e.deltaY) > Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
    if (delta !== 0) {
      e.preventDefault();
      tabsEl.scrollLeft += delta;
    }
  }

  let prevActive = "";
  let lastWidth = 0;
  let lastLeft = 0, lastSize = 0;
  function alignTabs() {
    if (!tabsEl) return;
    const width = tabsEl.clientWidth;
    const ov = tabsEl.scrollWidth > width + 1;
    if (ov !== overflowing) overflowing = ov;
    const tab = tabsEl.querySelector<HTMLElement>(".tab.active");
    if (tab && (selected !== prevActive || width !== lastWidth ||
        tab.offsetLeft !== lastLeft || tab.offsetWidth !== lastSize)) {
      prevActive = selected;
      lastWidth = width;
      lastLeft = tab.offsetLeft;
      lastSize = tab.offsetWidth;
      tab.scrollIntoView({ inline: "nearest", block: "nearest" });
    }
  }
  afterUpdate(alignTabs);
  onMount(() => {
    const observer = new ResizeObserver(alignTabs);
    if (tabsEl) observer.observe(tabsEl);
    return () => observer.disconnect();
  });

  // B175. Reuse closeTab for modified articles, tool panes and the last open document.
  onMount(() => {
    registerAction("close-tab", () => {
      if (selected && !$isEditingFileName) void closeTab(selected, true);
    });
    registerAction("reopen-tab", () => {
      if ($busy || $isEditingFileName) return;
      const p = popClosedTab([...$openTabs.keys()]);
      if (p) {
        activate(p);
        focusDocument();
      }
    });
  });
  onDestroy(() => {
    unregisterAction("close-tab");
    unregisterAction("reopen-tab");
  });

  function onWindowClick(e: MouseEvent) {
    const t = e.target as HTMLElement;
    if (!t?.closest?.(".tab-overflow")) showList = false;
  }
</script>

<svelte:window on:click={onWindowClick} />

<div class="tabbar-wrap">
  <div class="tabbar" role="tablist" aria-label="열린 탭" bind:this={tabsEl} on:wheel|nonpassive={onWheel}>
    {#each allTabs as { path: tab, name, detail, split } (tab)}
      {@const label = detail ? name + " " + detail : name}
      {@const draft = $openTabs.get(tab)?.buffer}
      {@const warning = draft?.conflict || draft?.error}
      <div
        class="tab"
        class:active={tab === selected}
        class:qualified={!!detail}
        role="tab"
        tabindex="0"
        aria-selected={tab === selected}
        aria-label={label}
        title={isTool(tab) ? name : tab}
        on:click={() => activate(tab)}
        on:keydown={(e) => { if (e.target === e.currentTarget && e.key === "Enter") activate(tab); }}
        on:auxclick={(e) => onAuxClick(e, tab)}
        on:mousedown={(e) => { if (e.button === 1) e.preventDefault(); }}
      >
        {#if isTool(tab)}
          <svelte:component this={toolDefinitions[tab].icon} size={15}/>
        {:else if tree.isFolderFile(tab)}<FileCog size={15}/>
        {:else}<MarkdownIcon />{/if}
        <span class="tab-name" title={isTool(tab) ? name : name + "\n" + tab}>
          <span class="tab-start">{name.slice(0, split)}</span>{#if split < name.length}<span class="tab-end">{name.slice(split)}</span>{/if}
        </span>
        {#if detail}<span class="tab-detail">{detail}</span>{/if}
        <button class="tab-close" class:modified={draft?.dirty || !!warning} class:warning={!!warning}
          title={warning || (draft?.dirty ? "저장하지 않은 변경 사항" : "탭 닫기")}
          aria-label={label + " 탭 닫기"} on:click|stopPropagation={() => closeTab(tab)}>
          <X size={15}/>
        </button>
      </div>
    {/each}
  </div>

  {#if overflowing || showList}
    <div class="tab-overflow">
      <button class="overflow-btn" title="열린 글 목록" aria-label="열린 글 목록" on:click={() => (showList = !showList)}>
        <ChevronDown size={14} />
      </button>
      {#if showList}
        <!-- 목록 안에서 닫기(× 또는 휠클릭)해도 드롭다운은 유지 —
             접힘은 ⌄ 재클릭 또는 바깥 클릭으로만 -->
        <div class="tab-list modal-surface" role="listbox">
          {#each allTabs as { path: tab, name, detail } (tab)}
            {@const label = detail ? name + " " + detail : name}
            {@const draft = $openTabs.get(tab)?.buffer}
            {@const warning = draft?.conflict || draft?.error}
            <div
              class="tab-list-item"
              class:active={tab === selected}
              on:auxclick={(e) => onAuxClick(e, tab)}
              on:mousedown={(e) => { if (e.button === 1) e.preventDefault(); }}
              role="option"
              aria-selected={tab === selected}
              tabindex="-1"
            >
              <button class="tab-list-name btn-plain hover-surface" title={isTool(tab) ? name : name + "\n" + tab}
                aria-label={label} on:click={() => { activate(tab); showList = false; }}>
                <span class="tab-start">{name}</span>
                {#if detail}<span class="tab-detail">{detail}</span>{/if}
              </button>
              <button class="tab-list-close btn-plain" class:modified={draft?.dirty || !!warning} class:warning={!!warning}
                title={warning || (draft?.dirty ? "저장하지 않은 변경 사항" : "탭 닫기")}
                aria-label={label + " 탭 닫기"} on:click={() => closeTab(tab)}><X size={14}/></button>
            </div>
          {/each}
          {#if allTabs.length === 0}
            <div class="tab-list-empty">열린 탭이 없습니다.</div>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  /* TopBar 행 안에 내장 — 배경/테두리는 행이 담당 */
  .tabbar-wrap {
    position: relative;
    display: flex;
    width: 100%;
    height: 100%;
    min-width: 0;
  }

  .tabbar {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: stretch;
    overflow-x: auto;
    overflow-y: hidden;
    user-select: none;
    scrollbar-width: none; /* 스크롤바 숨김 — 휠/⋯ 버튼으로 탐색 */
  }
  .tabbar::-webkit-scrollbar {
    display: none;
  }

  .tab {
    display:flex;
    align-items:center;
    gap:7px;
    padding:0 7px 0 11px;
    max-width:min(250px, 100%);
    min-width:108px;
    flex:none;
    font-size:13px;
    background-color:var(--tab-bg);
    color:var(--muted-fg);
    border-right:1px solid var(--border-color);
    border-bottom:1px solid var(--border-color);
    cursor:pointer;
    white-space:nowrap;
  }
  .tab:hover { background-color:var(--button-hover-bg-color); }
  .tab.active {
    background-color:var(--content-bg-color);
    color:var(--reverse-primary-color);
    border-bottom-color:transparent;
    box-shadow:inset 0 2px 0 var(--accent-color);
  }
  .tab-name {
    display:flex;
    flex:1 1 auto;
    min-width:0;
  }
  .tab-start, .tab-detail {
    overflow:hidden;
    text-overflow:ellipsis;
    min-width:0;
  }
  .tab-end {
    flex:none;
    max-width:48%;
    overflow:hidden;
  }
  .tab-detail {
    flex:none;
    max-width:42%;
    font-size:11px;
    color:var(--muted-fg);
  }
  .tab.qualified { max-width:min(270px, 100%); }
  .tab-start, .tab-end { white-space:pre; }
  .tab-close {
    flex:none;
    display:grid;
    place-items:center;
    width:20px;
    height:20px;
    border:none;
    background:none;
    padding:0;
    border-radius:4px;
    color:inherit;
    opacity:0;
  }
  .tab:hover .tab-close, .tab.active .tab-close, .tab-close:focus-visible { opacity:1; }
  .tab-close:hover { background-color:var(--button-hover-bg-color); }
  .tab-close.modified, .tab-list-close.modified { opacity:1; }
  .tab-close.warning, .tab-list-close.warning { color:var(--error-color); }
  .modified:not(:hover) :global(svg) { display:none; }
  .modified:not(:hover)::before {
    content:"";
    width:8px;
    height:8px;
    border-radius:50%;
    background:currentColor;
  }

  /* 오버플로 시 전체 탭 목록 */
  .tab-overflow {
    position: relative;
    display: flex;
    align-items: center;
    padding: 0 3px;
    border-left: 1px solid var(--border-color);
    flex-shrink: 0;
  }
  .overflow-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: none;
    background: none;
    box-shadow: none;
    border-radius: 3px;
    color: var(--reverse-secondary-color);
    opacity: 0.7;
  }
  .overflow-btn:hover {
    opacity: 1;
    border: none;
    background-color: var(--button-hover-bg-color);
  }
  .tab-list {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 100;
    min-width: 230px;
    width: max-content;
    max-width: min(460px, 80vw);
    max-height: 50vh;
    overflow-y: auto;
    border-radius: 6px;
    padding: 4px;
    font-family: var(--font-ui);
  }
  .tab-list-item {
    display: flex;
    align-items: center;
  }
  .tab-list-item.active .tab-list-name {
    color: var(--accent-strong);
    font-weight: 700;
  }
  .tab-list-name {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1;
    min-width: 0;
    text-align: left;
    padding: 3px 8px;
    font-size: 12px;
    border-radius: 3px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tab-list-name .tab-start { flex: 1; }
  .tab-list-close {
    display:grid;
    place-items:center;
    width:26px;
    height:22px;
    flex-shrink: 0;
    padding: 0 6px;
    opacity: 0.5;
    border-radius: 3px;
  }
  .tab-list-close:hover {
    opacity: 1;
  }
  .tab-list-empty {
    padding: 4px 8px;
    font-size: 12px;
    opacity: 0.5;
  }
</style>
