<script lang="ts">
  import Popup from "../component/Popup.svelte";
  import type { PluginProgress } from "../types/generated";

  export let progress: PluginProgress | null;

  $: pct = progress && progress.total != null && progress.total > 0 && progress.current != null
    ? Math.min(100, (progress.current / progress.total) * 100)
    : null;
</script>

{#if progress}
  <Popup title={progress.plugin} width="424px" busy>
    {#if progress.phase}
      <p class="text-xs text-muted-2 mb-3">{progress.phase}</p>
    {/if}

    {#if progress.message}
      <p class="text-xs mb-3 whitespace-pre-line">{progress.message}</p>
    {/if}

    {#if pct != null}
      <div class="flex justify-between text-xs text-muted-2 mb-1">
        <span>{progress.current?.toFixed(0)} / {progress.total?.toFixed(0)}</span>
        <span>{Math.round(pct)}%</span>
      </div>
      <div class="h-1 surface-2 rounded overflow-hidden">
        <div class="h-full fill-info transition-all" style="width: {pct}%"></div>
      </div>
    {:else}
      <div class="h-1 surface-2 rounded overflow-hidden">
        <div class="h-full fill-info animate-pulse" style="width: 33%"></div>
      </div>
    {/if}
  </Popup>
{/if}
