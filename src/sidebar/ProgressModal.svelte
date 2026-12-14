<script lang="ts">
  import Popup from "../component/Popup.svelte";
  import type { TransferProgress } from "../types/explorer";

  export let progress: TransferProgress | null;

  $: pct = progress && progress.total_bytes > 0
    ? Math.min(100, (progress.current_bytes / progress.total_bytes) * 100)
    : 0;

  $: filePct = progress && progress.files_total > 0
    ? (progress.files_done / progress.files_total) * 100
    : 0;

  function phaseLabel(phase: string): string {
    switch (phase) {
      case "packing": return "압축 중";
      case "uploading": return "업로드 중";
      case "extracting": return "압축 푸는 중";
      case "downloading": return "다운로드 중";
      case "cleanup": return "정리 중";
      case "done": return "전송 완료";
      case "error": return "전송 실패";
      default: return phase;
    }
  }

  function fmtSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }
</script>

{#if progress}
  <Popup title={phaseLabel(progress.phase)} width="424px" busy>
    {#if progress.phase === "error"}
      <p class="text-danger text-xs mb-3">{progress.error ?? "전송 중 오류가 발생했습니다."}</p>
    {/if}

    <div class="mb-2">
      <div class="flex justify-between text-xs text-muted-2 mb-1">
        <span class="truncate flex-1 mr-2">{progress.current_file || ""}</span>
        <span>{Math.round(pct)}%</span>
      </div>
      <div class="h-1 surface-2 rounded overflow-hidden">
        <div class="h-full fill-info transition-all" style="width: {pct}%"></div>
      </div>
      {#if progress.total_bytes > 0}
        <div class="text-xs text-muted-2 mt-1">
          {fmtSize(progress.current_bytes)} / {fmtSize(progress.total_bytes)}
        </div>
      {/if}
    </div>

    {#if progress.files_total > 0}
      <div class="text-xs text-muted-2">
        파일 {progress.files_done} / {progress.files_total}
      </div>
      <div class="h-1 surface-2 rounded overflow-hidden mt-1">
        <div class="h-full fill-success transition-all" style="width: {filePct}%"></div>
      </div>
    {/if}
  </Popup>
{/if}
