<script lang="ts">
  // B67. Keep inactive panes mounted, including the single PTY and the current folder.
  import { session } from "./session";
  import TerminalPane from "../sidebar/TerminalPane.svelte";
  import FileExplorerPane from "../sidebar/FileExplorerPane.svelte";
  import PluginPanel from "../sidebar/PluginPanel.svelte";

  const { site, tabs } = session();
  const { active, opened } = tabs;
</script>

{#if site.capabilities.terminal && $opened.includes("terminal")}
  <div role="tabpanel" aria-label="터미널" hidden={$active !== "terminal"}>
    <TerminalPane active={$active === "terminal"} closeTerminal={() => tabs.close("terminal")}/>
  </div>
{/if}
{#if site.capabilities.file_explorer && $opened.includes("files")}
  <div role="tabpanel" aria-label="원격 파일 탐색기" hidden={$active !== "files"}>
    <FileExplorerPane active={$active === "files"}/>
  </div>
{/if}
{#if site.capabilities.community && $opened.includes("community")}
  <div role="tabpanel" aria-label="댓글·방명록" hidden={$active !== "community"}>
    {#await import("../community/CommunityPanel.svelte") then panel}
      <svelte:component this={panel.default}/>
    {/await}
  </div>
{/if}
{#if site.capabilities.visitor_stats && $opened.includes("visits")}
  <div role="tabpanel" aria-label="방문 통계" hidden={$active !== "visits"}>
    {#await import("../visits/VisitorPanel.svelte") then panel}
      <svelte:component this={panel.default}/>
    {/await}
  </div>
{/if}
{#if site.capabilities.notifications && $opened.includes("notifications")}
  <div role="tabpanel" aria-label="알림 설정" hidden={$active !== "notifications"}>
    {#await import("../notifications/NotificationPanel.svelte") then panel}
      <svelte:component this={panel.default}/>
    {/await}
  </div>
{/if}
{#if site.capabilities.plugins}
  <!-- Keyboard shortcuts and outstanding plugin prompts outlive the visible list. -->
  <PluginPanel show={$opened.includes("plugins")} active={$active === "plugins"}/>
{/if}

<style>
  div { min-height:0; min-width:0; flex:1; overflow:hidden; }
  div:not([hidden]) { display:flex; flex-direction:column; }
</style>
