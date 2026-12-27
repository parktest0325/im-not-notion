<script lang="ts">
  // B49, B50. Connection, save state and caret position belong to the active session.
  import { Smile, Check, Circle, ChevronsLeftRight, FileCode2, Settings, Unplug, WrapText } from "lucide-svelte";
  import { applyVimSettings, vimApplying, vimDialog, vimEnabled, vimMode, vimReading, vimSettings } from "../content/vimSettings";
  import { addToast, isConnected, activeServerName, isEditingContent, lastSavedAt } from "../stores";

  import { selection } from "../sidebar/treeSelection";
  import { autoSaveSeconds, saveOnExit } from "../content/autoSave";
  import AutoSaveSettings from "../content/AutoSaveSettings.svelte";
  let changeInterval = false;
  import { resolvedMap } from "../shortcut";
  export let openPalette: () => void;
  $: shortcut = [...$resolvedMap].find(([key, id]) => id === "characters"
    && !key.startsWith(/Mac/.test(navigator.platform) ? "Ctrl+" : "Meta+"))?.[0];

  import type { WorkspaceInfo } from "../types/generated";

  export let site: WorkspaceInfo | undefined;
  export let root: string | undefined;
  export let hasDocument: boolean;
  export let dirty: boolean;
  export let manualSave = false;
  export let hasCode: boolean;
  export let codeWrap: boolean;
  export let cursor: { line: number; column: number } | null;

  // B179. The switch is global. The mode belongs to the active article only.
  $: mode = $vimEnabled && hasDocument && cursor ? ($isEditingContent ? $vimMode : $vimReading.mode) : "";
  $: feedback = $vimEnabled && !$isEditingContent ? $vimReading.detail : "";
  $: saved = dirty ? (manualSave ? "변경 사항 있음 · 수동 저장" : "변경 사항 있음") : "저장됨";
  $: stamp = !dirty && $lastSavedAt ? fmtTime($lastSavedAt) : "";
  $: saveStatus = feedback || (stamp ? saved + " · " + stamp : saved);
  async function toggleVim() {
    try {
      await applyVimSettings({ ...$vimSettings, enabled: !$vimEnabled });
    } catch {
      addToast("편집 모드를 바꿀 수 없습니다. 이전 설정을 유지합니다.");
    }
  }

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
  <!-- B179. Mouse activation leaves the keyboard in the document. The
       switch and settings remain separately reachable with Tab. -->
  <div class="vim-controls" class:enabled={$vimEnabled}>
    <button type="button" class="wrap vim-switch" role="switch" aria-label="Vim 모드 전환"
      aria-checked={$vimEnabled} aria-busy={$vimApplying} aria-disabled={$vimApplying}
      aria-describedby={mode ? "vim-state" : undefined}
      title={$vimEnabled ? "Vim 모드 끄기" : "Vim 모드 켜기"}
      on:mousedown|preventDefault on:click={toggleVim}>
      <span class="vim-label">
        <span class="track" aria-hidden="true"></span>
        {$vimEnabled ? "VIM" : "일반 모드"}
      </span>
      <span id="vim-state" aria-live="polite">{mode}</span>
    </button>
    <button type="button" class="wrap vim-settings" aria-label="Vim 모드 설정" aria-haspopup="dialog"
      title="Vim 모드 설정 · 단축키 우선순위" disabled={$vimApplying}
      on:mousedown|preventDefault on:click={() => $vimDialog = true}>
      <Settings size={13} aria-hidden="true"/>
    </button>
  </div>
  {#if $selection?.size}
    <span class="item selected" role="status"><span>{$selection.size}개 항목 선택됨</span></span>
  {/if}
  {#if hasDocument}
    <!-- B195. Keep the existing compact save indicator and Vim feedback. -->
    <button type="button" class="item saved wrap" class:feedback={!!feedback} aria-live="polite"
      aria-label={saveStatus + " · 자동저장 설정"} aria-haspopup="dialog"
      title={saveStatus + (manualSave ? " · 수동 저장 전용" : "") + " · 자동저장 설정 (" + $autoSaveSeconds + "초)"
        + (!manualSave && $saveOnExit ? " · 닫을 때 자동 저장" : "")}
      on:mousedown|preventDefault on:click={() => changeInterval = true}>
      {#if feedback}
        <span class="read-feedback">{feedback}</span>
      {:else}
        {#if dirty}<Circle size={10} fill="currentColor"/>{:else}<Check size={14}/>{/if}
        <span class="save-label">{saved}</span>
        {#if stamp}<span class="stamp">{stamp}</span>{/if}
      {/if}
    </button>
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

{#if changeInterval}
  <AutoSaveSettings {manualSave} close={() => changeInterval = false} />
{/if}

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
  .connection { flex:0 1 auto; min-width:33px; border-right:1px solid var(--border-color); }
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
  .vim-controls {
    display:flex; height:100%; margin-right:auto; flex:none; white-space:nowrap;
    border-right:1px solid var(--border-color);
  }
  .vim-switch { padding:0; font:12px var(--font-ui); }
  .vim-label, #vim-state {
    display:inline-flex; height:100%; align-items:center; justify-content:center; gap:6px; padding:0 8px;
  }
  #vim-state:empty { display:none; }
  #vim-state { min-width:8ch; font:600 12px var(--font-mono); letter-spacing:.3px; }
  .vim-switch[aria-checked=true], .enabled .vim-settings { color:var(--accent-strong); background:var(--accent-tint); }
  .enabled .vim-label {
    font:700 12px var(--font-mono); letter-spacing:.8px;
    color:var(--btn-confirm-text); background:var(--btn-confirm-bg);
  }
  .enabled .vim-switch:hover .vim-label { background:var(--btn-confirm-hover-bg); }
  .enabled .vim-switch:hover #vim-state, .enabled .vim-settings:hover { box-shadow:inset 0 -2px var(--accent-color); }
  .vim-switch[aria-busy=true] { cursor:progress; }
  .vim-settings { color:var(--muted-fg); }
  .track {
    width:22px; height:12px; box-sizing:border-box; border:1px solid currentColor; border-radius:8px;
    display:flex; align-items:center; padding:0 1px;
  }
  .track::before { content:""; width:8px; height:8px; background:currentColor; border-radius:50%; }
  .enabled .track::before { transform:translateX(10px); }
  @media (prefers-reduced-motion:no-preference) { .track::before { transition:transform 120ms; } }
  .feedback, .selected { flex:0 1 auto; min-width:0; }
  .read-feedback, .selected span { overflow:hidden; text-overflow:ellipsis; }
  .saved { font:inherit; }
  .saved :global(svg) { flex:none; }
  .wrap[aria-pressed=true] { color:var(--accent-strong); background:var(--accent-tint); }
  .wrap:focus-visible { outline:1px solid currentColor; outline-offset:-2px; }
  @media (max-width:800px) { .stamp, .encoding { display:none; } }
  @media (max-width:680px) { .language { display:none; } }
  @media (max-width:550px) {
    .connection, .item, .wrap:not(.vim-switch), .vim-label, #vim-state { padding-inline:5px; }
    .save-label { display:none; }
    .saved:not(.feedback) { justify-content:center; width:24px; }
  }
  @media (max-width:440px) { .transport { display:none; } }
  @media (max-width:380px) {
    .statusbar { padding-right:0; }
    .connection { min-width:24px; gap:3px; }
    .connection, .item, .wrap:not(.vim-switch), .vim-label, #vim-state { padding-inline:3px; }
    .position, #vim-state { font-size:11px; letter-spacing:0; }
  }
</style>
