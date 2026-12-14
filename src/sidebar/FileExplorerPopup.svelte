<script lang="ts">
  import { positionMenu } from "../component/dialogs";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { session } from "../workspace/session";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import type {
    ConflictItem, ConflictPolicy, FsEntry, TransferProgress,
  } from "../types/explorer";
  import { addToast } from "../stores";
  import ConflictModal from "./ConflictModal.svelte";
  import ProgressModal from "./ProgressModal.svelte";
  import ConfirmModal from "../component/ConfirmModal.svelte";
  import Popup from "../component/Popup.svelte";
  import { ArrowUp, Download, File, Folder, RefreshCw, Settings2 } from "lucide-svelte";

  const explorer = session().tools.explorer;
  type Item = { path: string; name: string; is_dir: boolean };

  export let show: boolean;
  export let closeExplorer: () => void;

  // ── State ──
  let cwd = "";
  let entries: FsEntry[] = [];
  let loading = false;
  let selected = new Set<string>();
  let lastClickedName: string | null = null;
  let contextMenu: { x: number; y: number; name: string } | null = null;
  let renamingName: string | null = null;
  let renameValue = "";
  let isDragOver = false;

  let downloadPath = "";
  let showSettings = false;
  let editingDownloadPath = "";

  // Delete confirmation
  let pendingDelete: Item[] = [];

  // Transfer
  let pendingItems: Item[] = [];
  let pendingTargetDir = "";
  let pendingDirection: "upload" | "download" | null = null;
  let conflicts: ConflictItem[] = [];
  let progress: TransferProgress | null = null;

  let disposed = false;

  // ── Lifecycle ──
  // 목록 로드는 최초로 열릴 때 lazy 실행 — 컴포넌트는 앱 시작 시 숨겨진 채
  // 마운트되므로 onMount에서 로드하면 SSH 연결 전에 실패 토스트가 뜨고,
  // 이후 열 때마다 오래된 목록이 보인다. 다시 열면 항상 새로고침한다.
  let initialized = false;

  $: if (show) {
    onShow();
  }

  async function onShow() {
    if (!initialized) {
      initialized = true;
      try { cwd = await explorer.home(); } catch { cwd = "/"; }
      try { downloadPath = await invoke<string>("get_download_path"); } catch { downloadPath = ""; }
    }
    await refresh();
  }

  onMount(() => {
    const progressListener = listen<TransferProgress>("transfer:progress", (e) => {
      if (disposed) return;
      progress = e.payload;
      if (progress.phase === "done") {
        addToast("전송을 마쳤습니다.", "success");
        setTimeout(() => { progress = null; refresh(); }, 500);
      } else if (progress.phase === "error") {
        addToast(`전송 실패 · ${progress.error ?? ""}`);
        setTimeout(() => (progress = null), 1500);
      }
    });

    // Native OS → app drag-drop (upload)
    const dropListener = getCurrentWebview().onDragDropEvent((event) => {
      if (disposed || !show || showSettings || showNewFolder || pendingDelete.length || pendingDirection || progress) return;
      if (event.payload.type === "over") {
        isDragOver = true;
      } else if (event.payload.type === "leave") {
        isDragOver = false;
      } else if (event.payload.type === "drop") {
        isDragOver = false;
        const paths = event.payload.paths;
        if (paths.length > 0) handleNativeDrop(paths);
      }
    });

    return () => {
      disposed = true;
      progressListener.then(unlisten => unlisten());
      dropListener.then(unlisten => unlisten());
    };
  });

  // ── Path helpers (remote always uses POSIX) ──
  function join(dir: string, name: string): string {
    return dir.endsWith("/") ? dir + name : dir + "/" + name;
  }
  function parent(dir: string): string {
    if (!dir || dir === "/") return "/";
    const idx = dir.lastIndexOf("/");
    return idx <= 0 ? "/" : dir.slice(0, idx);
  }

  // ── Listing ──
  async function refresh() {
    if (disposed) return;
    loading = true;
    try {
      entries = await explorer.list(cwd);
      selected.clear();
      selected = selected;
    } catch (e: any) {
      addToast(`목록을 불러오지 못했습니다. ${e}`);
      entries = [];
    } finally {
      loading = false;
    }
  }

  async function enter(entry: FsEntry) {
    if (!entry.is_dir) return;
    cwd = join(cwd, entry.name);
    await refresh();
  }
  async function goUp() {
    cwd = parent(cwd);
    await refresh();
  }

  // ── Selection ──
  function selectedItems(): Item[] {
    return Array.from(selected).map((name) => {
      const e = entries.find((x) => x.name === name)!;
      return { path: join(cwd, name), name, is_dir: e?.is_dir ?? false };
    });
  }
  function handleClick(e: MouseEvent, name: string) {
    if (e.shiftKey && lastClickedName) {
      const a = entries.findIndex((x) => x.name === lastClickedName);
      const b = entries.findIndex((x) => x.name === name);
      if (a >= 0 && b >= 0) {
        const [lo, hi] = a < b ? [a, b] : [b, a];
        for (let i = lo; i <= hi; i++) selected.add(entries[i].name);
      }
    } else if (e.ctrlKey || e.metaKey) {
      selected.has(name) ? selected.delete(name) : selected.add(name);
    } else {
      selected.clear();
      selected.add(name);
    }
    selected = selected;
    lastClickedName = name;
  }
  function handleContextMenu(e: MouseEvent, name: string) {
    e.preventDefault();
    if (!selected.has(name)) {
      selected.clear();
      selected.add(name);
      selected = selected;
    }
    contextMenu = { x: e.clientX, y: e.clientY, name };
  }
  function closeContextMenu() { contextMenu = null; }

  // ── Native OS drop (= upload) ──
  async function handleNativeDrop(localPaths: string[]) {
    pendingItems = localPaths.map((p) => ({
      path: p,
      name: p.split(/[\\\/]/).pop() ?? p,
      is_dir: false,
    }));
    pendingTargetDir = cwd;
    pendingDirection = "upload";
    await checkAndRun();
  }

  // ── Download ──
  async function downloadSelected() {
    closeContextMenu();
    const items = selectedItems();
    if (!items.length) return;
    pendingItems = items;
    pendingTargetDir = downloadPath;
    pendingDirection = "download";
    await checkAndRun();
  }

  // ── Transfer pipeline ──
  async function checkAndRun() {
    try {
      const paths = pendingItems.map((i) => i.path);
      conflicts = pendingDirection === "upload"
        ? await explorer.checkUpload(paths, pendingTargetDir)
        : await explorer.checkDownload(paths, pendingTargetDir);
    } catch (e: any) {
      addToast(`같은 이름의 파일을 확인하지 못했습니다. ${e}`);
      onCancelConflict();
      return;
    }
    if (conflicts.length === 0) {
      await runTransfer("overwrite");
    }
  }

  async function onResolveConflict(e: CustomEvent<{ policy: ConflictPolicy }>) {
    conflicts = [];
    await runTransfer(e.detail.policy);
  }
  function onCancelConflict() {
    conflicts = [];
    pendingItems = [];
    pendingDirection = null;
  }

  async function runTransfer(policy: ConflictPolicy) {
    if (!pendingItems.length || !pendingDirection) return;
    progress = { id: "", phase: "packing", current_bytes: 0, total_bytes: 0,
                 files_done: 0, files_total: 0, current_file: "", error: null };
    try {
      const paths = pendingItems.map(item => item.path);
      if (pendingDirection === "upload") {
        await explorer.upload(paths, pendingTargetDir, policy);
      } else {
        await explorer.download(paths, pendingTargetDir, policy);
      }
    } catch (e: any) {
      progress = { id: "", phase: "error", current_bytes: 0, total_bytes: 0,
                   files_done: 0, files_total: 0, current_file: "", error: String(e) };
      addToast(`전송 실패 · ${e}`);
      setTimeout(() => (progress = null), 2000);
    } finally {
      pendingItems = [];
      pendingDirection = null;
    }
  }

  // ── File ops ──
  function deleteSelected() {
    closeContextMenu();
    const items = selectedItems();
    if (!items.length) return;
    pendingDelete = items;
  }
  async function confirmDelete() {
    const items = pendingDelete;
    pendingDelete = [];
    if (!items.length) return;
    try {
      await explorer.remove(items.map(item => item.path));
      addToast("삭제했습니다.", "success");
      await refresh();
    } catch (e: any) {
      addToast(`삭제 실패 · ${e}`);
    }
  }
  function cancelDelete() { pendingDelete = []; }
  function startRename(name: string) {
    closeContextMenu();
    renamingName = name;
    renameValue = name;
  }
  async function commitRename() {
    if (!renamingName || !renameValue || renameValue === renamingName) {
      renamingName = null;
      return;
    }
    try {
      await explorer.move(join(cwd, renamingName), join(cwd, renameValue));
      addToast("이름을 변경했습니다.", "success");
      renamingName = null;
      await refresh();
    } catch (e: any) {
      addToast(`이름 변경 실패 · ${e}`);
      renamingName = null;
    }
  }
  // window.prompt는 WebView2(Windows)에서 구현되지 않아 자체 모달 사용
  let showNewFolder = false;
  let newFolderName = "";

  function newFolder() {
    closeContextMenu();
    newFolderName = "";
    showNewFolder = true;
  }
  async function commitNewFolder() {
    const name = newFolderName.trim();
    showNewFolder = false;
    if (!name) return;
    try {
      await explorer.mkdir(join(cwd, name));
      await refresh();
    } catch (e: any) {
      addToast(`폴더를 만들지 못했습니다. ${e}`);
    }
  }

  // ── Settings (download path) ──
  function openSettings() {
    editingDownloadPath = downloadPath;
    showSettings = true;
  }
  async function pickDownloadFolder() {
    const result = await openDialog({ directory: true, defaultPath: editingDownloadPath || undefined });
    if (typeof result === "string") editingDownloadPath = result;
  }
  async function saveSettings() {
    try {
      await invoke("save_download_path", { path: editingDownloadPath });
      downloadPath = await invoke<string>("get_download_path");
      showSettings = false;
      addToast("다운로드 폴더를 저장했습니다.", "success");
    } catch (e: any) {
      addToast(`저장 실패 · ${e}`);
    }
  }
  async function resetSettings() {
    editingDownloadPath = "";
    await saveSettings();
  }

  function focusRename(input: HTMLInputElement) {
    input.focus();
    input.select();
  }

  function fmtSize(bytes: number, isDir: boolean): string {
    if (isDir) return "";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
    return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
  }
  function fmtDate(ts: number | null): string {
    if (!ts) return "";
    return new Date(ts * 1000).toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" });
  }
