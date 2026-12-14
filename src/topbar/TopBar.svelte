<script lang="ts">
  import { ExternalLink, ChevronRight, Pencil } from "lucide-svelte";
  import MarkdownIcon from "../resource/MarkdownIcon.svelte";
  import { relativeFilePath, fullFilePath, addToast, isEditingContent } from "../stores";
  import { open } from "@tauri-apps/plugin-shell";
  import TabBar from "./TabBar.svelte";
  import { relative } from "../workspace/api";
  import { session } from "../workspace/session";
  export let confirmClose: () => Promise<boolean>;
  const { site, tree, current, busy, tabs: { active: tool } } = session();
  const { hidden_dir: hiddenDir, section_index: index } = site.capabilities;

  // B48. During a tab switch neither the last document nor the homepage is the target.
  $: active = $current?.path === relative($relativeFilePath) ? $current : null;
  $: target = $relativeFilePath ? active?.page_url : site.site_url;
  $: fullFilePath.set((active?.hidden && hiddenDir ? "/" + hiddenDir : "") + $relativeFilePath);

  async function openPage() {
    if (!target) return;
    try {
      await open(target);
    } catch {
      addToast("사이트 주소를 열 수 없습니다.");
    }
  }

  async function toggleHidden() {
    if (!active || !tree.canChange()) return;
    const wasHidden = active.hidden;
    try {
      await tree.setHidden($relativeFilePath, wasHidden);
      await tree.refreshList();
      addToast(wasHidden ? "글 숨김을 해제했습니다." : "글을 숨겼습니다.", "success");
    } catch (error) {
      console.error("Failed to toggle hidden status:", error);
      addToast("숨김 상태를 변경하지 못했습니다. 파일을 다시 확인해 주세요.");
    }
  }
</script>

<div class="topbar-row">
  <div class="tabs-host"><TabBar {confirmClose} /></div>
  {#if !$tool}
  <div class="actions">
    <slot />
    {#if hiddenDir && active && (!index || !active.path.endsWith("/" + index))}
      <button
        on:click={toggleHidden}
        disabled={$busy}
        class="vis-btn"
        class:btn-visible={!active.hidden}
        class:btn-hidden={active.hidden}
      >
        {active.hidden ? "숨김 해제" : "숨기기"}
      </button>
    {/if}
    {#if site.site_url}
      <button class="vis-btn preview" title={target} aria-label="사이트 보기" disabled={!target} on:click={openPage}>
        <ExternalLink size={14}/><span>사이트 보기</span>
      </button>
    {/if}
  </div>
  {/if}
</div>

<!-- 브레드크럼: 파일이 열려 있을 때만 나오는 얇은 줄 -->
{#if !$tool && $fullFilePath}
  {@const crumbs = $fullFilePath.split("/").filter(Boolean)}
  <div class="crumbbar">
    <div class="crumb-path" title={$fullFilePath}>
      {#each crumbs as crumb, i}
        {#if i > 0}<ChevronRight size={13}/>{/if}
        {#if i === crumbs.length - 1}<MarkdownIcon />{/if}
        <span class="crumb">{crumb}</span>
      {/each}
    </div>
    {#if $isEditingContent}<span class="edit-badge"><Pencil size={12}/>편집 중</span>{/if}
  </div>
{/if}

<style>
  .topbar-row {
    display:flex;
    height:var(--tab-height);
    flex:none;
    background:var(--tab-strip);
    box-shadow:inset 0 -1px var(--border-color);
  }
  .tabs-host { flex:1; min-width:0; display:flex; }
  .actions { display:flex; align-items:center; gap:3px; padding:0 8px; flex:none; }
  .vis-btn {
    padding:3px 7px;
    font-size:12px;
    border-radius:3px;
    border:1px solid transparent;
    background:none;
    box-shadow:none;
  }
  .preview { display:flex; align-items:center; gap:5px; color:var(--reverse-secondary-color); }
  .preview:hover { background:var(--button-hover-bg-color); }
  .preview:disabled { opacity:.5; }
  .crumbbar {
    display:flex;
    align-items:center;
    flex:none;
    gap:10px;
    height:25px;
    padding:0 16px;
    font-size:12px;
    color:var(--muted-fg);
    background:var(--content-bg-color);
    box-shadow:0 2px 3px #0001;
    white-space:nowrap;
    user-select:none;
    z-index:1;
  }
  .crumb-path {
    display:flex;
    align-items:center;
    justify-content:safe flex-end;
    gap:4px;
    overflow:hidden;
    min-width:0;
  }
  .crumb-path :global(svg) { flex:none; }
  .crumb { flex:none; }
  .crumb:last-child { color:var(--reverse-secondary-color); }
  .edit-badge { flex:none; display:flex; gap:5px; align-items:center; margin-left:auto; font-size:11px; }
  @media(max-width:780px) {
    .preview span { display:none; }
    .actions { gap:1px; padding:0 4px; }
    .preview { padding:4px; }
  }

  .btn-visible {
    background-color: var(--btn-visible-bg);
    color: var(--btn-visible-text);
    border-color: var(--btn-visible-border);
  }
  .btn-visible:hover {
    background-color: var(--btn-visible-hover-bg);
  }
  .btn-hidden {
    background-color: var(--btn-hidden-bg);
    color: var(--btn-hidden-text);
    border-color: var(--btn-hidden-border);
  }
  .btn-hidden:hover {
    background-color: var(--btn-hidden-hover-bg);
  }
</style>
