<script lang="ts">
  import { afterUpdate, onMount, onDestroy } from "svelte";
  import { ChevronDown, X } from "lucide-svelte";
  import MarkdownIcon from "../resource/MarkdownIcon.svelte";
  import { openTabs, relativeFilePath, selectedCursor, pushClosedTab, popClosedTab, isEditingFileName } from "../stores";
  import { registerAction, unregisterAction } from "../shortcut";
  import { session } from "../workspace/session";
  export let confirmClose: () => Promise<boolean>;
  export let focusDocument: () => void;
  import { isTool, toolDefinitions } from "../workspace/toolTabs";
  const { busy, dirty, tabs } = session();
  const { active, opened } = tabs;
  $: selected = $active ?? $relativeFilePath;

  let tabsEl: HTMLDivElement | null = null;
  let overflowing = false;
  let showList = false;

  // 파일이 열리면 탭 맨 앞에 등록 (이미 있으면 그 탭이 활성화될 뿐)
  $: {
    const p = $relativeFilePath;
    if (p && !$openTabs.includes(p)) {
      $openTabs = [p, ...$openTabs];
    }
  }

  // B67. Build the visible list after registering the current document.
  $: allTabs = [...$opened, ...$openTabs];

  // B50. Keep extensions visible and distinguish folder index files by their parent.
  function displayName(path: string): string {
    if (isTool(path)) return toolDefinitions[path].label;
    const parts = path.split("/").filter(Boolean);
    const name = parts.at(-1) ?? path;
    return name === "_index.md" || name === "index.md" ? parts.slice(-2).join("/") : name;
  }

  function activate(path: string) {
    if (isTool(path)) return tabs.select(path);
    if ($busy && path !== $relativeFilePath) return;
    tabs.select(null);
    if (path === $relativeFilePath) return;
    // 사이드바 클릭과 동일한 순서로 스토어 갱신 (unsaved 다이얼로그 흐름 재사용)
    selectedCursor.set(path.endsWith("/_index.md") ? path.slice(0, -"/_index.md".length) : path);
    relativeFilePath.set(path);
  }

  export async function closeTab(path: string, keyboard = false) {
    if (isTool(path)) {
      tabs.close(path);
      if (keyboard && !$active) focusDocument();
      return;
    }
    if ($busy) return;
    if ($dirty && path === $relativeFilePath && !await confirmClose()) return;
    const idx = $openTabs.indexOf(path);
    const next = $openTabs.filter((t) => t !== path);
    pushClosedTab(path); // Mod+Shift+T 복원용
    openTabs.set(next);
    if (path === $relativeFilePath) {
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
  function alignTabs() {
    if (!tabsEl) return;
    const width = tabsEl.clientWidth;
    const ov = tabsEl.scrollWidth > width + 1;
    if (ov !== overflowing) overflowing = ov;
    if (selected !== prevActive || width !== lastWidth) {
      prevActive = selected;
      lastWidth = width;
      tabsEl.querySelector<HTMLElement>(".tab.active")
        ?.scrollIntoView({ inline: "nearest", block: "nearest" });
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
      const p = popClosedTab($openTabs);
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
    {#each allTabs as tab (tab)}
      <div
        class="tab"
        class:active={tab === selected}
        role="tab"
        tabindex="0"
        aria-selected={tab === selected}
        title={isTool(tab) ? displayName(tab) : tab}
        on:click={() => activate(tab)}
        on:keydown={(e) => { if (e.target === e.currentTarget && e.key === "Enter") activate(tab); }}
        on:auxclick={(e) => onAuxClick(e, tab)}
        on:mousedown={(e) => { if (e.button === 1) e.preventDefault(); }}
      >
        {#if isTool(tab)}
          <svelte:component this={toolDefinitions[tab].icon} size={15}/>
        {:else}<MarkdownIcon />{/if}
        <span class="tab-name">{displayName(tab)}</span>
        <button class="tab-close" class:modified={$dirty && tab === $relativeFilePath}
          title={$dirty && tab === $relativeFilePath ? "저장하지 않은 변경 사항" : "탭 닫기"}
          aria-label={displayName(tab) + " 탭 닫기"} on:click|stopPropagation={() => closeTab(tab)}>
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
          {#each allTabs as tab (tab)}
            <div
              class="tab-list-item"
              class:active={tab === selected}
              on:auxclick={(e) => onAuxClick(e, tab)}
              on:mousedown={(e) => { if (e.button === 1) e.preventDefault(); }}
              role="option"
              aria-selected={tab === selected}
              tabindex="-1"
            >
              <button class="tab-list-name btn-plain hover-surface" title={tab}
                on:click={() => { activate(tab); showList = false; }}>{displayName(tab)}</button>
              <button class="tab-list-close btn-plain" title="탭 닫기" on:click={() => closeTab(tab)}>×</button>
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
    max-width:210px;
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
    flex:1;
    min-width:0;
    overflow:hidden;
    text-overflow:ellipsis;
  }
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
    min-width: 190px;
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
  .tab-list-close {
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
