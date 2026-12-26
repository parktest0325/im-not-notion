<script lang="ts">
  import { session } from "../workspace/session";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import ConfirmModal from "../component/ConfirmModal.svelte";
  import PluginInputPopup from "./PluginInputPopup.svelte";
  import PluginResultPopup from "./PluginResultPopup.svelte";
  import PluginDownloadPopup from "./PluginDownloadPopup.svelte";
  import PluginProgressModal from "./PluginProgressModal.svelte";
  import PluginPromptModal from "./PluginPromptModal.svelte";
  import { addToast, triggerPluginShortcut } from "../stores";
  import { dispatchPluginActions } from "../pluginActions";
  import type { PluginInfo, Trigger, DownloadItem, PluginResult } from "../types/setting";
  import type { PluginProgress, PluginPrompt } from "../types/generated";
  import { registerAction, unregisterAction, pluginShortcutDefs, buildShortcutMap } from "../shortcut";
  import { onMount, onDestroy } from "svelte";
  import { describe } from "../workspace/api";

  export let show: boolean;
  export let active: boolean;

  let plugins: PluginInfo[] = [];
  let removePlugin = "";
  type Transfer = { name: string, upload: boolean, path: string, key: string, replace: boolean };
  let transfer: Transfer | null = null;
  let syncing = false;
  let syncError = "";
  let isLoading = true;
  const { site, pluginPath, tree: { refreshList }, tools: { plugins: pluginApi } } = session();
  let localPath = pluginPath;
  let searchQuery = "";

  $: filteredPlugins = searchQuery.trim()
    ? plugins.filter(p => p.manifest.name.toLowerCase().includes(searchQuery.trim().toLowerCase()))
    : plugins;

  // Manual 플러그인 입력 팝업 상태
  let showInputPopup = false;
  let selectedPlugin: PluginInfo | null = null;
  type Manual = Extract<Trigger, { type: "manual" }>["content"];
  let selectedAction: Manual | undefined;

  // 결과 팝업 상태
  let showResultPopup = false;
  let resultTitle = "";
  let resultBody = "";
  let resultPages: any[] = [];

  // 다운로드 팝업 상태
  let showDownloadPopup = false;
  let downloadItems: DownloadItem[] = [];

  // Plugin progress / prompt — listeners stay active for the whole panel
  // lifetime, so fast-path triggers (no input form) still receive events.
  let progress: PluginProgress | null = null;
  let prompt: PluginPrompt | null = null;
  let disposed = false;
  let unlistenProgress: UnlistenFn | null = null;
  let unlistenPrompt: UnlistenFn | null = null;

  // B55. A failed lookup must not display every job as disabled.
  let cronEnabled = new Set<string>();
  let pendingCron = false;
  let cronError = "";
  let loadError = "";
  let generation = 0;

  function scheduled(keys: Set<string>, name: string, id: string, label: string) {
    return keys.has(name + ":" + id) || keys.has("legacy:" + name + ":" + label);
  }

  // 현재 등록된 플러그인 shortcut action ids (cleanup용)
  let registeredActionIds: string[] = [];

  // 마운트 시 저장된 경로 복원 → 플러그인 로드 → 숏컷 등록
  onMount(async () => {
    loadPlugins();

    unlistenProgress = await listen<PluginProgress>("plugin:progress", (e) => {
      progress = e.payload;
    });
    if (disposed) { unlistenProgress(); return; }
    unlistenPrompt = await listen<PluginPrompt>("plugin:prompt", (e) => {
      prompt = e.payload;
    });
    if (disposed) unlistenPrompt();
  });

  async function onPromptRespond(e: CustomEvent<{ id: string; value: any }>) {
    prompt = null;
    try {
      await invoke("respond_to_plugin_prompt", { id: e.detail.id, value: e.detail.value });
    } catch (err) {
      addToast(`응답을 보내지 못했습니다. ${err}`);
    }
  }
  async function onPromptCancel(e: CustomEvent<{ id: string }>) {
    prompt = null;
    try {
      await invoke("respond_to_plugin_prompt", { id: e.detail.id, value: null });
    } catch {}
  }

  $: if (show) {
    loadPlugins();
  }

  // triggerPluginShortcut store 감지 — 단축키로 플러그인 실행 요청
  $: if ($triggerPluginShortcut) {
    const req = $triggerPluginShortcut;
    triggerPluginShortcut.set(null);
    const plugin = plugins.find(p => p.manifest.name === req.pluginName);
    if (plugin) {
      if (!plugin.installed || !plugin.enabled) {
        addToast(`${req.pluginName} 플러그인을 설치하고 사용 설정을 켜세요.`);
      } else {
        for (const trigger of plugin.manifest.triggers) {
          if (trigger.type === "manual" && trigger.content.label === req.triggerLabel) {
            openManualInput(plugin, trigger.content);
            break;
          }
        }
      }
    }
  }

  function registerPluginShortcuts() {
    // 기존 등록 해제
    for (const id of registeredActionIds) {
      unregisterAction(id);
    }
    registeredActionIds = [];

    const defs: Array<{ id: string; shortcut?: string; description: string }> = [];

    // 모든 플러그인의 manual trigger를 등록 (shortcut 유무 상관없이)
    // 실행 시점에 installed+enabled 체크
    for (const p of plugins) {
      for (const trigger of p.manifest.triggers) {
        if (trigger.type === "manual") {
          const actionId = `plugin:${p.manifest.name}:${trigger.content.label}`;
          const pluginName = p.manifest.name;
          const triggerLabel = trigger.content.label;

          defs.push({
            id: actionId,
            shortcut: trigger.content.shortcut,  // undefined if not set
            description: `${pluginName} - ${triggerLabel}`,
          });

          registerAction(actionId, () => {
            triggerPluginShortcut.set({ pluginName, triggerLabel });
          });
          registeredActionIds.push(actionId);
        }
      }
    }

    pluginShortcutDefs.set(defs);
    // Rebuild shortcut map (uses cached client overrides + new plugin defs)
    buildShortcutMap();
  }

  function saveLocalPath() {
    invoke("save_plugin_local_path", { path: localPath }).catch(() => {});
  }

  async function loadPlugins() {
    const version = ++generation;
    isLoading = true;
    loadError = "";
    cronError = "";
    try {
      // B53. Startup only needs shortcuts. Compare plugin files when the panel opens.
      const raw: PluginInfo[] = await pluginApi.list(localPath, show);
      if (disposed || generation !== version) return;
      plugins = raw.sort((a, b) => {
        // server(installed) first, local-only second, then alphabetical
        const rank = (p: PluginInfo) => p.installed ? 0 : 1;
        const diff = rank(a) - rank(b);
        if (diff !== 0) return diff;
        return a.manifest.name.localeCompare(b.manifest.name);
      });
      registerPluginShortcuts();

      if (show && site.capabilities.cron && plugins.some(p =>
          p.installed && p.enabled && p.manifest.triggers.some(t => t.type === "cron"))) {
        try {
          const registered = await pluginApi.crons();
          if (!disposed && generation === version) cronEnabled = new Set(registered);
        } catch (error) {
          if (!disposed && generation === version) cronError = String(error);
        }
      }
    } catch (error) {
      if (disposed || generation !== version) return;
      loadError = describe(error);
      plugins = [];
      registerPluginShortcuts();
    } finally {
      if (generation === version) isLoading = false;
    }
  }

  onDestroy(() => {
    disposed = true;
    pluginShortcutDefs.set([]);
    for (const id of registeredActionIds) {
      unregisterAction(id);
    }
    unlistenProgress?.();
    unlistenPrompt?.();
  });

  // B71. Recompare on click so a change made in VS Code is visible to the decision.
  function syncLabel(item: PluginInfo) {
    if (!item.installed) return "원본만 있음";
    if (!item.local) return site.remote ? "서버에만 있음" : "설치본만 있음";
    if (!item.sync_key) return "비교할 수 없음";
    return item.synced ? "일치" : "변경 있음";
  }

  async function prepareSync(name: string, upload: boolean) {
    if (syncing || transfer || isLoading) return;
    const path = localPath;
    syncing = true;
    syncError = "";
    try {
      await loadPlugins();
      if (disposed || !show || path !== localPath) return;
      const item = plugins.find(p => p.manifest.name === name);
      if (!item || !(upload ? item.local : item.installed) || !item.sync_key) {
        syncError = "비교할 수 없습니다. 원본 폴더, 플러그인 파일과 Python 3 실행 권한을 확인하세요.";
        return;
      }
      if (item.synced) {
        addToast("원본과 설치본이 이미 일치합니다.", "info");
        return;
      }
      transfer = { name, path, upload, key: item.sync_key, replace: upload ? item.installed : item.local };
    } finally {
      syncing = false;
    }
    if (transfer && !transfer.replace) await synchronize();
  }

  async function synchronize() {
    if (syncing || !transfer) return;
    const { name, upload, path, key, replace } = transfer;
    syncing = true;
    try {
      if (upload) await pluginApi.install(path, name, key);
      else await pluginApi.pull(path, name, key);
      if (disposed) return;
      await loadPlugins();
      if (!plugins.some(p => p.manifest.name === name && p.synced)) {
        syncError = "전송 후 두 폴더의 일치를 확인하지 못했습니다. 폴더를 다시 읽어 주세요.";
        return;
      }
      addToast(`${name} ${upload ? replace ? "업데이트" : "설치" : "복사"} 완료`, "success");
    } catch (error) {
      if (!disposed) {
        syncError = describe(error);
        await loadPlugins();
      }
    } finally {
      transfer = null;
      syncing = false;
    }
  }

  async function uninstallPlugin() {
    const name = removePlugin;
    if (!name) return;
    removePlugin = "";
    try {
      await pluginApi.uninstall(name);
      addToast(`${name} 제거 완료`, "success");
      await loadPlugins();
    } catch (error) {
      console.error("Uninstall failed:", error);
      addToast(`제거 실패 · ${error}`);
    }
  }

  async function toggleEnabled(name: string, enable: boolean) {
    try {
      if (enable) {
        await pluginApi.enable(name);
        addToast(`${name} 사용 설정을 켰습니다.`, "success");
      } else {
        await pluginApi.disable(name);
        addToast(`${name} 사용 설정을 껐습니다.`, "info");
      }
      await loadPlugins();
    } catch (error) {
      // The disabled marker may already be in place when scheduler cleanup fails.
      if (!disposed) await loadPlugins();
      console.error("Toggle failed:", error);
      addToast(`사용 설정 변경 실패 · ${error}`);
    }
  }

  let fastPathRunning = false;

  async function openManualInput(plugin: PluginInfo, action: Manual) {
    // Listeners live on this panel (onMount), so the fast-path is safe.
    if (action.input.length === 0 && !(site.remote && action.prepare_on_pc)) {
      if (fastPathRunning) return; // 같은 트리거 연타로 동시 실행 방지
      fastPathRunning = true;
      progress = null;
      prompt = null;
      try {
        const inputJson = JSON.stringify({ trigger: "manual", action_id: action.id });
        const result: PluginResult = await pluginApi.run(plugin.manifest.name, inputJson);
        if (result.success) {
          addToast(result.message ?? "플러그인을 실행했습니다.", "success");
        } else {
          addToast(result.error ?? "플러그인 실행에 실패했습니다.");
        }
        if (disposed) return;
        dispatchPluginActions(result.actions, {
          refreshList,
          onShowResult: handleShowResult,
          onDownloadFiles: handleDownloadFiles,
        });
      } catch (error) {
        console.error("Plugin execution failed:", error);
        addToast("플러그인 실행 실패 · " + error);
      } finally {
        fastPathRunning = false;
        progress = null;
        prompt = null;
      }
      return;
    }
    selectedPlugin = plugin;
    selectedAction = action;
    showInputPopup = true;
  }

  async function toggleCron(name: string, id: string, enable: boolean) {
    if (pendingCron || !site.capabilities.cron || cronError) return;
    pendingCron = true;
    try {
      if (enable) await pluginApi.register(name, id);
      else await pluginApi.unregister(name, id);
      if (!disposed) {
        const registered = await pluginApi.crons();
        if (!disposed) cronEnabled = new Set(registered);
      }
    } catch (error) {
      if (!disposed) {
        addToast("예약 변경 실패 · " + error);
        await loadPlugins();
      }
    } finally {
      pendingCron = false;
    }
  }

  async function openInEditor(name: string) {
    try {
      await invoke("open_plugin_in_editor", { localPath, name });
    } catch (error) {
      addToast(`편집기를 열지 못했습니다. ${error}`);
    }
  }

  function handleShowResult(title: string, body: string, pages?: any[]) {
    resultTitle = title;
    resultBody = body;
    resultPages = pages ?? [];
    showResultPopup = true;
  }

  function handleDownloadFiles(items: DownloadItem[]) {
    downloadItems = items;
    showDownloadPopup = true;
  }
