<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { get } from "svelte/store";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { provideSession } from "./workspace/session";
  import { describe } from "./workspace/api";
  import type { OpenedWorkspace } from "./types/generated";
  import type { ConnectionAction, ConnectionMenuState } from "./workspace/connections";
  import MainContent from "./content/MainContent.svelte";
  import Sidebar from "./sidebar/Sidebar.svelte";
  import Toast from "./component/Toast.svelte";
  import { frontDialog } from "./component/dialogs";
  import { selection } from "./sidebar/treeSelection";
  import StatusBar from "./component/StatusBar.svelte";
  import PluginResultPopup from "./sidebar/PluginResultPopup.svelte";
  import PluginDownloadPopup from "./sidebar/PluginDownloadPopup.svelte";
  import { handleShortcutEvent, buildShortcutMap, registerAction, unregisterAction, resolvedMap, eventToString } from "./shortcut";
  import { relativeFilePath, openTabs, clearClosedTabs, fullFilePath, lastSavedAt, addToast, isConnected, activeServerName, selectedCursor, isEditingFileName, isEditingContent, renamingPath, gotoLine, treeContextMenu } from "./stores";
  import { dispatchPluginActions } from "./pluginActions";
  import type { PluginAction, DownloadItem } from "./types/setting";
  import "./theme"; // Initialize theme on app startup

  // CMS-12, B45. A missing connection leaves the normal editor and menu available.
  export let managing = false;
  export let opened: OpenedWorkspace | null;
  export let menu: ConnectionMenuState;
  export let change: (action: ConnectionAction) => Promise<void>;

  let leaving = false;
  let closingSession = false;
  let hasCode = false;
  let codeWrap = false;
  let content: MainContent;
  let sidebar: Sidebar;
  const workspace = opened ? provideSession(opened) : null;
  const tree = workspace?.tree;
  const activeTool = workspace?.tabs.active;
  const current = workspace?.current;
  const dirty = workspace?.dirty;
  const cursor = workspace?.cursor;
  onMount(() => {
    isConnected.set(!!opened);
    const name = opened ? menu.selected?.name || opened.root : "";
    const profile = opened?.site.profile;
    activeServerName.set(profile && name.toLowerCase() !== profile.toLowerCase() ? name + " · " + profile : name);
  });

  async function allowLeave() {
    if (!workspace) return true;
    if (get(workspace.busy)) { addToast("진행 중인 작업이 끝난 뒤 다시 시도하세요.", "info"); return false; }
    // B197. Inactive documents can still have unsaved changes.
    return content.confirmLeave();
  }

  // B45. Inspecting connection settings does not close the current document.
  export async function releaseWorkspace(): Promise<boolean> {
    if (leaving || menu.busy) return false;
    leaving = true;
    try {
      if (!await allowLeave()) return false;
      if (workspace) {
        // B197. Do not accept more input while a slow disconnect is completing.
        closingSession = true;
        workspace.busy.set(true);
        await workspace.api.close();
      }
      return true;
    } catch (e) {
      closingSession = false;
      workspace?.busy.set(false);
      content?.resumeEditing();
      addToast(describe(e));
      return false;
    } finally { leaving = false; }
  }

  buildShortcutMap(opened?.shortcuts ?? {}, []);

  // B172. Use the document mode even when focus has moved to the sidebar.
  function find() {
    if ($isEditingFileName) return;
    treeContextMenu.set(null);
    if ($isEditingContent) {
      sidebar.closeOverlay();
      content.findInDocument();
    } else sidebar.openSearch();
  }

  // Register global rename action
  if (tree) registerAction("rename", () => {
    const chosen = get(selection);
    const cursor = chosen ? (chosen.size === 1 ? [...chosen][0] : "") : get(selectedCursor);
    if (cursor && !tree.isFolderFile(cursor) && !get(isEditingFileName) && !get(isEditingContent)) {
      renamingPath.set(cursor);
    }
  });

  // Hook 결과의 PluginAction 수신
  let showHookResult = false;
  let hookResultTitle = "";
  let hookResultBody = "";
  let hookResultPages: any[] = [];
  let showHookDownload = false;
  let hookDownloadItems: DownloadItem[] = [];

  onMount(() => {
    const stop = getCurrentWindow().onCloseRequested(async event => {
      if (!await allowLeave()) event.preventDefault();
    });
    return () => { stop.then(dispose => dispose()); };
  });

  onMount(() => {
    if (!tree || !opened?.site.capabilities.plugins) return;
    const stop = listen<PluginAction>("plugin-hook-action", (event) => {
      dispatchPluginActions([event.payload], {
        refreshList: tree.refreshList,
        onShowResult: (title, body, pages) => {
          hookResultTitle = title;
          hookResultBody = body;
          hookResultPages = pages ?? [];
          showHookResult = true;
        },
        onDownloadFiles: (items) => {
          hookDownloadItems = items;
          showHookDownload = true;
        },
      });
    });
    return () => { stop.then(dispose => dispose()); };
  });

  onDestroy(() => {
    if (tree) unregisterAction("rename");
    isEditingFileName.set(false);
    renamingPath.set("");
    treeContextMenu.set(null);
    gotoLine.set(null);
    openTabs.set(new Map());
    clearClosedTabs();
    relativeFilePath.set("");
    selectedCursor.set("");
    fullFilePath.set("");
    lastSavedAt.set(null);
    isEditingContent.set(false);
    isConnected.set(false);
    activeServerName.set("");
  });
