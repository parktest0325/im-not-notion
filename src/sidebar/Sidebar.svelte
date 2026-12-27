<script lang="ts">
  // B50. The activity bar and the two views share the same mounted session.
  import { onMount } from "svelte";
  import { Files, Search, Settings, Monitor, Moon, Sun } from "lucide-svelte";
  import type { ConnectionAction, ConnectionMenuState } from "../workspace/connections";
  import type { WorkspaceInfo } from "../types/generated";
  import ConnectionMenu from "../workspace/ConnectionMenu.svelte";
  import FileControlSection from "./FileControlSection.svelte";
  import PathDialog from "../workspace/PathDialog.svelte";
  import { currentTheme, cycleTheme } from "../theme";

  export let menu: ConnectionMenuState;
  export let site: WorkspaceInfo | undefined;
  export let leaveWorkspace: (action: ConnectionAction) => void;

  const compact = window.matchMedia("(max-width: 660px)");
  let narrow = compact.matches;
  let expanded = true;
  let overlay = false;
  let searchView = false;
  let controls: FileControlSection;
  let dialog: PathDialog;
  $: visible = narrow ? overlay : expanded;

  onMount(() => {
    function resize() {
      narrow = compact.matches;
      overlay = false;
    }
    compact.addEventListener("change", resize);
    return () => compact.removeEventListener("change", resize);
  });

  function selectView(search: boolean) {
    const next = !visible || search !== searchView;
    if (narrow) overlay = next;
    else expanded = next;
    searchView = search;
  }

  // B172. Repeating Find should select the existing query, never collapse it.
  export function openSearch() {
    if (visible && searchView) controls.focusSearch();
    else selectView(true);
  }

  export function closeOverlay() {
    overlay = false;
  }

  $: themeLabel = { system: "시스템", light: "밝게", dark: "어둡게" }[$currentTheme];
</script>

<nav class="activity-bar" aria-label="작업 표시줄">
  <button class="activity-item" aria-label="탐색기" title={visible && !searchView ? "탐색기 접기" : "탐색기"}
    aria-pressed={visible && !searchView} aria-controls="side-panel" on:click={() => selectView(false)}>
    <Files />
  </button>
  <button class="activity-item" aria-label="검색 보기" title={visible && searchView ? "검색 접기" : "검색"}
    aria-pressed={visible && searchView} aria-controls="side-panel" disabled={!site} on:click={() => selectView(true)}>
    <Search />
  </button>
  {#if site}
    {#await import("./Buttons.svelte") then tools}
      <svelte:component this={tools.default} {site} />
    {/await}
  {/if}
  <div class="activity-bottom">
    <button class="activity-item" aria-label={"테마 변경 · " + themeLabel} title={"테마 변경 · " + themeLabel} on:click={cycleTheme}>
      {#if $currentTheme === "system"}<Monitor />{:else if $currentTheme === "light"}<Sun />{:else}<Moon />{/if}
    </button>
    <button class="activity-item" aria-label="연결 관리" title="연결 관리" disabled={menu.busy} on:click={() => leaveWorkspace("manage")}>
      <Settings />
    </button>
  </div>
</nav>

{#if narrow && overlay}
  <button class="scrim" aria-label="사이드바 닫기" on:click={() => overlay = false}></button>
{/if}
<aside id="side-panel" class="side-panel" class:narrow hidden={!visible} aria-label={searchView ? "검색" : "탐색기"}>
  <div class="panel-head">
    <span>{searchView ? "검색" : "탐색기"}</span>
    <ConnectionMenu {menu} change={leaveWorkspace} />
  </div>
  {#if site}
    <FileControlSection bind:this={controls} bind:searchView {visible} {dialog} on:open={closeOverlay} />
  {/if}
</aside>
<!-- B193. A native modal inside a hidden panel can block the editor invisibly on resize. -->
{#if site}<PathDialog bind:this={dialog} onFileCreated={closeOverlay} />{/if}

<style>
  .activity-bar {
    display:flex;
    flex-direction:column;
    flex:0 0 48px;
    min-height:0;
    overflow-y:auto;
    scrollbar-width:none;
    background:var(--activity-bg);
    border-right:1px solid var(--border-color);
  }
  .activity-bottom { margin-top:auto; }
  .side-panel {
    display:flex;
    flex-direction:column;
    width:clamp(214px,24vw,310px);
    min-height:0;
    flex:none;
    background:var(--sidebar-bg-color);
    border-right:1px solid var(--border-color);
  }
  .side-panel[hidden] { display:none; }
  .panel-head {
    display:flex;
    align-items:center;
    justify-content:space-between;
    flex:0 0 var(--tab-height);
    padding:0 8px 0 18px;
    gap:12px;
    font-size:12px;
    color:var(--reverse-secondary-color);
  }
  .panel-head > span { flex:none; }
  .scrim {
    position:absolute;
    z-index:29;
    inset:0 0 23px 48px;
    padding:0;
    border:0;
    border-radius:0;
    background:#0002;
  }
  .side-panel.narrow {
      position:absolute;
      z-index:30;
      left:48px;
      top:0;
      bottom:23px;
      width:min(268px,calc(100vw - 48px));
      box-shadow:3px 0 10px #0002;
  }
</style>
