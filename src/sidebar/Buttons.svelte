<script lang="ts">
  // B47. Capability comes from the opened connection, independent of the executable.
  import { Power } from "lucide-svelte";
  import { WorkspaceProfile, type WorkspaceInfo } from "../types/generated";
  import RebootPopup from "./RebootPopup.svelte";
  import { session } from "../workspace/session";
  import { toolDefinitions, type ToolName } from "../workspace/toolTabs";
  export let site: WorkspaceInfo;
  let bReboot = false;
  const { tabs } = session();
  const { active, opened } = tabs;
  const caps = site.capabilities;
  const engine = site.profile === WorkspaceProfile.Innk ? "innk" : site.profile === WorkspaceProfile.Hugo ? "Hugo" : "서버";
  const restartLabel = engine + " 재시작";
  const sshHint = " · SSH 연결이 필요합니다";
  const unavailable = " · 이 연결에서는 사용할 수 없습니다";
  const tools: { name: ToolName; enabled: boolean; hint: string }[] = [
    { name: "terminal", enabled: caps.terminal, hint: sshHint },
    { name: "files", enabled: caps.file_explorer, hint: sshHint },
    { name: "plugins", enabled: caps.plugins, hint: unavailable },
  ];
  // B74. The opened engine determines whether this tool exists.
  if (caps.community) tools.push({ name: "community", enabled: true, hint: "" });
  if (caps.visitor_stats) tools.push({ name: "visits", enabled: true, hint: "" });
  if (caps.notifications) tools.push({ name: "notifications", enabled: true, hint: "" });
</script>

<div class="tools" role="group" aria-label="서버 도구">
  {#each tools as { name, enabled, hint }}
    {@const tool = toolDefinitions[name]}
    <!-- B78. Only the current tool is pressed. Keep a marker for every other open tab. -->
    {@const inBackground = $opened.includes(name) && $active !== name}
    <button class="activity-item" class:background-tab={inBackground} disabled={!enabled}
      on:click={() => tabs.select(name)} aria-pressed={$active === name} aria-label={tool.label}
      title={tool.label + (inBackground ? " · 열려 있음" : enabled ? "" : hint)}>
      <svelte:component this={tool.icon} size={17}/>
    </button>
  {/each}
  <button class="activity-item" disabled={!caps.server_restart} on:click={() => bReboot = true} title={restartLabel + (caps.server_restart ? "" : unavailable)} aria-label={restartLabel}>
    <Power size={17}/>
  </button>
</div>

{#if caps.server_restart}
  <RebootPopup {engine} show={bReboot} closeReboot={() => bReboot = false} />
{/if}

<style>
  .tools { display:flex; flex-direction:column; }
  .tools::before {
    content:"";
    margin:5px 11px;
    border-top:1px solid var(--border-color);
  }
</style>
