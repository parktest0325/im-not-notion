<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { SiteEngine, type ServerConfig } from "../types/generated";
  import DynamicField from "../component/DynamicField.svelte";
  import HugoSetup from "./HugoSetup.svelte";
  import { createDefaultAppConfig, createDefaultServerEntry, type AppConfig, type ServerEntry } from "../types/setting";
  import Popup from "../component/Popup.svelte";
  import { addToast } from "../stores";
  import { describe } from "../workspace/api";
  import { buildShortcutMap, getEffectiveShortcuts, eventToShortcutString, isRecordingShortcut, pluginShortcutDefs } from "../shortcut";
  import type { PluginInfo } from "../types/setting";

  export let show: boolean;
  export let closeSettings: () => void;
  export let onServerSwitch: () => void;
  const asFields = (obj: object): Record<string, string> =>
    obj as unknown as Record<string, string>;

  let config: AppConfig = createDefaultAppConfig();
  let loadError = "";
  let isLoading = true;

  // ── View state ──
  // "list" = 서버 목록, "edit" = 서버 편집
  let view: "list" | "edit" = "list";
  let editingServer: ServerEntry | null = null;
  let isNewServer = false;
  let editTab: "ssh" | "site" | "shortcuts" = "ssh";
  let isSetupRunning = false;
  let isSwitching = false;
  let isConnected = true;
  let deletingServerId: string | null = null;

  // Shortcuts state
  let shortcutEntries: Array<{ id: string; description: string; shortcuts: string[] }> = [];
  let recordingAction: string | null = null;
  let recordingIndex: number = -1;

  // ── Config loading ──


  $: if (show) {
    loadConfig();
    view = "list";
    editingServer = null;
  }

  function applyConfig(loaded: AppConfig) {
    config = loaded;
    isConnected = !!(config.cms_config.engine === SiteEngine.Innk
      ? config.cms_config.innk_config.base_path : config.cms_config.hugo_config.base_path);
    pluginShortcutDefs.set([]);
    buildShortcutMap(config.shortcuts ?? {}, []);
    refreshShortcutEntries();
  }

  async function loadConfig() {
    isLoading = true;
    loadError = "";
    try {
      applyConfig(await invoke<AppConfig>("load_config"));
    } catch (error) {
      loadError = describe(error);
      isConnected = false;
    } finally {
      isLoading = false;
    }
  }

  async function connectServer(id: string) {
    if (isSwitching) return;
    isSwitching = true;
    try {
      applyConfig(await invoke<AppConfig>("switch_server", { serverId: id }));
      onServerSwitch();
      addToast("서버에 연결했습니다.", "success");
    } catch (error) {
      isConnected = false;
      addToast(describe(error));
    } finally {
      isSwitching = false;
    }
  }

  // ── Server CRUD ──

  function openAddServer() {
    editingServer = createDefaultServerEntry();
    editingServer.id = crypto.randomUUID().replace(/-/g, "").slice(0, 16);
    isNewServer = true;
    editTab = "ssh";
    view = "edit";
  }

  function openEditServer(server: ServerEntry) {
    editingServer = { ...server, ssh_config: { ...server.ssh_config } };
    isNewServer = false;
    editTab = "ssh";
    view = "edit";
  }

  function backToList() {
    cancelRecording();
    editingServer = null;
    view = "list";
  }

  // CMS-05. Saving the client list never writes any site's remote configuration.
  async function saveEntries(servers: ServerEntry[]) {
    applyConfig(await invoke<AppConfig>("save_servers", { servers }));
  }

  async function persistConnection(entry: ServerEntry) {
    const servers = config.servers ?? [];
    const previous = servers.find(server => server.id === entry.id);
    if (previous && JSON.stringify(previous) === JSON.stringify(entry)) return;
    await saveEntries(previous ? servers.map(s => s.id === entry.id ? entry : s) : [...servers, entry]);
    isNewServer = false;
  }

  async function switchEditTab(tab: "ssh" | "site" | "shortcuts") {
    if (tab === editTab || isSwitching || !editingServer || isSetupRunning) return;
    if (editTab === "ssh") {
      isSwitching = true;
      try {
        await persistConnection(editingServer);
        applyConfig(await invoke<AppConfig>("switch_server", { serverId: editingServer.id }));
        onServerSwitch();
      } catch (error) {
        isConnected = false;
        addToast(describe(error));
        return;
      } finally {
        isSwitching = false;
      }
    }
    editTab = tab;
  }

  async function saveServer() {
    if (!editingServer || isSwitching || isSetupRunning) return;
    cancelRecording();
    isSwitching = true;
    try {
      if (editTab === "ssh") {
        await persistConnection(editingServer);
      } else {
        const site: ServerConfig = { cms_config: config.cms_config, shortcuts: config.shortcuts };
        applyConfig(await invoke<AppConfig>("save_config", { serverId: editingServer.id, site }));
      }
      onServerSwitch();
      addToast("설정을 저장했습니다.", "success");
      backToList();
    } catch (error) {
      addToast(describe(error));
    } finally {
      isSwitching = false;
    }
  }

  function confirmDeleteServer(id: string) {
    deletingServerId = id;
  }

  async function proceedDeleteServer(confirmed: boolean) {
    if (isSwitching) return;
    if (confirmed && deletingServerId) {
      isSwitching = true;
      try {
        const wasActive = deletingServerId === config.active_server;
        await saveEntries((config.servers ?? []).filter(server => server.id !== deletingServerId));
        if (wasActive) onServerSwitch();
        addToast("서버 목록에서 삭제했습니다.", "success");
      } catch (error) {
        addToast(describe(error));
      } finally {
        isSwitching = false;
      }
    }
    deletingServerId = null;
  }

  // ── Shortcuts ──

  function refreshShortcutEntries() {
    shortcutEntries = getEffectiveShortcuts(config?.shortcuts ?? {});
  }

  async function loadPluginShortcuts() {
    try {
      const plugins: PluginInfo[] = await invoke("list_plugins", { localPath: "" });
      const defs: Array<{ id: string; shortcut?: string; description: string }> = [];
      for (const p of plugins) {
        for (const trigger of p.manifest.triggers) {
          if (trigger.type === "manual") {
            defs.push({
              id: `plugin:${p.manifest.name}:${trigger.content.label}`,
              shortcut: trigger.content.shortcut,
              description: `${p.manifest.name} - ${trigger.content.label}`,
            });
          }
        }
      }
      pluginShortcutDefs.set(defs);
      buildShortcutMap();
      refreshShortcutEntries();
    } catch (_) {}
  }

  $: if (view === "edit" && editTab === "shortcuts" && config.cms_config.engine === SiteEngine.Hugo) {
    loadPluginShortcuts();
  }

  function startRecording(actionId: string, index: number) {
    recordingAction = actionId;
    recordingIndex = index;
    isRecordingShortcut.set(true);
  }

  function cancelRecording() {
    recordingAction = null;
    recordingIndex = -1;
    isRecordingShortcut.set(false);
  }

  function handleShortcutRecord(event: KeyboardEvent) {
    if (!recordingAction) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") { cancelRecording(); return; }
    const shortcutStr = eventToShortcutString(event);
    if (!shortcutStr) return;
    if (!config.shortcuts) config.shortcuts = {};
    const entry = shortcutEntries.find(e => e.id === recordingAction);
    if (!entry) return;
    let keys = [...entry.shortcuts];
    if (recordingIndex >= 0 && recordingIndex < keys.length) {
      keys[recordingIndex] = shortcutStr;
    } else {
      keys.push(shortcutStr);
    }
    config.shortcuts[recordingAction!] = keys;
    refreshShortcutEntries();
    cancelRecording();
  }

  function removeShortcut(actionId: string, index: number) {
    if (!config.shortcuts) config.shortcuts = {};
    const entry = shortcutEntries.find(e => e.id === actionId);
    if (!entry) return;
    const keys = [...entry.shortcuts];
    keys.splice(index, 1);
    config.shortcuts[actionId] = keys.length === 0 ? [] : keys;
    refreshShortcutEntries();
  }

  function resetShortcut(actionId: string) {
    if (!config.shortcuts) return;
    delete config.shortcuts[actionId];
    config.shortcuts = { ...config.shortcuts };
    refreshShortcutEntries();
  }
