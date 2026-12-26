<script lang="ts">
  // B180/B186. The settings and the sidebar use the same ordered rows.
  import { Plus, Trash2, ArrowUp, ArrowDown } from "lucide-svelte";
  import type { ExplorerSection } from "../types/generated";
  import { ROOT_VIEW } from "../workspace/explorerSections";
  export let rows: ExplorerSection[];
  export let directory: string;
  export let registered: boolean;
  export let disabled = false;
  // B187. The residual view is optional, never a physical "." path.
  let residual = registered ? undefined : rows.find(item => item.folder === ROOT_VIEW);
  let previous = residual;
  function toggleRoot() {
    if (residual) {
      previous = residual;
      rows = rows.filter(row => row !== residual);
      residual = undefined;
    } else {
      residual = previous ?? { folder: ROOT_VIEW, label: "기본 폴더" };
      rows = [...rows, residual];
    }
  }

  function move(index: number, by: number) {
    const next = rows.slice();
    next.splice(index + by, 0, ...next.splice(index, 1));
    rows = next;
  }
</script>

<section class="groups" aria-label="탐색기 섹션">
  <div class="heading">
    <strong>탐색기 섹션</strong>
    <button type="button" {disabled} on:click={() => rows = [...rows, {folder: "", label: ""}]}>
      <Plus size={14}/> 섹션 추가
    </button>
  </div>
  <p><code>{directory ? directory + "/" : "글 폴더"}</code> 기준입니다. 섹션을 바꿔도 파일 위치와 공개 주소는 그대로입니다.</p>
  {#if rows.length}
    <div class="row labels" aria-hidden="true"><span>폴더 경로</span><span>표시 이름</span></div>
  {/if}
  {#each rows as item, i}
    {@const root = item === residual}
    <div class="row">
      <div class="path">
        <input aria-label={"섹션 경로 " + (i+1)} placeholder="예) notes/rust" spellcheck={false}
          readonly={root} {disabled} title={root ? "별도 섹션으로 나누지 않은 글" : item.folder} bind:value={item.folder}
          on:change={e => item.folder = e.currentTarget.value.trim()} />
        {#if root}<span>기본 폴더</span>{/if}
      </div>
      <input aria-label={"섹션 이름 " + (i+1)} placeholder="표시 이름" {disabled} bind:value={item.label}
        on:change={e => item.label = e.currentTarget.value.trim()}/>
      <button type="button" disabled={disabled || i === 0} aria-label={"섹션 위로 " + (i+1)} title="위로" on:click={() => move(i,-1)}><ArrowUp size={14}/></button>
      <button type="button" disabled={disabled || i === rows.length-1} aria-label={"섹션 아래로 " + (i+1)} title="아래로" on:click={() => move(i,1)}><ArrowDown size={14}/></button>
      <button type="button" aria-label={"섹션 제거 " + (i+1)} disabled={disabled || root} title={root ? "기본 글 폴더" : "탐색기에서만 제거"} on:click={() => rows = rows.filter((_, n) => n !== i)}><Trash2 size={14}/></button>
    </div>
  {/each}
  {#if registered}
    <p>등록한 경로만 표시합니다. 하위 경로를 따로 등록하면 상위 섹션에서 빠집니다.</p>
  {:else}
    <label class="root-option">
      <input type="checkbox" {disabled} checked={!!residual} on:change={toggleRoot} />
      나머지 글을 기본 폴더에 표시
    </label>
  {/if}
</section>

<style>
  .groups { display:grid; gap:6px; border-block:1px solid var(--border-color); padding-block:10px; }
  .root-option { display:flex; gap:6px; align-items:center; font-size:12px; cursor:pointer; }
  .root-option input { width:14px; height:14px; margin:0; }
  .heading, button { display:flex; align-items:center; }
  .heading { justify-content:space-between; font-size:13px; }
  .row { display:grid; grid-template-columns:minmax(0,1.45fr) minmax(0,1fr) repeat(3,24px); gap:4px; }
  .labels { font-size:11px; color:var(--muted-fg); margin:3px 0 -3px; }
  p { font-size:12px; color:var(--muted-fg); line-height:1.5; }
  .row input { width:100%; min-width:0; font-size:12px; padding:5px; }
  .path { position:relative; min-width:0; }
  .path span { position:absolute; top:50%; transform:translateY(-50%); right:7px; font-size:11px; color:var(--muted-fg); pointer-events:none; }
  .row input:read-only { background:transparent; cursor:default; font-family:monospace; font-weight:bold; }
  code { color:var(--text-color, inherit); overflow-wrap:anywhere; font-weight:600; }
  button { height:26px; padding:0 4px; gap:4px; background:none; color:inherit; font-size:12px; justify-content:center; }
  button:disabled { opacity:.35; }
  button:not(:disabled):hover { background:var(--button-hover-bg-color); }
</style>