</script>

<svelte:window on:click={closeContextMenu} />

<Popup {show} title="원격 파일 탐색기" width="min(1024px, 92vw)" lightDismiss
  closePopup={() => {
    if (contextMenu) closeContextMenu();
    else { isDragOver = false; closeExplorer(); }
  }}>
  <button slot="tools" class="editor-icon" on:click={openSettings} title="다운로드 폴더" aria-label="다운로드 폴더"><Settings2 size={16}/></button>
  <div class="path">
    <button class="editor-icon" on:click={goUp} title="상위 폴더" aria-label="상위 폴더"><ArrowUp size={16}/></button>
    <input aria-label="원격 폴더 경로" bind:value={cwd}
      on:keydown={(e) => !e.isComposing && e.key === "Enter" && refresh()} spellcheck={false}/>
    <button class="editor-icon" on:click={refresh} title="새로고침" aria-label="새로고침"><RefreshCw size={15}/></button>
  </div>
  <div class="files" class:dragging={isDragOver}>
      {#if loading}
        <div class="p-4 text-muted-2" role="status">불러오는 중…</div>
      {:else if entries.length === 0}
        <div class="p-4 text-muted-2">빈 폴더입니다. 파일을 여기에 끌어다 놓으면 업로드합니다.</div>
      {:else}
        <table class="w-full text-xs">
          <thead class="surface-2 sticky top-0">
            <tr class="text-muted-2 text-left">
              <th class="px-3 py-1">이름</th>
              <th class="px-3 py-1 w-24">크기</th>
              <th class="px-3 py-1 w-36">수정한 날짜</th>
            </tr>
          </thead>
          <tbody>
            {#each entries as entry (entry.name)}
              <tr class="hover-surface cursor-pointer select-none"
                  class:row-selected={selected.has(entry.name)}
                  on:click={(e) => handleClick(e, entry.name)}
                  on:dblclick={() => enter(entry)}
                  on:contextmenu={(e) => handleContextMenu(e, entry.name)}>
                <td class="px-3 py-1 truncate">
                  <span class="entry-icon" class:folder={entry.is_dir}><svelte:component this={entry.is_dir ? Folder : File} size={15}/></span>
                  {#if renamingName === entry.name}
                    <input class="px-1 text-xs"
                           bind:value={renameValue}
                           on:blur={commitRename}
                           on:keydown={(e) => {
                             if (e.isComposing) return;
                             if (e.key === "Enter") commitRename();
                             if (e.key === "Escape") { e.preventDefault(); renamingName = null; }
                           }}
                           use:focusRename />
                  {:else}
                    {entry.name}
                  {/if}
                </td>
                <td class="px-3 py-1 text-muted-2">{fmtSize(entry.size, entry.is_dir)}</td>
                <td class="px-3 py-1 text-muted-2">{fmtDate(entry.modified)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </div>

  <div class="hints">
    <span>끌어서 업로드 · 우클릭으로 메뉴 열기 · 더블 클릭으로 폴더 열기</span>
    <span title={downloadPath}><Download size={13}/>{downloadPath || "기본 다운로드 폴더"}</span>
  </div>
  {#if contextMenu}
  {@const menuName = contextMenu.name}
  <div class="context-actions modal-surface" use:positionMenu={contextMenu}
       role="group" aria-label="파일 작업">
    <button class="btn-plain hover-surface" on:click={downloadSelected}>
      다운로드 ({selected.size})
    </button>
    <div class="border-t modal-divider"></div>
    <button class="btn-plain hover-surface" on:click={() => startRename(menuName)}>
      이름 변경
    </button>
    <button class="btn-plain hover-surface" on:click={newFolder}>
      새 폴더
    </button>
    <div class="border-t modal-divider"></div>
    <button class="btn-plain hover-surface text-danger" on:click={deleteSelected}>
      삭제
    </button>
  </div>
{/if}

</Popup>

<Popup show={showNewFolder} title="새 폴더" width="392px" closePopup={() => showNewFolder = false}>
  <label>폴더 이름
    <input class="w-full mt-1 px-2 py-1" data-initial-focus bind:value={newFolderName}
      on:keydown={(e) => !e.isComposing && e.key === "Enter" && newFolderName.trim() && commitNewFolder()}
      spellcheck={false}/>
  </label>
  <svelte:fragment slot="actions">
    <button on:click={() => showNewFolder = false}>취소</button>
    <button class="btn-primary" disabled={!newFolderName.trim()} on:click={commitNewFolder}>만들기</button>
  </svelte:fragment>
</Popup>

<Popup show={showSettings} title="다운로드 폴더" width="480px" closePopup={() => showSettings = false}>
  <p>내 PC에 파일을 저장할 폴더를 선택하세요.</p>
  <div class="path">
    <input data-initial-focus aria-label="저장 경로" bind:value={editingDownloadPath} placeholder="기본 다운로드 폴더" spellcheck={false}/>
    <button on:click={pickDownloadFolder}>폴더 선택</button>
  </div>
  <svelte:fragment slot="actions">
    <button class="mr-auto" on:click={resetSettings}>기본값으로 복원</button>
    <button on:click={() => showSettings = false}>취소</button>
    <button class="btn-primary" on:click={saveSettings}>저장</button>
  </svelte:fragment>
</Popup>

{#if conflicts.length > 0}
  <ConflictModal {conflicts} on:resolve={onResolveConflict} on:cancel={onCancelConflict} />
{/if}

{#if pendingDelete.length > 0}
  <ConfirmModal
    title="원격 파일 삭제"
    message={`선택한 항목 ${pendingDelete.length}개를 서버에서 삭제할까요?`}
    target={pendingDelete.map(i => i.path).join("\n")}
    confirmLabel="삭제"
    danger
    on:confirm={confirmDelete}
    on:cancel={cancelDelete}
  />
{/if}

<ProgressModal {progress} />

<style>
  .path, .hints, .hints span:last-child { display:flex; align-items:center; gap:6px; }
  .path input { min-width:0; flex:1; padding:4px 7px; font-family:var(--font-mono); }
  .files { height:clamp(120px, calc(80dvh - 150px), 680px); overflow:auto; border:1px solid var(--border-color); }
  .files.dragging { outline:2px solid var(--accent-color); }
  .entry-icon { display:inline-flex; margin-right:4px; vertical-align:middle; color:var(--file-icon); }
  .folder { color:var(--folder-icon); }
  .hints { justify-content:space-between; flex-wrap:wrap; font-size:12px; color:var(--muted-fg); }
  .hints span { overflow-wrap:anywhere; min-width:0; }
</style>
