<script lang="ts">
  import { onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { SiteEngine, type ServerConfig } from "../types/generated";
  import ConnectionFields from "../workspace/ConnectionFields.svelte";
  import { Pencil, Trash2 } from "lucide-svelte";
  import DynamicField from "../component/DynamicField.svelte";
  import HugoSetup from "./HugoSetup.svelte";
  import { createDefaultAppConfig, createDefaultServerEntry, type AppConfig, type ServerEntry } from "../types/setting";
  import Popup from "../component/Popup.svelte";
  import { addToast } from "../stores";
  import { describe } from "../workspace/api";
  import { getEffectiveShortcuts, eventToShortcutString, isRecordingShortcut, type PluginShortcutDef } from "../shortcut";
  import type { PluginInfo } from "../types/setting";

  export let show: boolean;
  export let startAdding = false;
  export let closeSettings: (id?: string) => void;
  export let previous: string;
  export let prepareChange: () => Promise<boolean>;
  let pluginDefs: PluginShortcutDef[] = [];
  onDestroy(cancelRecording);
  const asFields = (obj: object): Record<string, string> =>
    obj as unknown as Record<string, string>;

  let config: AppConfig = createDefaultAppConfig();
  let loadError = "";
  let isLoading = true;

  // ── View state ──
  // "list" = 연결 목록, "edit" = 연결 편집
  let view: "list" | "edit" = "list";
  let editingServer: ServerEntry | null = null;
  let isNewServer = false;
  let editTab: "ssh" | "site" | "shortcuts" = "ssh";
  let isSetupRunning = false;
  let isSwitching = false;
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
    pluginDefs = [];
    refreshShortcutEntries();
  }

  async function loadConfig() {
    isLoading = true;
    loadError = "";
    try {
      applyConfig(await invoke<AppConfig>("load_config"));
      if (startAdding) openAddServer();
    } catch (error) {
      loadError = describe(error);
    } finally {
      isLoading = false;
    }
  }

  function openAddServer() {
    config.shortcuts = {};
    pluginDefs = [];
    refreshShortcutEntries();
    editingServer = createDefaultServerEntry();
    editingServer.id = crypto.randomUUID().replace(/-/g, "").slice(0, 16);
    isNewServer = true;
    editTab = "ssh";
    view = "edit";
  }

  function openEditServer(server: ServerEntry) {
    editingServer = structuredClone(server);
    pluginDefs = [];
    config.shortcuts = structuredClone(server.local?.shortcuts ?? {});
    refreshShortcutEntries();
    isNewServer = false;
    editTab = "ssh";
    view = "edit";
  }

  function backToList() {
    cancelRecording();
    editingServer = null;
    deletingServerId = null;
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

  // CMS-12, B45. Local shortcuts are per connection. Only SSH needs a remote binding.
  function validateConnection(entry: ServerEntry) {
    if (entry.local) {
      if (!entry.local.root.trim()) throw new Error("폴더를 선택하세요.");
      const port = entry.local.port;
      if (port != null && (!Number.isInteger(port) || port < 1 || port > 65535))
        throw new Error("미리보기 포트는 1부터 65535까지 입력하세요.");
    } else if (!entry.ssh_config.host.trim()) throw new Error("SSH 호스트를 입력하세요.");
  }

  async function switchEditTab(tab: "ssh" | "site" | "shortcuts") {
    if (tab === editTab || isSwitching || !editingServer || isSetupRunning) return;
    cancelRecording();
    if (editTab === "ssh" && !editingServer.local) {
      isSwitching = true;
      try {
        validateConnection(editingServer);
        if (!await prepareChange()) return;
        await persistConnection(editingServer);
        applyConfig(await invoke<AppConfig>("switch_server", { serverId: editingServer.id }));
      } catch (error) {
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
      validateConnection(editingServer);
      if (!await prepareChange()) return;
      const id = editingServer.id;
      if (editingServer.local) {
        editingServer.local.shortcuts = config.shortcuts ?? {};
        await persistConnection(editingServer);
      } else if (editTab === "ssh") {
        await persistConnection(editingServer);
        addToast("연결 정보를 저장했습니다.", "success");
        backToList();
        return;
      } else {
        const site: ServerConfig = { cms_config: config.cms_config, shortcuts: config.shortcuts };
        applyConfig(await invoke<AppConfig>("save_config", { serverId: id, site }));
      }
      closeSettings(id);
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
        if (!await prepareChange()) return;
        await saveEntries((config.servers ?? []).filter(server => server.id !== deletingServerId));
        addToast("연결 목록에서 삭제했습니다.", "success");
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
    shortcutEntries = getEffectiveShortcuts(config?.shortcuts ?? {}, pluginDefs);
  }

  async function loadPluginShortcuts() {
    try {
      const id = editingServer?.id;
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
      if (id !== editingServer?.id) return;
      pluginDefs = defs;
      refreshShortcutEntries();
    } catch (_) {}
  }

  $: if (view === "edit" && editTab === "shortcuts" && !editingServer?.local && config.cms_config.engine === SiteEngine.Hugo) {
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
    <h3 class="text-lg font-bold">연결 관리</h3>
    <div class="space-y-3 max-h-96 overflow-y-auto">
      {#each config.servers ?? [] as server (server.id)}
        {@const label = server.name.trim() || server.local?.root || server.ssh_config.host}
        <div class="server-card" class:server-active={server.id === previous}>
          <div class="server-card-header">
            <button class="server-info" disabled={isSwitching} on:click={() => closeSettings(server.id)} title={label + " 연결"}>
              <span class="server-name">{label}</span>
              <span class="server-host">{server.local?.root ?? (server.ssh_config.host + ":" + (server.ssh_config.port || "22") + " · " + server.ssh_config.username)}</span>
            </button>
            <div class="server-actions">
              <button class="server-action-btn" on:click={() => openEditServer(server)} disabled={isSwitching} aria-label={label + " 수정"} title="수정"><Pencil size={14}/></button>
              <button class="server-action-btn delete" on:click={() => confirmDeleteServer(server.id)} disabled={isSwitching} aria-label={label + " 삭제"} title="삭제"><Trash2 size={14}/></button>
            </div>
          </div>
          {#if deletingServerId === server.id}
            <div class="confirm-box">
              <p class="text-sm">연결 목록에서 삭제할까요? 글과 폴더는 그대로 남습니다.</p>
              <div class="flex justify-end gap-2 mt-2">
                <button class="px-3 py-1 rounded text-xs btn-danger" on:click={() => proceedDeleteServer(true)}>삭제</button>
                <button class="px-3 py-1 rounded text-xs btn-cancel" on:click={() => proceedDeleteServer(false)}>취소</button>
              </div>
            </div>
          {/if}
        </div>
      {/each}

      {#if !config.servers || config.servers.length === 0}
        <div class="empty-state">등록된 연결이 없습니다.</div>
      {/if}

      <button class="add-server-btn" on:click={openAddServer} disabled={isSwitching || isSetupRunning}>
        + 연결 추가
      </button>
    </div>

  {:else if view === "edit" && editingServer}
    <!-- ═══ Server Edit View ═══ -->
    <div class="edit-header">
      <button class="back-btn" on:click={backToList} disabled={isSwitching || isSetupRunning} title="연결 목록" aria-label="연결 목록">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polyline points="15 18 9 12 15 6"/>
        </svg>
      </button>
      <span class="edit-title">{isNewServer ? "연결 추가" : editingServer.name || "연결 수정"}</span>
    </div>

    <div class="flex space-x-4">
      <button class="tab-button" class:active={editTab === "ssh"} on:click={() => switchEditTab("ssh")} disabled={isSwitching || isSetupRunning}>
        연결
      </button>
      <button class="tab-button" class:active={editTab === "site"} on:click={() => switchEditTab("site")} disabled={isSwitching}>사이트</button>
      <button class="tab-button" class:active={editTab === "shortcuts"} on:click={() => switchEditTab("shortcuts")} disabled={isSwitching || isSetupRunning}>
        단축키
      </button>
    </div>

    <div class="editor-fields">
      {#if editTab === "ssh"}
        <ConnectionFields bind:entry={editingServer} adding={isNewServer} disabled={isSwitching} />
      {:else if editTab === "site" && editingServer.local}
        <div class="space-y-3">
          <label class="flex items-center space-x-2">
            <span class="block min-w-[120px]">설정 파일</span>
            <input class="flex-1 min-w-0 p-2 border rounded" bind:value={editingServer.local.config} placeholder="자동 탐색 · 예) docs/preview.toml" />
          </label>
          <label class="flex items-center space-x-2">
            <span class="block min-w-[120px]">미리보기 포트</span>
            <input class="flex-1 min-w-0 p-2 border rounded" type="number" min="1" max="65535" bind:value={editingServer.local.port} placeholder="선택 사항 · 예) 8082" />
          </label>
          <p class="text-xs leading-relaxed">두 항목 모두 비워도 됩니다. 설정 파일 경로는 선택한 폴더 기준입니다. 포트를 지정하면 실행 중인 로컬 사이트를 브라우저에서 열 수 있습니다.</p>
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
              <input class="flex-1 min-w-0 p-2 border rounded" required placeholder="/srv/innk" bind:value={config.cms_config.innk_config.base_path}/>
            </label>
            <label class="flex items-center space-x-2">
              <span class="block min-w-[120px]">설정 파일</span>
              <input class="flex-1 min-w-0 p-2 border rounded" placeholder="config.toml" bind:value={config.cms_config.innk_config.config_path}/>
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
          <!-- B53. Never run a site's executable without a per-site opt-in. -->
          <div class="space-y-1">
            <label class="flex items-center gap-2">
              <input type="checkbox" bind:checked={config.cms_config.use_agent} />
              inn-agent로 변경분 저장 및 검색
            </label>
            <p class="text-xs break-all">직접 설치한 실행 파일만 사용하세요.
              <code>{(config.cms_config.engine === SiteEngine.Innk ? config.cms_config.innk_config.base_path : config.cms_config.hugo_config.base_path).trim().replace(/\/+$/, "") || "블로그 폴더"}/inn-agent</code>
            </p>
            <p class="text-xs">연결할 때 실행할 수 없으면 일반 SFTP로 엽니다.</p>
          </div>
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

    <div class="actions">
      <button class="save-button" class:btn-primary={editTab !== "ssh" || !!editingServer.local} on:click={saveServer} disabled={isSetupRunning || isSwitching}>
        {editTab === "ssh" && !editingServer.local ? "연결 정보만 저장" : "저장 후 연결"}
      </button>
      {#if editTab === "ssh" && !editingServer.local}
        <button class="save-button btn-primary" disabled={isSwitching} on:click={() => switchEditTab("site")}>사이트 설정</button>
      {/if}
    </div>
  {/if}
</Popup>

<style>
  /* ── Server cards ── */

  .server-card {
    border: 1px solid var(--border-color);
    border-radius: 3px;
    padding: 0.75rem;
    transition: border-color 0.15s;
  }

  .server-card.server-active {
    border-color: var(--accent-color);
    box-shadow: inset 2px 0 var(--accent-color);
  }

  .confirm-box {
    margin-top: 0.5rem;
    padding: 0.75rem;
    border-radius: 3px;
    border: 1px solid var(--confirm-box-border);
    background-color: var(--confirm-box-bg);
    color: var(--confirm-box-text);
  }

  .btn-danger { background-color: var(--btn-danger-bg); color: var(--btn-danger-text); }
  .btn-danger:hover { background-color: var(--btn-danger-hover-bg); }
  .btn-cancel { background-color: var(--btn-cancel-bg); color: var(--btn-cancel-text); }
  .btn-cancel:hover { background-color: var(--btn-cancel-hover-bg); }

  .server-card-header {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .editor-fields { max-height:min(410px, calc(100vh - 265px)); overflow:auto; }
  .actions { display:flex; gap:10px; }
  .server-info {
    background:transparent; padding:0; border:0; text-align:left; box-shadow:none;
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
    overflow:hidden; text-overflow:ellipsis; white-space:nowrap;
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
    border-radius: 3px;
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
    flex:1;
    padding:6px;
    border-radius:0;
    border:0;
    border-bottom:2px solid var(--border-color);
    background:transparent;
  }
  .tab-button:hover { background:var(--button-hover-bg-color); }
  .tab-button.active {
    border-bottom-color:var(--accent-color);
    color:var(--reverse-primary-color);
    font-weight:600;
  }
  .save-button { width:100%; padding:6px 12px; margin-top:6px; }

  /* ── Shortcuts ── */

  .shortcut-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.5rem;
    border-radius: 3px;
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
