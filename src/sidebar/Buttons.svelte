<script lang="ts">
  // B47. Capability comes from the opened connection, independent of the executable.
  import { SquareTerminal, FolderOpen, Puzzle, Power } from "lucide-svelte";
  import type { WorkspaceInfo } from "../types/generated";
  import RebootPopup from "./RebootPopup.svelte";
  import TerminalPopup from "./TerminalPopup.svelte";
  import PluginPanel from "./PluginPanel.svelte";
  import FileExplorerPopup from "./FileExplorerPopup.svelte";
  export let site: WorkspaceInfo;
  let bReboot = false;
  let bTerminal = false;
  let bPlugin = false;
  let bExplorer = false;
  const caps = site.capabilities;
  const sshHint = " · SSH 연결이 필요합니다";
  const unavailable = " · 이 연결에서는 사용할 수 없습니다";
</script>

<div class="tools" role="group" aria-label="서버 도구">
  <button class="activity-item" disabled={!caps.terminal} on:click={() => bTerminal = true} title={"터미널" + (caps.terminal ? "" : sshHint)} aria-label="터미널">
    <SquareTerminal size={17}/>
  </button>
  <button class="activity-item" disabled={!caps.file_explorer} on:click={() => bExplorer = true} title={"원격 파일 탐색기" + (caps.file_explorer ? "" : sshHint)} aria-label="원격 파일 탐색기">
    <FolderOpen size={17}/>
  </button>
  <button class="activity-item" disabled={!caps.plugins} on:click={() => bPlugin = true} title={"플러그인" + (caps.plugins ? "" : unavailable)} aria-label="플러그인">
    <Puzzle size={17}/>
  </button>
  <button class="activity-item" disabled={!caps.server_restart} on:click={() => bReboot = true} title={"Hugo 재시작" + (caps.server_restart ? "" : unavailable)} aria-label="Hugo 재시작">
    <Power size={17}/>
  </button>
</div>

{#if caps.terminal}
  <TerminalPopup show={bTerminal} closeTerminal={() => bTerminal = false} />
{/if}
{#if caps.file_explorer}
  <FileExplorerPopup show={bExplorer} closeExplorer={() => bExplorer = false} />
{/if}
{#if caps.server_restart}
  <RebootPopup show={bReboot} closeReboot={() => bReboot = false} />
{/if}
{#if caps.plugins}
  <PluginPanel show={bPlugin} closePlugin={() => bPlugin = false} />
{/if}

<style>
  .tools { display:flex; flex-direction:column; }
  .tools::before {
    content:"";
    margin:5px 11px;
    border-top:1px solid #ffffff24;
  }
</style>
