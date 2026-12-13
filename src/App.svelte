<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { get } from "svelte/store";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { provideSession } from "./workspace/session";
  import { describe } from "./workspace/api";
  import type { OpenedWorkspace } from "./types/generated";
  import type { ConnectionAction, ConnectionMenuState } from "./workspace/connections";
  import { PanelLeftOpen } from "lucide-svelte";
  import { ask } from "@tauri-apps/plugin-dialog";
  import MainContent from "./content/MainContent.svelte";
  import Sidebar from "./sidebar/Sidebar.svelte";
  import Toast from "./component/Toast.svelte";
  import StatusBar from "./component/StatusBar.svelte";
  import PluginResultPopup from "./sidebar/PluginResultPopup.svelte";
  import PluginDownloadPopup from "./sidebar/PluginDownloadPopup.svelte";
  import { handleShortcutEvent, buildShortcutMap, registerAction, unregisterAction } from "./shortcut";
  import { url, contentPaths, hiddenPath, relativeFilePath, openTabs, clearClosedTabs, fullFilePath, lastSavedAt, addToast, isConnected, activeServerName, selectedCursor, isEditingFileName, isEditingContent, renamingPath, gotoLine, treeContextMenu } from "./stores";
  import { dispatchPluginActions } from "./pluginActions";
  import type { PluginAction, DownloadItem } from "./types/setting";
  import "./theme"; // Initialize theme on app startup

  // CMS-12, B45. A missing connection leaves the normal editor and menu available.
  export let managing = false;
  export let opened: OpenedWorkspace | null;
  export let menu: ConnectionMenuState;
  export let change: (action: ConnectionAction) => Promise<void>;
  const hugo = opened?.hugo;
  url.set(hugo?.url ?? "");
  contentPaths.set(hugo?.content_paths ?? []);
  hiddenPath.set(hugo?.hidden_path ?? "");

  let isMenuOpen = true;
  let leaving = false;
  const workspace = opened ? provideSession(opened) : null;
  const tree = workspace?.tree;
  const current = workspace?.current;
  const dirty = workspace?.dirty;
  onMount(() => {
    isConnected.set(!!opened);
    const name = opened ? menu.selected?.name || opened.root : "";
    const profile = opened?.site.profile;
    activeServerName.set(profile && name.toLowerCase() !== profile.toLowerCase() ? name + " · " + profile : name);
  });

  async function allowLeave() {
    if (!workspace) return true;
    if (get(workspace.busy)) { addToast("진행 중인 작업이 끝난 뒤 다시 시도하세요.", "info"); return false; }
    return !get(workspace.dirty) || await ask("저장하지 않은 편집 내용을 버릴까요?", { title: "저장하지 않은 글" });
  }

  // B45. Inspecting connection settings does not close the current document.
  export async function releaseWorkspace(): Promise<boolean> {
    if (leaving || menu.busy) return false;
    leaving = true;
    try {
      if (!await allowLeave()) return false;
      if (workspace) await workspace.api.close();
      return true;
    } catch (e) {
      addToast(describe(e));
      return false;
    } finally { leaving = false; }
  }

  function toggleMenu(): void {
    isMenuOpen = !isMenuOpen;
  }

  buildShortcutMap(opened?.shortcuts ?? {}, []);

  // Register global rename action
  if (tree) registerAction("rename", () => {
    const cursor = get(selectedCursor);
    if (cursor && !get(isEditingFileName) && !get(isEditingContent)) {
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
    if (!tree) return;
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
    gotoLine.set(0);
    openTabs.set([]);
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

<svelte:window on:keydown={(event) => { if (opened && !managing && !event.defaultPrevented) handleShortcutEvent(event); }} />

<div class="flex flex-col h-screen" inert={managing}>
  <div class="flex flex-1 min-h-0">
    <Sidebar {isMenuOpen} {toggleMenu} leaveWorkspace={change} {menu} site={opened?.site} />
    <div class="flex-grow flex flex-col bg-maincontent min-w-0">
      {#if opened}
        <MainContent {isMenuOpen} {toggleMenu} />
      {:else}
        {#if !isMenuOpen}
          <button class="self-start p-3" on:click={toggleMenu} aria-label="사이드바 열기"><PanelLeftOpen size={16}/></button>
        {/if}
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
  <StatusBar hasDocument={!!$current} dirty={!!$dirty} />
</div>

<Toast />

<PluginResultPopup
  show={showHookResult}
  title={hookResultTitle}
  body={hookResultBody}
  pages={hookResultPages}
  onClose={() => { showHookResult = false; }}
/>

<PluginDownloadPopup
  show={showHookDownload}
  items={hookDownloadItems}
  onClose={() => { showHookDownload = false; }}
/>

<style>
  .idle { margin:auto; max-width:480px; padding:24px; text-align:center; line-height:1.75; font-size:14px; color:var(--reverse-secondary-color); overflow-wrap:anywhere; }
  .idle strong { color:var(--reverse-primary-color); }
  .idle button { margin:14px 4px 0; padding:8px 14px; border-radius:7px; }
</style>