</script>

<svelte:window on:keydown={handleShortcutRecord} />

<Popup {show} {isLoading} closePopup={() => { if (!isSetupRunning && !isSwitching) closeSettings(); }}>
  {#if loadError}
    <p role="alert">{loadError}</p>
  {:else if view === "list"}
    <!-- ═══ Server List View ═══ -->
    <h3 class="text-lg font-bold">Servers</h3>
    <div class="space-y-3 max-h-96 overflow-y-auto">
      {#each config.servers ?? [] as server (server.id)}
        <div class="server-card" class:server-active={server.id === config.active_server && isConnected} class:server-disconnected={server.id === config.active_server && !isConnected}>
          <div class="server-card-header">
            <button
              class="server-radio"
              class:selected={server.id === config.active_server && isConnected}
              class:disconnected={server.id === config.active_server && !isConnected}
              on:click={() => connectServer(server.id)}
              disabled={isSwitching}
              title="Set as active server"
            >
              {#if server.id === config.active_server}
                <div class="radio-dot" class:dot-disconnected={!isConnected}></div>
              {/if}
            </button>
            <div class="server-info">
              <span class="server-name">{server.name || server.ssh_config.host}</span>
              <span class="server-host">{server.ssh_config.host}:{server.ssh_config.port || "22"} · {server.ssh_config.username}</span>
            </div>
            <div class="server-actions">
              {#if server.id === config.active_server && !isConnected}
                <button class="server-action-btn reconnect" on:click={() => connectServer(config.active_server)} disabled={isSwitching} title="Reconnect">
                  <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/>
                  </svg>
                </button>
              {/if}
              <button class="server-action-btn" on:click={() => openEditServer(server)} disabled={isSwitching || isSetupRunning} title="Edit">
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/>
                  <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"/>
                </svg>
              </button>
              <button class="server-action-btn delete" on:click={() => confirmDeleteServer(server.id)} disabled={isSwitching || isSetupRunning} title="Delete">
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <polyline points="3 6 5 6 21 6"/>
                  <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
                </svg>
              </button>
            </div>
          </div>
          {#if deletingServerId === server.id}
            <div class="confirm-box">
              <p class="text-sm">Delete this server?</p>
              <div class="flex justify-end gap-2 mt-2">
                <button class="px-3 py-1 rounded text-xs btn-danger" on:click={() => proceedDeleteServer(true)}>Delete</button>
                <button class="px-3 py-1 rounded text-xs btn-cancel" on:click={() => proceedDeleteServer(false)}>Cancel</button>
              </div>
            </div>
          {/if}
        </div>
      {/each}

      {#if !config.servers || config.servers.length === 0}
        <div class="empty-state">No servers configured.</div>
      {/if}

      <button class="add-server-btn" on:click={openAddServer} disabled={isSwitching || isSetupRunning}>
        + Add Server
      </button>
    </div>

  {:else if view === "edit" && editingServer}
    <!-- ═══ Server Edit View ═══ -->
    <div class="edit-header">
      <button class="back-btn" on:click={backToList} disabled={isSwitching || isSetupRunning} title="Back">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polyline points="15 18 9 12 15 6"/>
        </svg>
      </button>
      <span class="edit-title">{isNewServer ? "Add Server" : editingServer.name || "Edit Server"}</span>
    </div>

    <!-- 탭 버튼 -->
    <div class="flex space-x-4">
      <button class="tab-button" class:active={editTab === "ssh"} on:click={() => switchEditTab("ssh")} disabled={isSwitching || isSetupRunning}>
        SSH
      </button>
      <button class="tab-button" class:active={editTab === "site"} on:click={() => switchEditTab("site")} disabled={isSwitching}>
        사이트
      </button>
      <button class="tab-button" class:active={editTab === "shortcuts"} on:click={() => switchEditTab("shortcuts")} disabled={isSwitching || isSetupRunning}>
        Shortcuts
      </button>
    </div>

    <!-- 탭 콘텐츠 -->
    <div class="max-h-72 overflow-y-auto">
      {#if editTab === "ssh"}
        <div class="space-y-3">
          <DynamicField config={asFields(editingServer)} configKey="name" />
          {#each Object.keys(editingServer.ssh_config) as key}
            <DynamicField config={asFields(editingServer.ssh_config)} configKey={key} />
          {/each}
        </div>

      {:else if editTab === "site"}
        <div class="space-y-3">
          <label class="flex items-center space-x-2">
            <span class="block min-w-[120px]">블로그 서버</span>
            <select class="flex-1 p-2 border rounded" bind:value={config.cms_config.engine}>
              <option value={SiteEngine.Hugo}>Hugo</option>
              <option value={SiteEngine.Innk}>innk</option>
            </select>
          </label>
          {#if config.cms_config.engine === SiteEngine.Innk}
            <label class="flex items-center space-x-2">
              <span class="block min-w-[120px]">서버 실행 폴더</span>
              <input class="flex-1 min-w-0" required placeholder="/srv/innk" bind:value={config.cms_config.innk_config.base_path}/>
            </label>
            <label class="flex items-center space-x-2">
              <span class="block min-w-[120px]">설정 파일</span>
              <input class="flex-1 min-w-0" placeholder="config.toml" bind:value={config.cms_config.innk_config.config_path}/>
            </label>
            <p class="text-xs">실행 폴더 기준의 TOML 경로입니다. 저장하면 이 서버에 연결할 때마다 설정의 content_dir을 엽니다.</p>
          {:else}
          <HugoSetup bind:config bind:isSetupRunning />
          {#each Object.keys(config.cms_config.hugo_config).filter(k => k !== 'content_paths') as key}
            <DynamicField config={asFields(config.cms_config.hugo_config)} configKey={key} />
          {/each}
          <div class="flex items-center space-x-2">
            <label class="block min-w-[120px]" for="content-paths-input">content_paths</label>
            <input
              id="content-paths-input"
              class="flex-1 p-2 border rounded"
              value={config.cms_config.hugo_config.content_paths.join(', ')}
              on:change={(e) => {
                config.cms_config.hugo_config.content_paths = e.currentTarget.value
                  .split(',')
                  .map(s => s.trim())
                  .filter(s => s.length > 0);
                config = config;
              }}
              placeholder="posts, projects"
            />
          </div>
          {/if}
        </div>

      {:else if editTab === "shortcuts"}
        <div class="space-y-3">
          {#each shortcutEntries as entry}
            <div class="shortcut-row">
              <div class="shortcut-label" title="{entry.description} ({entry.id})">
                <span class="font-medium text-sm">{entry.description}</span>
              </div>
              <div class="shortcut-keys">
                {#each entry.shortcuts as key, i}
                  {#if recordingAction === entry.id && recordingIndex === i}
                    <span class="shortcut-badge recording">Press key...</span>
                  {:else}
                    <button class="shortcut-badge" on:click={() => startRecording(entry.id, i)} title="Click to change">{key}</button>
                    <button class="shortcut-remove" on:click={() => removeShortcut(entry.id, i)} title="Remove">&times;</button>
                  {/if}
                {/each}
                {#if recordingAction === entry.id && recordingIndex === -1}
                  <span class="shortcut-badge recording">Press key...</span>
                {:else}
                  <button class="shortcut-add" on:click={() => startRecording(entry.id, -1)} title="Add shortcut">+</button>
                {/if}
                {#if config.shortcuts && entry.id in config.shortcuts}
                  <button class="shortcut-reset" on:click={() => resetShortcut(entry.id)} title="Reset to default">Reset</button>
                {/if}
              </div>
            </div>
          {/each}
          {#if recordingAction}
            <p class="text-xs opacity-50">Press a key combination to assign, or Escape to cancel.</p>
          {/if}
        </div>
      {/if}
    </div>

    <button class="save-button" on:click={saveServer} disabled={isSetupRunning || isSwitching}>
      Save
    </button>
  {/if}
</Popup>

<style>
  /* ── Server cards ── */

  .server-card {
    border: 1px solid var(--border-color);
    border-radius: 0.5rem;
    padding: 0.75rem;
    transition: border-color 0.15s;
  }

  .server-card.server-active {
    border-color: var(--status-connected-color);
  }

  .server-card.server-disconnected {
    border-color: var(--error-color);
  }

  .confirm-box {
    margin-top: 0.5rem;
    padding: 0.75rem;
    border-radius: 0.375rem;
    border: 1px solid var(--confirm-box-border);
    background-color: var(--confirm-box-bg);
    color: var(--confirm-box-text);
  }

  .btn-danger { background-color: var(--btn-danger-bg); color: var(--btn-danger-text); }
  .btn-danger:hover { background-color: var(--btn-danger-hover-bg); }
  .btn-cancel { background-color: var(--btn-cancel-bg); color: var(--btn-cancel-text); }
  .btn-cancel:hover { background-color: var(--btn-cancel-hover-bg); }

  .server-action-btn.reconnect {
    color: var(--error-color);
    opacity: 0.8;
  }

  .server-action-btn.reconnect:hover {
    opacity: 1;
    color: var(--error-color);
  }

  .server-card-header {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .server-radio {
    width: 16px;
    height: 16px;
    min-width: 16px;
    border-radius: 50%;
    border: 2px solid var(--border-color);
    background: none;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    box-shadow: none;
  }

  .server-radio.selected {
    border-color: var(--status-connected-color);
  }

  .server-radio.disconnected {
    border-color: var(--error-color);
  }

  .radio-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background-color: var(--status-connected-color);
  }

  .radio-dot.dot-disconnected {
    background-color: var(--error-color);
  }

  .server-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .server-name {
    font-weight: 500;
    font-size: 0.875rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .server-host {
    font-size: 0.75rem;
    opacity: 0.6;
  }

  .server-actions {
    display: flex;
    gap: 0.25rem;
    flex-shrink: 0;
  }

  .server-action-btn {
    padding: 0.25rem;
    border: none;
    background: none;
    cursor: pointer;
    opacity: 0.4;
    border-radius: 0.25rem;
    box-shadow: none;
  }

  .server-action-btn:hover {
    opacity: 1;
    background-color: var(--button-hover-bg-color);
  }

  .server-action-btn.delete:hover {
    color: var(--error-color);
  }

  .empty-state {
    text-align: center;
    opacity: 0.4;
    font-size: 0.85rem;
    padding: 1rem;
  }

  .add-server-btn {
    width: 100%;
    padding: 0.5rem;
    border: 1px dashed var(--border-color);
    border-radius: 0.5rem;
    background: none;
    cursor: pointer;
    opacity: 0.6;
    font-size: 0.85rem;
    box-shadow: none;
  }

  .add-server-btn:hover {
    opacity: 1;
    background-color: var(--button-hover-bg-color);
  }

  /* ── Edit view ── */

  .edit-header {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-bottom: 0.5rem;
  }

  .back-btn {
    padding: 0.25rem;
    border: none;
    background: none;
    cursor: pointer;
    opacity: 0.6;
    border-radius: 0.25rem;
    box-shadow: none;
    display: flex;
    align-items: center;
  }

  .back-btn:hover {
    opacity: 1;
    background-color: var(--button-hover-bg-color);
  }

  .edit-title {
    font-weight: 600;
    font-size: 0.9rem;
  }

  .tab-button {
    flex: 1;
    padding: 0.5rem 1rem;
    border-radius: 0.5rem;
    border: none;
    cursor: pointer;
    transition: background-color 0.25s;
  }

  .tab-button.active {
    background-color: var(--button-active-bg-color);
  }

  .save-button {
    width: 100%;
    padding: 0.75rem 1rem;
    margin-top: 0.5rem;
  }

  /* ── Shortcuts ── */

  .shortcut-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.5rem;
    border-radius: 0.375rem;
    background-color: var(--sidebar-bg-color);
    gap: 0.5rem;
  }

  .shortcut-label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .shortcut-keys {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    flex-shrink: 0;
  }

  .shortcut-badge {
    display: inline-block;
    padding: 0.125rem 0.5rem;
    border-radius: 0.25rem;
    font-size: 0.75rem;
    font-family: monospace;
    background-color: var(--button-active-bg-color);
    cursor: pointer;
    border: 1px solid transparent;
    transition: border-color 0.15s;
    box-shadow: none;
  }

  .shortcut-badge:hover { border-color: var(--border-color); }

  .shortcut-badge.recording {
    border-color: var(--recording-border);
    background-color: var(--recording-bg);
    animation: pulse 1s infinite;
    cursor: default;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.6; }
  }

  .shortcut-remove {
    font-size: 0.75rem;
    opacity: 0.4;
    cursor: pointer;
    padding: 0 0.125rem;
    border: none;
    background: none;
    box-shadow: none;
  }

  .shortcut-remove:hover { opacity: 1; color: var(--shortcut-remove-hover); }

  .shortcut-add {
    font-size: 0.75rem;
    padding: 0.125rem 0.375rem;
    border-radius: 0.25rem;
    opacity: 0.4;
    cursor: pointer;
    border: 1px dashed var(--border-color);
    background: none;
    box-shadow: none;
  }

  .shortcut-add:hover { opacity: 1; }

  .shortcut-reset {
    font-size: 0.625rem;
    padding: 0.125rem 0.375rem;
    border-radius: 0.25rem;
    opacity: 0.4;
    cursor: pointer;
    border: none;
    background: none;
    box-shadow: none;
    text-decoration: underline;
  }

  .shortcut-reset:hover { opacity: 1; }
</style>
