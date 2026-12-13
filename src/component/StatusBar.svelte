<script lang="ts">
  // B49, B50. Connection, save state and caret position belong to the active session.
  import { Check, Circle, ChevronsLeftRight, FileCode2, Unplug, WrapText } from "lucide-svelte";
  import { isConnected, activeServerName, lastSavedAt } from "../stores";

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
  {#if hasDocument}
    <span class="item saved" role="status">
      {#if dirty}
        <Circle size={10} fill="currentColor"/>변경 사항 있음
      {:else}
        <Check size={14}/><span>저장됨</span>
        {#if $lastSavedAt}<span class="stamp">{fmtTime($lastSavedAt)}</span>{/if}
      {/if}
    </span>
    {#if cursor}<span class="item position">줄 {cursor.line}, 열 {cursor.column}</span>{/if}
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
    color:#fff;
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
  .connection { flex:0 1 auto; min-width:0; margin-right:auto; background:var(--status-off); }
  .connection.online { background:var(--status-on); }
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
  .wrap:hover { background:#ffffff24; }
  .wrap[aria-pressed=true] { background:#0003; }
  .wrap:focus-visible { outline-color:currentColor; }
  @media (max-width:640px) { .stamp, .encoding { display:none; } }
  @media (max-width:470px) { .language { display:none; } }
</style>
