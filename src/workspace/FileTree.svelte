<script lang="ts">
  import { onMount } from "svelte";
  import { ChevronDown, ChevronRight, FileText, Folder, FolderOpen } from "lucide-svelte";
  import type { WorkspaceEntry } from "../types/generated";
  import { describe, type WorkspaceApi } from "./api";

  export let api: WorkspaceApi;
  export let selected: string;
  export let disabled: boolean;
  export let openFile: (path: string) => void;
  export let directory = "";
  export let level = 0;
  export let expanded: Set<string>;
  let entries: WorkspaceEntry[] | undefined;
  let error = "";

  function toggle(path: string) {
    if (expanded.has(path)) expanded.delete(path);
    else expanded.add(path);
    expanded = expanded;
  }

  onMount(() => {
    api.list(directory).then(result => { entries = result; })
      .catch(e => { error = describe(e); });
  });
</script>

{#if error}
  <p role="alert">{error}</p>
{:else if entries === undefined}
  <p>불러오는 중…</p>
{:else if !entries.length}
  <p>{directory ? "빈 폴더" : "아직 글이 없습니다."}</p>
{:else}
  <ul>
    {#each entries as entry (entry.path)}
      {@const opened = expanded.has(entry.path)}
      <li>
        <button title={entry.path} {disabled} class:selected={entry.path === selected}
          aria-current={entry.path === selected ? "page" : undefined}
          aria-expanded={entry.directory ? opened : undefined}
          style:padding-left={8 + level * 15 + (entry.directory ? 0 : 19) + "px"}
          on:click={() => entry.directory ? toggle(entry.path) : openFile(entry.path)}>
          {#if entry.directory}
            {#if opened}<ChevronDown size={13}/><FolderOpen size={15}/>
            {:else}<ChevronRight size={13}/><Folder size={15}/>{/if}
          {:else}<FileText size={15}/>{/if}
          <span>{entry.name}</span>
        </button>
        {#if entry.directory && opened}
          <svelte:self {api} {selected} {disabled} {openFile} directory={entry.path} level={level+1} bind:expanded />
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  button { display:flex; width:100%; align-items:center; gap:6px; padding:7px 8px; text-align:left; border:0; background:none; font-size:13px; line-height:19px; }
  button:hover { background:var(--button-hover-bg-color); }
  button.selected { color:var(--accent-strong); font-weight:650; background:var(--accent-tint); }
  button :global(svg) { flex-shrink:0; }
  span { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  p { padding:8px 12px; font-size:12px; overflow-wrap:anywhere; }
  [role=alert] { color:var(--error-color); }
</style>
