<script lang="ts">
  // CMS-12, B45. The editor frame stays visible during startup and failed connections.
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import App from "../App.svelte";
  import SettingsPopup from "../sidebar/SettingsPopup.svelte";
  import { loadVim, vimDialog, vimEnabled } from "../content/vimSettings";
  import VimSettings from "../content/VimSettings.svelte";
  import { syncAutoSave } from "../content/autoSave";
  import { addToast } from "../stores";
  import type { OpenedWorkspace, SavedSite } from "../types/generated";
  import { describe } from "./api";
  import { chooseConnection, type ConnectionAction } from "./connections";

  let entries: SavedSite[] = [];
  let selected: SavedSite | undefined;
  let opened: OpenedWorkspace | null = null;
  let settings: "add" | "manage" | null = null;
  let busy = true;
  let error = "";
  let returnTo = "";
  let recoverId = "";

  async function connect(id?: string) {
    busy = true;
    error = "";
    selected = undefined;
    try {
      entries = await invoke<SavedSite[]>("workspace_sites");
      const entry = chooseConnection(entries, id);
      if (!entry) return;
      selected = entry;
      // B89. Show the existing connection form before any SSH attempt.
      if (entry.password_required) {
        returnTo = "";
        recoverId = entry.id;
        error = "연결하려면 SSH 비밀번호를 다시 입력하세요.";
        settings = "manage";
        return;
      }
      opened = await invoke<OpenedWorkspace>("workspace_open_server", { serverId: entry.id });
      entries = entries.map(site => ({ ...site, recent: site.id === entry.id }));
    } catch (cause) {
      error = describe(cause);
    } finally {
      detached = false;
      busy = false;
    }
  }

  onMount(() => {
    // B176. Opted-in users can type :42 immediately on their first document.
    // A failed preload will be retried with a visible error on entering edit mode.
    if ($vimEnabled) void loadVim().catch(() => {});
    // B195. Load once before the first document can start its timer.
    void syncAutoSave()
      .catch(() => addToast("자동저장 간격을 읽지 못해 기본값을 사용합니다."))
      .then(() => connect());
  });

  let editor: App;
  let detached = false;
  async function prepareChange() {
    if (detached) return true;
    if (!await editor.releaseWorkspace()) return false;
    detached = true;
    opened = null;
    selected = undefined;
    error = "";
    await tick();
    return true;
  }

  async function change(action: ConnectionAction) {
    if (busy || settings) return;
    returnTo = opened?.site.server_id ?? "";
    recoverId = "";
    if (action === "add" || action === "manage") {
      settings = action;
      return;
    }
    const id = action === "retry" ? selected?.id : action.open;
    if (await prepareChange()) await connect(id);
  }

  async function closeSettings(id?: string) {
    // Cancelling an unmodified dialog leaves the open editor and login intact.
    if (!detached && (!id || id === returnTo)) {
      settings = null;
      return;
    }
    if (!await prepareChange()) return;
    settings = null;
    await connect(id ?? returnTo);
  }
</script>

{#key opened?.site.id}
  <App bind:this={editor} {opened} managing={!!settings} menu={{ entries, selected, busy, error }} {change} />
{/key}
{#if settings}
  <SettingsPopup show {recoverId} passwordIds={entries.filter(s => s.password_required).map(s => s.id)} previous={returnTo} startAdding={settings === "add"} {prepareChange} {closeSettings}/>
{/if}
{#if $vimDialog}
  <VimSettings />
{/if}