</script>

<!-- B175. Tool panes own their keys except for the workbench's close-tab shortcut. -->
<svelte:window on:keydown|capture={(event) => {
  if (!closingSession && opened && $activeTool && !managing && !$frontDialog && !event.defaultPrevented &&
      $resolvedMap.get(eventToString(event)) === "close-tab") {
    handleShortcutEvent(event, find);
    if (event.defaultPrevented) event.stopPropagation();
  }
}} on:keydown={(event) => {
  if (!closingSession && opened && !$activeTool && !managing && !$frontDialog && !event.defaultPrevented) handleShortcutEvent(event, find);
}} />

<!-- B65. showModal() blocks the background. An explicit inert here would also
     disable a nested save prompt when changing connections from Settings. -->
<div class="flex flex-col h-screen" inert={closingSession}>
  <div class="flex flex-1 min-h-0">
    <Sidebar bind:this={sidebar} leaveWorkspace={change} {menu} site={opened?.site} />
    <div class="flex-grow flex flex-col bg-maincontent min-w-0">
      {#if opened}
        <MainContent bind:this={content} {codeWrap} bind:hasCode />
      {:else}
        <div class="idle">
          {#if menu.busy}
            <p role="status">{menu.selected ? menu.selected.name + " 연결 중…" : "연결 확인 중…"}</p>
          {:else if menu.error}
            <strong>{menu.selected ? menu.selected.name + " 연결 실패" : "연결 목록을 열 수 없습니다."}</strong>
            <p role="alert">{menu.error}</p>
            <button on:click={() => change("retry")}>다시 연결</button>
            <button on:click={() => change("manage")}>연결 관리</button>
          {:else if menu.entries.length}
            <p>왼쪽 연결 메뉴에서 작업할 연결을 선택하세요.</p>
          {:else}
            <p>왼쪽 연결 메뉴에서 서버나 폴더를 추가하세요.</p>
            <button class="btn-primary" on:click={() => change("add")}>연결 추가</button>
          {/if}
        </div>
      {/if}
    </div>
  </div>
  <StatusBar openPalette={() => content?.openPalette()} site={opened?.site} root={opened?.root} hasDocument={!$activeTool && !!$current}
    manualSave={!!$current && !!tree?.isPolicy($current.path)} dirty={!!$dirty} cursor={$cursor ?? null} {hasCode} bind:codeWrap />
</div>

<Toast />

<PluginResultPopup
  show={showHookResult}
  title={hookResultTitle}
  body={hookResultBody}
  pages={hookResultPages}
  onClose={() => { showHookResult = false; }}
/>

{#if opened?.site.capabilities.plugins}
  <PluginDownloadPopup
    show={showHookDownload}
    items={hookDownloadItems}
    onClose={() => { showHookDownload = false; }}
  />
{/if}

<style>
  .idle { margin:auto; max-width:480px; padding:24px; text-align:center; line-height:1.75; font-size:14px; color:var(--reverse-secondary-color); overflow-wrap:anywhere; }
  .idle strong { color:var(--reverse-primary-color); }
  .idle button { margin:14px 4px 0; padding:5px 12px; border-radius:3px; }
</style>
