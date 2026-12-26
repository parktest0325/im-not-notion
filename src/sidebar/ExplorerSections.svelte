<script lang="ts">
  // B180. The same editor is used for local folders and SSH site preferences.
  import { Plus, Trash2, ArrowUp, ArrowDown } from "lucide-svelte";
  import type { ExplorerSection } from "../types/generated";
  export let sections: ExplorerSection[] | undefined;
  // The host can replace the entire connection while this panel is mounted.
  $: rows = sections ?? [];

  function move(index: number, by: number) {
    const next = rows.slice();
    next.splice(index + by, 0, ...next.splice(index, 1));
    sections = next;
  }
</script>

<section class="groups" aria-label="탐색기 섹션">
  <div class="heading">
    <strong>탐색기 섹션</strong>
    <button type="button" on:click={() => sections = [...rows, {folder: "", label: ""}]}>
      <Plus size={14}/> 섹션 추가
    </button>
  </div>
  <p>글 폴더 안의 경로를 별도 섹션으로 표시합니다. 파일 위치와 사이트 메뉴, 주소는 그대로 유지됩니다.</p>
  {#if rows.length}
    <div class="row labels" aria-hidden="true"><span>폴더 경로</span><span>표시 이름</span></div>
  {/if}
  {#each rows as item, i}
    <div class="row">
      <input aria-label={"섹션 경로 " + (i+1)} placeholder="archive 또는 notes/rust" bind:value={item.folder}
        on:change={e => item.folder = e.currentTarget.value.trim()} />
      <input aria-label={"섹션 이름 " + (i+1)} placeholder="아카이브" bind:value={item.label}
        on:change={e => item.label = e.currentTarget.value.trim()}/>
      <button type="button" disabled={i === 0} aria-label={"섹션 위로 " + (i+1)} title="위로" on:click={() => move(i,-1)}><ArrowUp size={14}/></button>
      <button type="button" disabled={i === rows.length-1} aria-label={"섹션 아래로 " + (i+1)} title="아래로" on:click={() => move(i,1)}><ArrowDown size={14}/></button>
      <button type="button" aria-label={"섹션 제거 " + (i+1)} title="탐색기에서만 제거" on:click={() => sections = rows.filter((_, n) => n !== i)}><Trash2 size={14}/></button>
    </div>
  {/each}
</section>

<style>
  .groups { display:grid; gap:6px; border-block:1px solid var(--border-color); padding-block:10px; }
  .heading, button { display:flex; align-items:center; }
  .heading { justify-content:space-between; font-size:13px; }
  .row { display:grid; grid-template-columns:minmax(0,1.45fr) minmax(0,1fr) repeat(3,24px); gap:4px; }
  .labels { font-size:11px; color:var(--muted-fg); margin:3px 0 -3px; }
  p { font-size:12px; color:var(--muted-fg); line-height:1.5; }
  .row input { width:100%; min-width:0; font-size:12px; padding:5px; }
  button { height:26px; padding:0 4px; gap:4px; background:none; color:inherit; font-size:12px; justify-content:center; }
  button:disabled { opacity:.35; }
  button:not(:disabled):hover { background:var(--button-hover-bg-color); }
</style>
