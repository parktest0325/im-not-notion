<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { get } from "svelte/store";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { provideSession } from "./workspace/session";
  import { describe } from "./workspace/api";
  import type { OpenedWorkspace, SavedSite } from "./types/generated";
  import { ask } from "@tauri-apps/plugin-dialog";
  import MainContent from "./content/MainContent.svelte";
  import Sidebar from "./sidebar/Sidebar.svelte";
  import TopBar from "./topbar/TopBar.svelte";
  import Toast from "./component/Toast.svelte";
  import StatusBar from "./component/StatusBar.svelte";
  import PluginResultPopup from "./sidebar/PluginResultPopup.svelte";
  import PluginDownloadPopup from "./sidebar/PluginDownloadPopup.svelte";
  import { handleShortcutEvent, buildShortcutMap, registerAction, unregisterAction } from "./shortcut";
  import { url, contentPaths, hiddenPath, relativeFilePath, openTabs, clearClosedTabs, fullFilePath, lastSavedAt, addToast, isConnected, activeServerName, selectedCursor, isEditingFileName, isEditingContent, renamingPath, gotoLine, treeContextMenu } from "./stores";
  import { dispatchPluginActions } from "./pluginActions";
  import type { PluginAction, DownloadItem } from "./types/setting";
  import "./theme"; // Initialize theme on app startup

  export let opened: OpenedWorkspace;
  export let server: SavedSite | undefined;
  export let leave: (settings: boolean) => void;
  const { site, root, shortcuts, hugo } = opened;
  url.set(hugo?.url ?? "");
  contentPaths.set(hugo?.content_paths ?? []);
  hiddenPath.set(hugo?.hidden_path ?? "");

  let isMenuOpen = true;
  const { api, dirty, busy, tree } = provideSession(opened);
  isConnected.set(true);
  activeServerName.set(server?.preview_url
    ? "로컬 테스트 · " + server.name
    : (server?.name || root) + " · " + site.profile);

  async function allowLeave() {
    if ($busy) { addToast("진행 중인 작업이 끝난 뒤 다시 시도하세요.", "info"); return false; }
    return !$dirty || await ask("저장하지 않은 편집 내용을 버릴까요?", { title: "저장하지 않은 글" });
  }

  async function leaveWorkspace(settings = false) {
    if (!await allowLeave()) return;
    try {
      await api.close();
      leave(settings);
    } catch (e) { addToast(describe(e)); }
  }

  function toggleMenu(): void {
    isMenuOpen = !isMenuOpen;
  }

  buildShortcutMap(shortcuts, []);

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

<svelte:window on:keydown={handleShortcutEvent} />

<div class="flex flex-col h-screen">
  <div class="flex flex-1 min-h-0">
    <Sidebar {isMenuOpen} {toggleMenu} {leaveWorkspace} />
    <div class="flex-grow flex flex-col bg-maincontent min-w-0">
      <TopBar {isMenuOpen} {toggleMenu} previewUrl={server?.preview_url} />
      <MainContent />
    </div>
  </div>
  <StatusBar />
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
