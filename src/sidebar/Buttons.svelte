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
  const sshHint = site.remote ? "" : " · SSH 연결이 필요합니다";
  const hugoHint = site.hugo_tools ? "" : " · SSH로 등록한 Hugo 서버에서 사용할 수 있습니다";
</script>

<div class="tools" role="group" aria-label="서버 도구">
  <button class="activity-item" disabled={!site.remote} on:click={() => bTerminal = true} title={"터미널" + sshHint} aria-label="터미널">
    <SquareTerminal size={17}/>
  </button>
  <button class="activity-item" disabled={!site.remote} on:click={() => bExplorer = true} title={"원격 파일 탐색기" + sshHint} aria-label="원격 파일 탐색기">
    <FolderOpen size={17}/>
  </button>
  <button class="activity-item" disabled={!site.hugo_tools} on:click={() => bPlugin = true} title={"플러그인" + hugoHint} aria-label="플러그인">
    <Puzzle size={17}/>
  </button>
  <button class="activity-item" disabled={!site.hugo_tools} on:click={() => bReboot = true} title={"Hugo 재시작" + hugoHint} aria-label="Hugo 재시작">
    <Power size={17}/>
  </button>
</div>

{#if site.remote}
  <TerminalPopup show={bTerminal} closeTerminal={() => bTerminal = false} />
  <FileExplorerPopup show={bExplorer} closeExplorer={() => bExplorer = false} />
{/if}
{#if site.hugo_tools}
  <RebootPopup show={bReboot} closeReboot={() => bReboot = false} />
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
