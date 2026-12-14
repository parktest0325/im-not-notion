<script lang="ts">
  import Popup from "../component/Popup.svelte";
  import { session } from "../workspace/session";
  import { open } from "@tauri-apps/plugin-dialog";
  import { addToast } from "../stores";
  import type { DownloadItem } from "../types/setting";

  const { site, tools: { plugins } } = session();
  export let show: boolean;
  export let items: DownloadItem[] = [];
  export let onClose: () => void;

  let checkedArr: boolean[] = [];
  let isDownloading = false;
  let progress = { current: 0, total: 0 };

  $: if (show && items.length > 0) {
    checkedArr = items.map((_, i) => i === 0);
    isDownloading = false;
    progress = { current: 0, total: 0 };
  }

  $: selectedCount = checkedArr.filter(Boolean).length;

  // B57. Keep native paths for file operations and show a path usable in Explorer.
  function directory(item: DownloadItem): string {
    const folder = item.path.slice(0, -item.filename.length);
    return folder.replace(/^\\\\\?\\UNC\\/i, "\\\\").replace(/^\\\\\?\\(?=[a-z]:\\)/i, "");
  }

  function toggle(index: number) {
    checkedArr[index] = !checkedArr[index];
    checkedArr = [...checkedArr];
  }

  function toggleAll() {
    const allChecked = selectedCount === items.length;
    checkedArr = items.map(() => !allChecked);
  }

  async function downloadSelected() {
    const selected = items.filter((_, i) => checkedArr[i]);
    if (selected.length === 0) {
      addToast("다운로드할 파일을 선택하세요.");
      return;
    }

    const dir = await open({ directory: true, title: "다운로드 폴더 선택" });
    if (!dir) return;

    isDownloading = true;
    progress = { current: 0, total: selected.length };

    try {
      const batch: [string, string][] = selected.map(item => [
        item.path,
        `${dir}/${item.filename}`,
      ]);
      const results = await plugins.download(batch);

      let succeeded = 0;
      for (let i = 0; i < results.length; i++) {
        const result = results[i];
        if ("Err" in result) {
          addToast(selected[i].filename + " · " + result.Err);
        } else {
          succeeded++;
        }
        progress.current = i + 1;
        progress = progress;
      }

      if (succeeded > 0) {
        addToast(`파일 ${succeeded}개를 다운로드했습니다.`, "success");
      }
    } catch (error) {
      console.error("Batch download failed:", error);
      addToast("파일을 다운로드하지 못했습니다.");
    }

    isDownloading = false;
    onClose();
  }
</script>

<Popup {show} title="파일 다운로드" width="480px" closePopup={onClose} lightDismiss busy={isDownloading}>
  <button slot="tools" class="text-xs btn-plain hover-surface" disabled={isDownloading} on:click={toggleAll}>
    {selectedCount === items.length ? "전체 해제" : "전체 선택"}
  </button>
  {#if !site.remote && items.length}
    <p class="text-xs opacity-80" style="overflow-wrap:anywhere; user-select:text">
      저장 위치 · {directory(items[0])}
    </p>
  {/if}
  <div class="dl-list">
    {#each items as item, i}
      <label class="dl-item">
        <input type="checkbox" checked={checkedArr[i]} disabled={isDownloading} on:change={() => toggle(i)}/>
        <svg class="dl-icon" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M21 8v13H3V8"/><path d="M1 3h22v5H1z"/><path d="M10 12h4"/>
        </svg>
        <span class="dl-name">{item.filename}</span>
        <span class="dl-size">{item.size}</span>
      </label>
    {/each}
  </div>

  {#if isDownloading}
    <div class="dl-progress">
      <div class="dl-progress-bar" style="width: {(progress.current / progress.total) * 100}%"></div>
    </div>
    <p class="text-xs text-center opacity-60">{progress.current} / {progress.total}</p>
  {/if}

  <svelte:fragment slot="actions">
    <button on:click={onClose} disabled={isDownloading}>취소</button>
    <button class="btn-primary" on:click={downloadSelected} disabled={isDownloading || selectedCount === 0}>
      {isDownloading ? "다운로드 중…" : `다운로드 (${selectedCount})`}
    </button>
  </svelte:fragment>
</Popup>

<style>
  .dl-list {
    max-height: 50vh;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .dl-item {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem;
    border-radius: 0.375rem;
    cursor: pointer;
    font-size: 0.85rem;
    border: 1px solid var(--border-color);
    background-color: var(--sidebar-bg-color);
  }
  .dl-item:hover {
    background-color: var(--button-active-bg-color);
  }
  .dl-icon {
    flex-shrink: 0;
    opacity: 0.6;
  }
  .dl-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dl-size {
    font-size: 0.75rem;
    color:var(--muted-fg);
    flex-shrink: 0;
  }
  .dl-progress {
    height: 4px;
    border-radius: 2px;
    background-color: var(--border-color);
    overflow: hidden;
  }
  .dl-progress-bar {
    height: 100%;
    background-color: var(--accent-color);
    transition: width 0.3s;
  }
</style>
