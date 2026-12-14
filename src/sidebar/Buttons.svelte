<script lang="ts">
  // B47. Capability comes from the opened connection, independent of the executable.
  import { Power } from "lucide-svelte";
  import type { WorkspaceInfo } from "../types/generated";
  import RebootPopup from "./RebootPopup.svelte";
  import { session } from "../workspace/session";
  import { toolDefinitions, type ToolName } from "../workspace/toolTabs";
  export let site: WorkspaceInfo;
  let bReboot = false;
  const { tabs } = session();
  const { active } = tabs;
  const caps = site.capabilities;
  const sshHint = " · SSH 연결이 필요합니다";
  const unavailable = " · 이 연결에서는 사용할 수 없습니다";
  const tools: { name: ToolName; enabled: boolean; hint: string }[] = [
    { name: "terminal", enabled: caps.terminal, hint: sshHint },
    { name: "files", enabled: caps.file_explorer, hint: sshHint },
    { name: "plugins", enabled: caps.plugins, hint: unavailable },
  ];
</script>

<div class="tools" role="group" aria-label="서버 도구">
  {#each tools as { name, enabled, hint }}
    {@const tool = toolDefinitions[name]}
    <button class="activity-item" disabled={!enabled} on:click={() => tabs.select(name)}
      aria-pressed={$active === name} title={tool.label + (enabled ? "" : hint)} aria-label={tool.label}>
      <svelte:component this={tool.icon} size={17}/>
    </button>
  {/each}
  <button class="activity-item" disabled={!caps.server_restart} on:click={() => bReboot = true} title={"Hugo 재시작" + (caps.server_restart ? "" : unavailable)} aria-label="Hugo 재시작">
    <Power size={17}/>
  </button>
</div>

{#if caps.server_restart}
  <RebootPopup show={bReboot} closeReboot={() => bReboot = false} />
{/if}

<style>
  .tools { display:flex; flex-direction:column; }
  .tools::before {
    content:"";
    margin:5px 11px;
    border-top:1px solid var(--border-color);
  }
</style>
