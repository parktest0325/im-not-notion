<script lang="ts">
  import { ExternalLink, ChevronRight, Pencil, Eye, EyeOff, FileCog } from "lucide-svelte";
  import PostVisibility from "./PostVisibility.svelte";
  import MarkdownIcon from "../resource/MarkdownIcon.svelte";
  import { relativeFilePath, fullFilePath, addToast, isEditingContent } from "../stores";
  import { open } from "@tauri-apps/plugin-shell";
  import TabBar from "./TabBar.svelte";
  import { relative, describe } from "../workspace/api";
  import { session } from "../workspace/session";
  export let confirmClose: (path: string) => Promise<boolean>;
  export let focusDocument: () => void;
  export let saveMetadata: (change: (text: string) => string) => Promise<boolean>;
  const { site, tree, current, busy, tools, tabs: { active: tool } } = session();
  let bar: TabBar;

  // B173. A Vim command may only close the document it started in.
  export function closeDocument(path: string) {
    if (!$tool && path === $relativeFilePath) return bar.closeTab(path, true);
  }
  const { hidden_dir: hiddenDir, metadata_visibility: byField } = site.capabilities;

  // B48. During a tab switch neither the last document nor the homepage is the target.
  $: active = $current?.path === relative($relativeFilePath) ? $current : null;
  $: target = $relativeFilePath ? active?.page_url : site.site_url;
  $: fullFilePath.set((active?.hidden && hiddenDir ? "/" + hiddenDir : "") + $relativeFilePath);

  // B153. Show/copy the original address. Only the browser launch uses a
  // one-time redirect. Legacy servers can still open the original page.
  let opening = false;
  async function openPage() {
    if (!target || opening) return;
    opening = true;
    let address = target;
    try {
      if (site.profile === "innk" && site.capabilities.visitor_stats && site.site_url) {
        try {
          const page = new URL(address);
          if (page.origin !== new URL(site.site_url).origin || page.search || page.hash) throw Error();
          const ticket = await tools.prepareVisit(page.pathname);
          if (!/^[0-9a-f-]{36}$/.test(ticket)) throw Error();
          address = new URL("/_inn/open/" + ticket, page.origin).href;
        } catch {
          addToast("INN 방문 표시를 사용할 수 없어 일반 주소로 엽니다.");
        }
      }
      await open(address);
    } catch {
      addToast("사이트 주소를 열 수 없습니다.");
    } finally {
      opening = false;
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
      addToast(describe(error));
    }
  }
</script>

<div class="topbar-row">
  <div class="tabs-host"><TabBar bind:this={bar} {confirmClose} {focusDocument} /></div>
  {#if !$tool}
  <div class="actions">
    <slot />
    {#if (hiddenDir || byField) && active && !tree.isFolderFile(active.path)}
      {#if byField}
        {#key active.path}
          <PostVisibility doc={active} {saveMetadata} />
        {/key}
      {:else}
        <button class="editor-icon" on:click={toggleHidden} disabled={$busy}
          aria-label={active.hidden ? "숨김 해제" : "숨기기"} aria-pressed={active.hidden}>
          {#if active.hidden}<EyeOff size={16}/>{:else}<Eye size={16}/>{/if}
        </button>
      {/if}
    {/if}
    <slot name="protection" />
    {#if site.site_url}
      <button class="editor-icon" data-hint={target} aria-label="사이트 보기" aria-describedby="site-link-hint"
        disabled={!target || opening} on:click={openPage}>
        <ExternalLink size={16}/>
      </button>
      <span id="site-link-hint" hidden>{target}</span>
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
        {#if i === crumbs.length - 1}
          {#if tree.isFolderFile($relativeFilePath)}<FileCog size={14}/>{:else}<MarkdownIcon />{/if}
        {/if}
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
  .actions { position:relative; display:flex; align-items:center; gap:3px; padding:0 8px; flex:none; }
  .actions > :global(.editor-icon:not([aria-expanded=true]):is(:hover, :focus-visible))::after {
    content:attr(aria-label);
    position:absolute;
    right:8px;
    top:calc(100% + 3px);
    z-index:25;
    pointer-events:none;
    width:max-content;
    max-width:min(320px, 85vw);
    padding:4px 8px;
    background:var(--secondary-color);
    color:var(--reverse-primary-color);
    border:1px solid var(--border-color);
    border-radius:3px;
    box-shadow:0 2px 6px #0002;
    font:12px/1.5 var(--font-ui);
    text-align:left;
    white-space:normal;
    overflow-wrap:anywhere;
    animation:show-tip .12s .35s backwards;
  }
  .actions > :global(.editor-icon[data-hint]:not([aria-expanded=true]):is(:hover, :focus-visible))::after {
    content:attr(aria-label) " · " attr(data-hint);
  }
  .actions > :global(.editor-icon:focus-visible)::after { animation:none; }
  .actions > :global(.editor-icon[aria-pressed=true]:hover) {
    color:var(--accent-strong);
    background:var(--accent-tint);
  }
  .actions:has(> :global(.editor-icon:hover)) > :global(.editor-icon:focus-visible:not(:hover))::after { display:none; }
  @keyframes show-tip { from { opacity:0; } to { opacity:1; } }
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
    .actions { gap:1px; padding:0 4px; }
  }
</style>