</script>

{#if show}
<div class="plugin-pane" role="tabpanel" aria-label="플러그인" hidden={!active} aria-busy={isLoading}>
  <h2>플러그인</h2>

  <!-- Local path 입력 -->
  <div class="flex gap-2">
    <input aria-label="플러그인 원본 폴더" disabled={syncing}
      type="text"
      class="flex-1 min-w-0 px-2 py-1"
      bind:value={localPath}
      placeholder="/path/to/local/plugins"
      on:change={() => { saveLocalPath(); loadPlugins(); }}
    />
    <button
      class="btn-primary"
      disabled={syncing} on:click={() => { syncError = ""; saveLocalPath(); loadPlugins(); }}
    >폴더 읽기</button>
  </div>

  {#if loadError}<p role="alert">{loadError}</p>{/if}
  {#if syncError}<p role="alert">{syncError}</p>{/if}
  {#if syncing}<p role="status">플러그인 파일을 비교하고 있습니다…</p>{/if}
  {#if cronError}
    <p role="alert">예약 상태를 읽을 수 없습니다. {cronError}</p>
  {:else if !site.remote}
    <p class="text-xs opacity-80">이 PC에서 직접 실행합니다. 신뢰하는 플러그인만 설치하세요. 로컬 실행에는 Python 3이 필요하며 예약과 파일 훅은 실행하지 않습니다.</p>
  {:else if !site.capabilities.cron}
    <p class="text-xs opacity-80">예약 실행에는 서버의 crontab, flock, Python 3.8 이상이 필요합니다. 수동 실행은 별도로 사용할 수 있습니다.</p>
  {/if}

  <!-- 플러그인 검색 -->
  {#if plugins.length > 0}
    <input
      type="text"
      aria-label="플러그인 검색" class="w-full px-2 py-1"
      bind:value={searchQuery}
      placeholder="플러그인 검색"
    />
  {/if}

  <!-- 플러그인 리스트 -->
  {#if isLoading && !plugins.length}
    <p role="status">플러그인을 불러오는 중…</p>
  {:else if plugins.length === 0}
    <p class="text-muted-2">플러그인을 찾지 못했습니다.</p>
  {:else if filteredPlugins.length === 0}
    <p class="text-muted-2">검색 결과가 없습니다.</p>
  {:else}
    <div class="space-y-3 plugin-list">
      {#each filteredPlugins as p}
        <div class="plugin-card" class:plugin-active={p.installed && p.enabled}>
          <!-- 헤더: 이름 + 상태 뱃지 -->
          <div class="flex justify-between items-center gap-1 flex-wrap">
            <div>
              <span class="font-medium">{p.manifest.name}</span>
              <span class="text-xs text-muted-2 ml-1">v{p.manifest.version}</span>
            </div>
            <div class="flex gap-1">
              <span class="sync-status" class:synced={p.synced} class:sync-warn={p.installed && p.local && !p.synced}>
                {syncLabel(p)}
              </span>
            </div>
          </div>

          <p class="text-xs text-muted-2 mt-1">{p.manifest.description}</p>

          <!-- 액션 버튼 -->
          <div class="flex justify-between items-center gap-1 flex-wrap mt-2">
            <div class="flex gap-1.5 items-center flex-wrap">
              {#if p.local && !p.installed}
                <button class="text-xs px-2 py-1 btn-primary"
                  disabled={syncing || isLoading} on:click={() => prepareSync(p.manifest.name, true)}>설치</button>
              {/if}
              {#if p.installed}
                <button
                  class="toggle-btn" aria-label={p.manifest.name + " 사용"} aria-pressed={p.enabled}
                  class:toggle-on={p.enabled}
                  title={p.enabled ? "사용 중지" : "사용 설정"}
                  on:click={() => toggleEnabled(p.manifest.name, !p.enabled)}
                ><span class="toggle-dot"></span></button>
                <button class="text-xs px-2 py-1 text-danger"
                  on:click={() => removePlugin = p.manifest.name}>제거</button>
              {/if}
            </div>
            <div class="flex gap-1 items-center">
              {#if p.local && p.installed && localPath}
                <button class="icon-btn" title={site.remote ? "서버에 업로드" : "설치본 업데이트"}
                  disabled={syncing || isLoading} on:click={() => prepareSync(p.manifest.name, true)}
                ><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/>
                </svg></button>
              {/if}
              {#if p.installed && localPath}
                <button class="icon-btn" title={site.remote ? "서버에서 다운로드" : "설치본을 원본 폴더로 복사"}
                  disabled={syncing || isLoading} on:click={() => prepareSync(p.manifest.name, false)}
                ><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
                </svg></button>
              {/if}
              {#if p.local && localPath}
                <button class="icon-btn" title="VS Code에서 열기"
                  on:click={() => openInEditor(p.manifest.name)}
                ><svg width="14" height="14" viewBox="0 0 100 100" fill="none" xmlns="http://www.w3.org/2000/svg">
                  <mask id="m-{p.manifest.name}" style="mask-type: alpha" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="100">
                    <path fill-rule="evenodd" clip-rule="evenodd" d="M70.9119 99.3171C72.4869 99.9307 74.2828 99.8914 75.8725 99.1264L96.4608 89.2197C98.6242 88.1787 100 85.9892 100 83.5872V16.4133C100 14.0113 98.6242 11.8218 96.4608 10.7808L75.8725 0.874054C73.7862 -0.130386 71.3446 0.11025 69.5135 1.44315L29.2715 33.0719L12.1227 19.8564C10.5077 18.5823 8.21637 18.6902 6.72622 20.1132L1.29044 25.3263C-0.429983 26.9674 -0.430892 29.7481 1.28853 31.3904L16.1318 45.2548L1.28853 59.1192C-0.430892 60.7616 -0.429983 63.5765 1.29044 65.2176L6.72622 70.4307C8.21637 71.8537 10.5077 71.9273 12.1227 70.6532L29.2715 57.4377L69.5135 89.0665C69.9254 89.4142 70.4013 89.6771 70.9119 89.8405V99.3171ZM75.0152 27.2989L45.1091 50.2548L75.0152 73.2107V27.2989Z" fill="white"/>
                  </mask>
                  <g mask="url(#m-{p.manifest.name})">
                    <path d="M96.4614 10.7962L75.8569 0.875542C73.4719 -0.272773 70.6217 0.211611 68.75 2.08333L1.29688 59.1684C-0.390625 60.7893 -0.390625 63.5765 1.29688 65.2176L6.71875 70.4307C8.1875 71.8537 10.5 71.9273 12.0938 70.6532L93.75 8.33333C96.875 5.83333 100 7.5 100 11.6667V11.4133C100 9.01128 98.6243 6.82178 96.4614 5.78076L96.4614 10.7962Z" fill="#0065A9"/>
                    <g filter="url(#f1-{p.manifest.name})">
                      <path d="M96.4614 89.2038L75.8569 99.1245C73.4719 100.273 70.6217 99.7884 68.75 97.9167L1.29688 40.8316C-0.390625 39.2107 -0.390625 36.4235 1.29688 34.7824L6.71875 29.5693C8.1875 28.1463 10.5 28.0727 12.0938 29.3468L93.75 91.6667C96.875 94.1667 100 92.5 100 88.3333V88.5867C100 90.9887 98.6243 93.1782 96.4614 94.2192L96.4614 89.2038Z" fill="#007ACC"/>
                    </g>
                    <g filter="url(#f2-{p.manifest.name})">
                      <path d="M75.8578 99.1263C73.4721 100.274 70.6219 99.7885 68.75 97.9166C71.875 100.417 75 98.75 75 94.5833V5.41663C75 1.24996 71.875 -0.416707 68.75 2.08329C70.6219 0.211576 73.4721 -0.273394 75.8578 0.874641L96.4566 10.7813C98.6195 11.8224 100 14.0119 100 16.4139V83.5861C100 85.9881 98.6195 88.1776 96.4566 89.2187L75.8578 99.1263Z" fill="#1F9CF0"/>
                    </g>
                    <rect opacity="0.25" fill="url(#p0-{p.manifest.name})" width="100" height="100"/>
                  </g>
                  <defs>
                    <filter id="f1-{p.manifest.name}" x="-8.4" y="15.1" width="116.8" height="92.8" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB">
                      <feFlood flood-opacity="0" result="bg"/><feBlend in="SourceGraphic" in2="bg"/><feGaussianBlur stdDeviation="4.17"/>
                    </filter>
                    <filter id="f2-{p.manifest.name}" x="60.4" y="-8.6" width="48" height="117.1" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB">
                      <feFlood flood-opacity="0" result="bg"/><feBlend in="SourceGraphic" in2="bg"/><feGaussianBlur stdDeviation="4.17"/>
                    </filter>
                    <linearGradient id="p0-{p.manifest.name}" x1="50" y1="0" x2="50" y2="100" gradientUnits="userSpaceOnUse">
                      <stop stop-color="white"/><stop offset="1" stop-opacity="0"/>
                    </linearGradient>
                  </defs>
                </svg></button>
              {/if}
            </div>
          </div>

          <!-- Trigger별 컨트롤 (installed + enabled만) -->
          {#if p.installed && p.enabled}
            <div class="trigger-list">
              {#each p.manifest.triggers as trigger}
                {#if trigger.type === "manual"}
                  <button
                    class="text-xs px-2 py-1 rounded"
                    on:click={() => openManualInput(p, trigger.content)}
                  >{trigger.content.label}</button>
                {:else if trigger.type === "cron"}
                  {@const key = trigger.content.id ?? trigger.content.label}
                  {@const enabled = scheduled(cronEnabled, p.manifest.name, key, trigger.content.label)}
                  <div class="flex items-center justify-between text-xs">
                    <span class="opacity-60">{trigger.content.label} ({trigger.content.schedule})</span>
                    <button class="toggle-btn" role="switch" aria-label={trigger.content.label}
                      aria-checked={enabled} class:toggle-on={enabled}
                      disabled={!site.capabilities.cron || pendingCron || !!cronError}
                      title={!site.capabilities.cron ? "이 연결은 예약을 지원하지 않습니다" : enabled ? "예약 해제" : "예약 등록"}
                      on:click={() => toggleCron(p.manifest.name, key, !enabled)}
                    ><span class="toggle-dot"></span></button>
                  </div>
                {:else if trigger.type === "hook"}
                  <div class="text-xs text-muted-2">자동 실행 · {trigger.content.event}</div>
                {/if}
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

</div>
{/if}

{#if transfer?.replace}
  <ConfirmModal title={transfer.upload ? site.remote ? "서버에 업로드" : "설치본 업데이트" : "원본에 복사"}
    target={transfer.name}
    message={transfer.upload
      ? "PC 원본으로 현재 사이트의 설치본을 교체합니다. 원본에서 삭제된 파일도 반영합니다. 숨김 파일과 사용 설정은 그대로 둡니다."
      : "설치본으로 PC 원본을 교체합니다. 설치본에 없는 파일도 삭제됩니다. 숨김 파일은 그대로 둡니다."}
    danger busy={syncing} confirmLabel={transfer.upload ? "업데이트" : "복사"}
    on:confirm={synchronize} on:cancel={() => transfer = null}/>
{/if}
{#if removePlugin}
  <ConfirmModal title="플러그인 제거" message="현재 사이트에서 이 플러그인을 제거할까요?"
    target={removePlugin} danger confirmLabel="제거"
    on:confirm={uninstallPlugin} on:cancel={() => removePlugin = ""}/>
{/if}

<PluginInputPopup
  show={showInputPopup}
  plugin={selectedPlugin?.manifest ?? null}
  inputFields={selectedAction?.input ?? []}
  actionId={selectedAction?.id}
  actionLabel={selectedAction?.label}
  allowPrepare={!!selectedAction?.prepare_on_pc && site.remote}
  source={selectedPlugin?.local ? localPath : ""}
  onClose={() => { showInputPopup = false; }}
  onComplete={() => { progress = null; prompt = null; }}
  onShowResult={handleShowResult}
  onDownloadFiles={handleDownloadFiles}
/>

<PluginResultPopup
  show={showResultPopup}
  title={resultTitle}
  body={resultBody}
  pages={resultPages}
  onClose={() => { showResultPopup = false; }}
/>

<PluginDownloadPopup
  show={showDownloadPopup}
  items={downloadItems}
  onClose={() => { showDownloadPopup = false; }}
/>

<PluginProgressModal {progress} />
<PluginPromptModal {prompt} on:respond={onPromptRespond} on:cancel={onPromptCancel} />

<style>
  .plugin-pane { width:min(900px,100%); margin:0 auto; padding:18px 20px; display:flex; flex-direction:column; flex:1; min-height:0; gap:12px; font-size:13px; overflow:auto; }
  .plugin-pane[hidden] { display:none; }
  .plugin-pane h2 { font-size:17px; font-weight:600; }
  .plugin-list { flex:1; min-height:160px; overflow:auto; padding-right:4px; }
  .plugin-card {
    padding: 0.75rem;
    border-radius: 0.375rem;
    background-color: var(--sidebar-bg-color);
    border: 1px solid var(--border-color);
    transition: border-color 0.2s;
  }
  .plugin-card.plugin-active {
    border-color: var(--active-border-color);
  }

  .icon-btn {
    padding:0;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border-radius: 0.25rem;
    border: 1px solid var(--border-color);
    background: none;
    cursor: pointer;
    opacity: 0.7;
  }
  .icon-btn:hover {
    opacity: 1;
    background-color: var(--button-active-bg-color);
  }

  .trigger-list { display:flex; flex-wrap:wrap; gap:6px; margin-top:10px; }
  .trigger-list > div { flex-basis:100%; }
  .toggle-btn {
    position: relative;
    width: 32px;
    height: 18px;
    border-radius: 9px;
    border: none;
    background-color: var(--toggle-off-bg);
    cursor: pointer;
    padding: 0;
    transition: background-color 0.2s;
  }
  .toggle-btn.toggle-on {
    background-color: var(--toggle-on-bg);
  }
  .toggle-dot {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: white;
    transition: transform 0.2s;
  }
  .toggle-btn.toggle-on .toggle-dot {
    transform: translateX(14px);
  }

  .sync-status { font-size:11px; border:1px solid var(--border-color); border-radius:4px; padding:1px 6px; color:var(--reverse-third-color); }
  .synced { color:var(--badge-server-text); background:var(--badge-server-bg); border-color:transparent; }
  .sync-warn { color:var(--sync-warn-color); }
  [role=alert] { color:var(--danger-color); overflow-wrap:anywhere; }
</style>
