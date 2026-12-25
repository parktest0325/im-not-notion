<script lang="ts">
  // B49, B50. Connection, save state and caret position belong to the active session.
  import { Smile, Check, Circle, ChevronsLeftRight, FileCode2, Keyboard, Unplug, WrapText } from "lucide-svelte";
  import { vimDialog, vimEnabled, vimMode, vimReading } from "../content/vimSettings";
  import { isConnected, activeServerName, isEditingContent, lastSavedAt } from "../stores";

  import { selection } from "../sidebar/treeSelection";
  import { resolvedMap } from "../shortcut";
  export let openPalette: () => void;
  $: shortcut = [...$resolvedMap].find(([key, id]) => id === "characters"
    && !key.startsWith(/Mac/.test(navigator.platform) ? "Ctrl+" : "Meta+"))?.[0];

  import type { WorkspaceInfo } from "../types/generated";

  export let site: WorkspaceInfo | undefined;
  export let root: string | undefined;
  export let hasDocument: boolean;
  export let dirty: boolean;
  export let hasCode: boolean;
  export let codeWrap: boolean;
  export let cursor: { line: number; column: number } | null;

  function fmtTime(d: Date): string {
    return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }
</script>

<footer class="statusbar">
  <span class="connection" class:online={$isConnected} title={$activeServerName}>
    {#if $isConnected}<ChevronsLeftRight size={15}/>{:else}<Unplug size={14}/>{/if}
    <span>{$activeServerName || ($isConnected ? "연결됨" : "연결 안 됨")}</span>
  </span>
  {#if site?.remote && $isConnected}
    <!-- B53. Show the negotiated mode, including an SFTP fallback. -->
    <span class="item transport" title={site.agent
      ? (root?.trim().replace(/\/+$/, "") ?? "") + "/inn-agent · 변경분 저장 및 검색"
      : "SFTP로 전체 파일을 저장합니다. 연결 관리의 사이트 탭에서 inn-agent 설정을 확인하세요."}>
      {site.agent ? "inn-agent" : "SFTP"}
    </span>
  {/if}
  {#if $selection?.size}
    <span class="item" role="status">{$selection.size}개 항목 선택됨</span>
  {/if}
  <!-- B173. Keep the opt-in switch available before opening a document. -->
  <button class="wrap vim" class:enabled={$vimEnabled} aria-label="Vim 모드 설정" aria-haspopup="dialog"
    title={"Vim 모드 설정 · " + ($vimEnabled ? "사용 중" : "꺼짐")}
    on:mousedown|preventDefault on:click={() => $vimDialog = true}>
    <Keyboard size={15}/>
    <span>{hasDocument && cursor && $vimEnabled ? ($isEditingContent ? $vimMode : $vimReading.mode) : "Vim"}</span>
  </button>
  {#if hasDocument}
    <span class="item saved" role="status">
      {#if $vimEnabled && !$isEditingContent && $vimReading.detail}
        <span class="read-feedback">{$vimReading.detail}</span>
      {:else if dirty}
        <Circle size={10} fill="currentColor"/>변경 사항 있음
      {:else}
        <Check size={14}/><span>저장됨</span>
        {#if $lastSavedAt}<span class="stamp">{fmtTime($lastSavedAt)}</span>{/if}
      {/if}
    </span>
    {#if cursor}
      <span class="item position">줄 {cursor.line}, 열 {cursor.column}</span>
    {/if}
    {#if cursor && $isEditingContent}
      <!-- B60. No permanent controls in the document header. -->
      <button class="wrap" aria-label="이모지와 특수문자" aria-haspopup="dialog"
        title={"이모지와 특수문자" + (shortcut ? " (" + shortcut + ")" : "")}
        on:mousedown|preventDefault on:click={openPalette}><Smile size={15}/></button>
    {/if}
    {#if hasCode}
      <button class="wrap" aria-label="코드 줄 바꿈" aria-pressed={codeWrap}
        title={codeWrap ? "코드 줄 바꿈 해제" : "코드 줄 바꿈"} on:click={() => codeWrap = !codeWrap}>
        <WrapText size={15}/>
      </button>
    {/if}
    <span class="item encoding">UTF-8</span>
    <span class="item language"><FileCode2 size={14}/>Markdown</span>
  {/if}
</footer>

<style>
  .statusbar {
    display:flex;
    align-items:center;
    height:23px;
    flex:none;
    font-size:12px;
    background:var(--status-bg);
    padding-right:6px;
    color:var(--reverse-secondary-color);
    border-top:1px solid var(--border-color);
    user-select:none;
    overflow:hidden;
  }
  .connection, .item {
    display:inline-flex;
    gap:5px;
    align-items:center;
    height:100%;
    padding:0 9px;
    white-space:nowrap;
    flex:none;
  }
  .connection { flex:0 1 auto; min-width:0; margin-right:auto; border-right:1px solid var(--border-color); }
  .connection :global(svg) { color:var(--error-color); }
  .connection.online :global(svg) { color:var(--success-color); }
  .connection span { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  .connection :global(svg) { flex:none; }
  .position { font-variant-numeric:tabular-nums; }
  .wrap {
    display:flex;
    align-items:center;
    flex:none;
    height:100%;
    padding:0 7px;
    color:inherit;
    background:none;
    border:0;
    border-radius:0;
  }
  .wrap:hover { background:var(--button-hover-bg-color); }
  .vim { gap:5px; font:12px var(--font-mono); }
  .vim.enabled { background:var(--accent-tint); color:var(--accent-strong); font-weight:600; }
  .vim.enabled:hover { box-shadow:inset 0 -2px var(--accent-color); }
  .wrap[aria-pressed=true] { color:var(--accent-strong); background:var(--accent-tint); }
  .wrap:focus-visible { outline-color:currentColor; }
  @media (max-width:690px) { .stamp, .encoding { display:none; } }
  @media (max-width:560px) { .language, .vim :global(svg) { display:none; } }
</style>
