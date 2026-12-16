<script lang="ts">
  // B46/B50. Results are grouped by file; the badge counts matching source lines.
  import { ChevronRight, ChevronsDownUp, ChevronsUpDown, Lock } from "lucide-svelte";
  import MarkdownIcon from "../resource/MarkdownIcon.svelte";
  import type { ResultGroup } from "./searchResults";
  export let groups: ResultGroup[];
  export let active: string;
  export let open: (path: string, line: number) => void;

  $: total = groups.reduce((n, group) => n + group.lines.length, 0);
  $: collapse = groups.some(group => group.expanded);
  $: label = collapse ? "검색 결과 모두 접기" : "검색 결과 모두 펼치기";
  function toggleAll() {
    for (const group of groups) group.expanded = !collapse;
    groups = groups;
  }
</script>

<div class="summary">
  <span role="status">파일 {groups.length}개에서 {total}줄 일치</span>
  <button class="editor-icon" title={label} aria-label={label} on:click={toggleAll}>
    {#if collapse}<ChevronsDownUp size={15}/>{:else}<ChevronsUpDown size={15}/>{/if}
  </button>
</div>
<div class="search-results" role="group" aria-label="본문 검색 결과">
  {#each groups as file (file.path)}
    <button class="result-file" class:hidden-file={file.hidden} class:locked-file={file.protected} title={file.path}
      aria-expanded={file.expanded} on:click={() => file.expanded = !file.expanded}>
      <ChevronRight size={15} class="chevron"/>
      <MarkdownIcon />
      <span class="filename">{file.name}</span>
      {#if file.protected}<span class="protection"><Lock size={12}/>보호</span>{/if}
      {#if file.hidden}<span class="badge">숨김</span>{/if}
      {#if file.directory}<span class="dir">{file.directory}</span>{/if}
      <span class="badge">{file.lines.length}</span>
    </button>
    {#if file.expanded}
      {#each file.lines as line}
        <button class="result-line" class:active={active === `${file.path}:${line.number}`}
          title={line.text} aria-label={`${file.name} ${line.number}줄 ${line.text}`}
          on:click={() => open(file.path, line.number)}>
          <span class="number">{line.number}</span>
          <span class="excerpt">{#each line.pieces as piece, i}{#if i % 2}<mark>{piece}</mark>{:else}{piece}{/if}{/each}</span>
        </button>
      {/each}
    {/if}
  {/each}
</div>

<style>
  .summary {
    display:flex;
    align-items:center;
    justify-content:space-between;
    color:var(--muted-fg);
    padding:0 10px 4px 17px;
    font-size:12px;
  }
  .search-results { min-height:0; flex:1; overflow:auto; }
  .result-file, .result-line {
    display:flex;
    align-items:center;
    gap:5px;
    width:100%;
    height:23px;
    padding:0 12px 0 5px;
    font:13px var(--font-ui);
    color:var(--reverse-primary-color);
    text-align:left;
    border:0;
    border-radius:0;
    background:transparent;
  }
  .result-file:hover, .result-line:hover { background:var(--list-hover); }
  .result-file :global(svg) { flex:none; }
  .result-file[aria-expanded=true] :global(.chevron) { transform:rotate(90deg); }
  .hidden-file { color:var(--reverse-third-color); font-style:italic; }
  .dir, .filename, .excerpt {
    white-space:nowrap;
    text-overflow:ellipsis;
    overflow:hidden;
    min-width:0;
  }
  .filename { flex-shrink:1; max-width:76%; }
  .locked-file .filename, .protection { color:var(--protected-fg); }
  .protection { display:inline-flex; flex:none; gap:3px; align-items:center; font:11px var(--font-ui); }
  .dir { color:var(--muted-fg); font-size:11px; }
  .badge {
    flex:none;
    min-width:18px;
    text-align:center;
    border-radius:10px;
    padding:0 5px;
    margin-left:auto;
    font:11px/17px var(--font-ui);
    background:var(--border-color);
    color:var(--reverse-primary-color);
  }
  .result-line { padding-left:19px; gap:8px; }
  .result-line.active { background:var(--list-selected); color:var(--list-selected-text); }
  .number { min-width:15px; flex:none; text-align:right; color:var(--muted-fg); font:11px var(--font-mono); }
  .result-line.active .number { color:inherit; }
  mark { background:var(--search-match-bg); color:inherit; border-radius:2px; }
  .active mark { background:var(--search-match-current-bg); }
</style>
