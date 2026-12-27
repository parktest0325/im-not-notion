<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { SiteEngine, type CmsConfig, type ExplorerSection, type ServerConfig } from "../types/generated";
  import { folderSections, hugoSections, hugoPaths, splitLayout, type ExplorerSource } from "../workspace/explorerSections";
  import ConnectionFields from "../workspace/ConnectionFields.svelte";
  import ConfirmModal from "../component/ConfirmModal.svelte";
  import { ChevronLeft, Pencil, Trash2 } from "lucide-svelte";
  import HugoSetup from "./HugoSetup.svelte";
  import ExplorerSections from "./ExplorerSections.svelte";
  import { createDefaultAppConfig, createDefaultServerEntry, type AppConfig, type ServerEntry } from "../types/setting";
  import Popup from "../component/Popup.svelte";
  import { folderFilesVisible, setFolderFilesVisible } from "../workspace/folderFiles";
  import { vimDialog, vimEnabled } from "../content/vimSettings";
  import { addToast } from "../stores";
  import { describe } from "../workspace/api";
  import { getEffectiveShortcuts, eventToShortcutString, isRecordingShortcut, type PluginShortcutDef } from "../shortcut";
  import type { PluginInfo } from "../types/setting";

  export let show: boolean;
  export let startAdding = false;
  export let recoverId = "";
  export let passwordIds: string[] = [];
  $: recovering = !!editingServer && !editingServer.local && passwordIds.includes(editingServer.id);
  export let closeSettings: (id?: string) => void;
  export let previous: string;
  export let prepareChange: () => Promise<boolean>;
  let pluginDefs: PluginShortcutDef[] = [];
  // B68. A preview owns its own SSH transport and is never the active workspace.
  let preview: {token: string, entry: ServerEntry} | null = null;
  let siteError = "";
  let inspecting = false;
  function releasePreview() {
    if (preview) void invoke("close_site_preview", { token: preview.token }).catch(() => {});
    preview = null;
    layout = undefined;
    siteError = "";
  }
  onDestroy(() => { cancelRecording(); releasePreview(); });
  const hugoFields = [
    ["url", "사이트 주소"], ["hugo_cmd_path", "Hugo 실행 파일"], ["base_path", "서버 실행 폴더"],
    ["image_path", "이미지 폴더"], ["hidden_path", "숨김 폴더"],
  ] as const;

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
      const target = config.servers?.find(s => s.id === recoverId);
      if (target) openEditServer(target);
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
    if (passwordIds.includes(server.id)) {
      void tick().then(() => document.getElementById("connection-password")?.focus());
    }
    pluginDefs = [];
    config.shortcuts = structuredClone(server.local?.shortcuts ?? {});
    refreshShortcutEntries();
    isNewServer = false;
    editTab = "ssh";
    view = "edit";
  }

  function backToList() {
    cancelRecording();
    releasePreview();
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
    } else if (passwordIds.includes(entry.id) && !entry.ssh_config.password) {
      throw new Error("SSH 비밀번호를 다시 입력하세요.");
    } else if (!entry.ssh_config.host.trim()) throw new Error("SSH 호스트를 입력하세요.");
  }

  async function switchEditTab(tab: "ssh" | "site" | "shortcuts") {
    if (tab === editTab || isSwitching || !editingServer || isSetupRunning) return;
    cancelRecording();
    if (tab !== "ssh" && !editingServer.local &&
        (!preview || JSON.stringify(preview.entry) !== JSON.stringify(editingServer))) {
      releasePreview();
      isSwitching = inspecting = true;
      try {
        validateConnection(editingServer);
        const entry = structuredClone(editingServer);
        const { token, site } = await invoke<{token:string, site:ServerConfig}>("inspect_site", { entry });
        preview = { token, entry };
        if (!site.cms_config) {
          releasePreview();
          throw new Error("사이트 설정 형식을 확인하세요.");
        }
        config.cms_config = site.cms_config;
        config.shortcuts = site.shortcuts;
        pluginDefs = [];
        refreshShortcutEntries();
      } catch (error) {
        siteError = describe(error);
        return;
      } finally {
        isSwitching = inspecting = false;
      }
    }
    editTab = tab;
  }

  // B186. Resolve the complete, editable layout for the selected connection.
  // The open editor, a different site's settings and delayed SFTP replies must
  // never become the source of each other's section rows.
  type Layout = {
    key: string;
    directory: string;
    registered: boolean;
    rows?: ExplorerSection[];
    error?: string;
    ready?: Promise<void>;
  };
  let layout: Layout | undefined;
  const layoutKey = (entry: ServerEntry, cms: CmsConfig, token?: string) => {
    if (entry.local) return JSON.stringify([entry.id, entry.local.root, entry.local.config || ""]);
    return cms.engine === SiteEngine.Hugo
      ? JSON.stringify([token, cms.engine, cms.hugo_config.content_paths])
      : JSON.stringify([token, cms.engine, cms.innk_config.base_path, cms.innk_config.config_path]);
  };

  $: if (editTab === "site" && editingServer && (editingServer.local || preview)) {
    readSections(editingServer, config.cms_config, preview?.token);
  }

  function readSections(entry: ServerEntry, cms: CmsConfig, token?: string) {
    const key = layoutKey(entry, cms, token);
    if (layout?.key === key) return;
    const local = entry.local;
    const registered = !local && cms.engine === SiteEngine.Hugo;
    const saved = structuredClone((local ?? cms).explorer_sections ?? []);
    const base = (local ?? cms).explorer_root;
    const foldersOnly = (local ?? cms).explorer_folders_only;
    if (registered) {
      layout = { key, directory: "content", registered,
        rows: hugoSections(cms.hugo_config.content_paths, saved) };
      return;
    }
    const root = local ? local.root : cms.innk_config.base_path;
    const path = local ? local.config : cms.innk_config.config_path;
    const current: Layout = { key, directory: "", registered };
    layout = current;
    if (!root.trim()) {
      layout.error = local ? "연결에서 글 폴더를 먼저 선택하세요." : "서버 실행 폴더를 입력하면 탐색기 섹션을 불러옵니다.";
      return;
    }
    // B186. Once saved, no read of the remote TOML is needed to show the layout.
    if (base || foldersOnly) {
      layout.rows = folderSections({ content_dir: "" }, saved, base, foldersOnly);
      return;
    }
    current.ready = (async () => {
      // Avoid probing each partial path while typing a new server root.
      await new Promise(resolve => setTimeout(resolve, 180));
      if (current !== layout) return;
      try {
        const source = await invoke<ExplorerSource>("inspect_explorer", {
          root, config: path || "", token: local ? null : token,
        });
        if (current !== layout) return;
        layout.directory = source.content_dir;
        layout.rows = folderSections(source, saved, base);
      } catch (error) {
        if (current === layout) layout.error = describe(error);
      }
    })();
  }

  async function applySections(entry: ServerEntry) {
    const current = layout;
    const cms = config.cms_config;
    if (!current || (!entry.local && editTab === "ssh") ||
        current.key !== layoutKey(entry, cms, preview?.token)) return;
    await current.ready;
    if (!current.rows || current !== layout) throw new Error(current.error || "사이트 설정을 다시 여세요.");
    const { sections, root } = splitLayout(current.rows, current.registered);
    if (current.registered && !sections.length && cms.hugo_config.base_path.trim()) {
      throw new Error("표시할 글 폴더를 하나 이상 등록하세요.");
    }
    const foldersOnly = !current.registered && !root ? true : undefined;
    await invoke("validate_explorer", {
      sections, root, foldersOnly, hugoHidden: current.registered ? cms.hugo_config.hidden_path : null,
    });
    if (current.registered) {
      const hugo = cms.hugo_config;
      const initializing = !hugo.content_paths.length && !cms.explorer_sections?.length;
      hugo.content_paths = hugoPaths(hugo.content_paths, sections, initializing);
    }
    const target = entry.local ?? cms;
    target.explorer_sections = sections;
    target.explorer_root = root;
    target.explorer_folders_only = foldersOnly;
  }

  async function saveServer() {
    if (!editingServer || isSwitching || isSetupRunning) return;
    cancelRecording();
    isSwitching = true;
    try {
      validateConnection(editingServer);
      if (!editingServer.local && editTab !== "ssh" && !preview)
        throw new Error("사이트 설정을 다시 여세요.");
      await applySections(editingServer);
      if (!await prepareChange()) return;
      const id = editingServer.id;
      if (editingServer.local) {
        editingServer.local.shortcuts = config.shortcuts ?? {};
        await persistConnection(editingServer);
      } else if (editTab === "ssh") {
        await persistConnection(editingServer);
        if (recovering) {
          closeSettings(id);
          return;
        }
        addToast("연결 정보를 저장했습니다.", "success");
        backToList();
        return;
      } else {
        const site = { cms_config: config.cms_config, shortcuts: config.shortcuts } satisfies ServerConfig;
        const token = preview!.token;
        await persistConnection(editingServer);
        try {
          applyConfig(await invoke<AppConfig>("save_config", { serverId: id, site, token }));
        } catch (error) {
          config.cms_config = site.cms_config;
          config.shortcuts = site.shortcuts;
          refreshShortcutEntries();
          throw error;
        }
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
        if (!await prepareChange()) { deletingServerId = null; return; }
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

  $: if (view === "edit" && editTab === "shortcuts" && !editingServer?.local) {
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

<Popup {show} {isLoading} title={view === "edit" ? isNewServer ? "연결 추가" : editingServer?.name || "연결 수정" : "연결 관리"}
  busy={isSetupRunning || isSwitching} closePopup={() => closeSettings()}>
  <svelte:fragment slot="leading">
    {#if view === "edit"}
      <button class="editor-icon" on:click={backToList} disabled={isSwitching || isSetupRunning}
        title="연결 목록" aria-label="연결 목록"><ChevronLeft size={17}/></button>
    {/if}
  </svelte:fragment>
  {#if loadError}
    <p role="alert">{loadError}</p>
  {:else if view === "list"}
    <div class="space-y-3 max-h-96 overflow-y-auto">
      {#each config.servers ?? [] as server (server.id)}
        {@const label = server.name.trim() || server.local?.root || server.ssh_config.host}
        <div class="server-card" class:server-active={server.id === previous}>
          <div class="server-card-header">
            <button class="server-info" disabled={isSwitching} on:click={() => closeSettings(server.id)} title={label + " 연결"}>
              <span class="server-name">{label}{passwordIds.includes(server.id) ? " · 비밀번호 필요" : ""}</span>
              <span class="server-host">{server.local?.root ?? (server.ssh_config.host + ":" + (server.ssh_config.port || "22") + " · " + server.ssh_config.username)}</span>
            </button>
            <div class="server-actions">
              <button class="server-action-btn" on:click={() => openEditServer(server)} disabled={isSwitching} aria-label={label + " 수정"} title="수정"><Pencil size={14}/></button>
              <button class="server-action-btn delete" on:click={() => confirmDeleteServer(server.id)} disabled={isSwitching} aria-label={label + " 삭제"} title="삭제"><Trash2 size={14}/></button>
            </div>
          </div>
          {#if deletingServerId === server.id}
            <ConfirmModal title="연결 삭제" target={label} danger busy={isSwitching}
              message="연결 목록에서 삭제할까요? 글과 폴더는 그대로 남습니다." confirmLabel="삭제"
              on:confirm={() => proceedDeleteServer(true)} on:cancel={() => proceedDeleteServer(false)}/>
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
        {#if inspecting}<p role="status">사이트 설정 읽는 중…</p>{/if}
        {#if siteError}<p role="alert">{siteError}</p>{/if}
        {#if recovering}
          <p role="alert">이 PC에서 저장된 SSH 비밀번호를 읽을 수 없습니다. 비밀번호를 다시 입력하면 이 PC에서 사용할 수 있도록 저장합니다.</p>
        {/if}
        <ConnectionFields bind:entry={editingServer} adding={isNewServer} disabled={isSwitching} />
      {:else if editTab === "site" && editingServer.local}
        <div class="space-y-3">
          <label class="site-field">
            <span>설정 파일</span>
            <input bind:value={editingServer.local.config} placeholder="자동 탐색 · 예) docs/preview.toml" />
          </label>
          <label class="site-field">
            <span>미리보기 포트</span>
            <input type="number" min="1" max="65535" bind:value={editingServer.local.port} placeholder="선택 사항 · 예) 8082" />
          </label>
          <p class="text-xs leading-relaxed">두 항목 모두 비워도 됩니다. 설정 파일 경로는 선택한 폴더 기준입니다. 포트를 지정하면 실행 중인 로컬 사이트를 브라우저에서 열 수 있습니다.</p>
        </div>
      {:else if editTab === "site"}
        <div class="space-y-3">
          <label class="site-field">
            <span>블로그 서버</span>
            <select bind:value={config.cms_config.engine}>
              <option value={SiteEngine.Hugo}>Hugo</option>
              <option value={SiteEngine.Innk}>innk</option>
            </select>
          </label>
          {#if config.cms_config.engine === SiteEngine.Innk}
            <label class="site-field" title="base_path">
              <span>서버 실행 폴더</span>
              <input required placeholder="/srv/innk" bind:value={config.cms_config.innk_config.base_path}/>
            </label>
            <label class="site-field" title="config_path">
              <span>설정 파일</span>
              <input placeholder="config.toml" bind:value={config.cms_config.innk_config.config_path}/>
            </label>
            <p class="text-xs">실행 폴더 기준의 TOML 경로입니다. 저장하면 이 서버에 연결할 때마다 설정의 content_dir을 엽니다.</p>
          {:else}
          <HugoSetup host={editingServer.ssh_config.host} bind:config bind:isSetupRunning />
          {#each hugoFields as [key, label]}
            <label class="site-field" title={key}>
              <span>{label}</span>
              <input bind:value={config.cms_config.hugo_config[key]} spellcheck={false} />
            </label>
          {/each}
          {/if}
        </div>
      {/if}
      {#if editTab === "site"}
        <label class="flex items-center gap-2">
          <input type="checkbox" checked={$folderFilesVisible}
            on:change={event => setFolderFilesVisible(event.currentTarget.checked)} />
          폴더 설정 파일 표시 · 이 기기의 모든 연결
        </label>
        {#if layout?.rows}
          {#key layout.key}
            <ExplorerSections bind:rows={layout.rows} directory={layout.directory}
              registered={layout.registered} disabled={isSwitching || isSetupRunning}/>
          {/key}
        {:else if layout?.error}
          <div class="sections-error">
            <p role="alert">{layout.error}</p>
            <button type="button" disabled={isSwitching} on:click={() => {
              layout = undefined;
              if (editingServer) readSections(editingServer, config.cms_config, preview?.token);
            }}>다시 읽기</button>
          </div>
        {:else}
          <p class="text-xs" role="status">탐색기 섹션을 읽는 중…</p>
        {/if}
        {#if !editingServer.local}
        <div class="space-y-3">
          <!-- B70. Both engines use the same optional service setting. -->
          <label class="flex flex-col gap-1">
            사용자 서비스 이름
            <input placeholder="예) blog.service" bind:value={config.cms_config.restart_service} />
            <span class="text-xs">systemd 사용자 서비스로 실행할 때만 입력하세요. INN 미리보기는 비워 둡니다.</span>
          </label>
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
        {/if}
      {:else if editTab === "shortcuts"}
        <div class="space-y-3">
          <div class="shortcut-row">
            <span>Vim 모드 · 이 기기의 모든 연결</span>
            <button type="button" class="shortcut-badge" aria-haspopup="dialog" on:click={() => $vimDialog = true}>
              Vim 설정 · {$vimEnabled ? "켜짐" : "꺼짐"}
            </button>
          </div>
          {#each shortcutEntries as entry}
            <div class="shortcut-row">
              <div class="shortcut-label" title="{entry.description} ({entry.id})">
                <span class="font-medium text-sm">{entry.description}</span>
              </div>
              <div class="shortcut-keys">
                {#each entry.shortcuts as key, i}
                  {#if recordingAction === entry.id && recordingIndex === i}
                    <span class="shortcut-badge recording">키 입력…</span>
                  {:else}
                    <button class="shortcut-badge" on:click={() => startRecording(entry.id, i)} title={"단축키 변경 · " + key}>{key.replace("CmdOrCtrl", "Ctrl/⌘")}</button>
                    <button class="shortcut-remove" on:click={() => removeShortcut(entry.id, i)} title="단축키 삭제" aria-label={key + " 단축키 삭제"}>&times;</button>
                  {/if}
                {/each}
                {#if recordingAction === entry.id && recordingIndex === -1}
                  <span class="shortcut-badge recording">키 입력…</span>
                {:else}
                  <button class="shortcut-add" on:click={() => startRecording(entry.id, -1)} title="단축키 추가" aria-label={entry.description + " 단축키 추가"}>+</button>
                {/if}
                {#if config.shortcuts && entry.id in config.shortcuts}
                  <button class="shortcut-reset" on:click={() => resetShortcut(entry.id)} title="기본값으로 복원">초기화</button>
                {/if}
              </div>
            </div>
          {/each}
          {#if recordingAction}
            <p class="text-xs opacity-50">사용할 키 조합을 누르세요. Esc를 누르면 취소합니다.</p>
          {/if}
        </div>
      {/if}
    </div>

  {/if}
  <svelte:fragment slot="actions">
    {#if view === "edit" && editingServer}
      <button class:btn-primary={editTab !== "ssh" || !!editingServer.local} on:click={saveServer} disabled={isSetupRunning || isSwitching}>
        {editTab === "ssh" && !editingServer.local && !recovering ? "연결 정보만 저장" : "저장 후 연결"}
      </button>
      {#if editTab === "ssh" && !editingServer.local}
        <button class="btn-primary" disabled={isSwitching} on:click={() => switchEditTab("site")}>사이트 설정</button>
      {/if}
    {/if}
  </svelte:fragment>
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

  .server-card-header {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .editor-fields { max-height:min(440px, max(160px, calc(100dvh - 220px))); overflow:auto; }
  .server-info {
    background:transparent; padding:0; border:0; text-align:left; box-shadow:none;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .server-name, .server-host { max-width:100%; }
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
    opacity: 0.75;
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
    color: var(--muted-fg);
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
    color:var(--muted-fg);
    font-size: 13px;
    box-shadow: none;
  }

  .add-server-btn:hover {
    opacity: 1;
    background-color: var(--button-hover-bg-color);
  }

  /* B65. Keep the same spacing and column widths for site-specific fields. */
  .sections-error { display:flex; align-items:center; gap:10px; font-size:12px; }
  .sections-error button { white-space:nowrap; }
  .site-field { display:grid; grid-template-columns:104px minmax(0,1fr); align-items:center; gap:10px; }
  .site-field input, .site-field select { width:100%; min-width:0; padding:5px 8px; }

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

  /* ── Shortcuts ── */

  .shortcut-row {
    flex-wrap:wrap;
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
    max-width:100%;
    flex-wrap:wrap;
    align-items: center;
    gap: 0.25rem;
    flex-shrink: 0;
  }

  .shortcut-badge {
    max-width:100%;
    overflow-wrap:anywhere;
    display: inline-block;
    padding: 0.125rem 0.5rem;
    border-radius: 0.25rem;
    font-size: 0.75rem;
    font-family: var(--font-mono);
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
    color: var(--muted-fg);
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
    color: var(--muted-fg);
    cursor: pointer;
    border: 1px dashed var(--border-color);
    background: none;
    box-shadow: none;
  }

  .shortcut-add:hover { color:var(--accent-strong); border-color:var(--accent-color); }

  .shortcut-reset {
    font-size: 0.75rem;
    padding: 0.125rem 0.375rem;
    border-radius: 0.25rem;
    color: var(--muted-fg);
    cursor: pointer;
    border: none;
    background: none;
    box-shadow: none;
    text-decoration: underline;
  }

  .shortcut-reset:hover { color:var(--accent-strong); }
</style>
