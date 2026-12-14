<script lang="ts">
  import { Check, Circle, CircleAlert, LoaderCircle, X } from "lucide-svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { AppConfig, PrerequisiteResult } from "../types/setting";

  export let config: AppConfig;
  export let isSetupRunning: boolean = false;

  type StepStatus = "pending" | "running" | "done" | "error" | "warn";
  interface Step {
    label: string;
    status: StepStatus;
    message: string;
  }

  type Mode = "idle" | "new_site_form" | "new_site_running";

  let mode: Mode = "idle";
  let steps: Step[] = [];
  let errorMessage: string = "";
  let successMessage: string = "";

  // New Site form inputs
  let hugoVersion: string = "latest";
  let themeUrl: string = "https://github.com/theNewDynamic/gohugo-theme-ananke.git";

  function resetState() {
    mode = "idle";
    steps = [];
    errorMessage = "";
    successMessage = "";
    hugoVersion = "latest";
    themeUrl = "https://github.com/theNewDynamic/gohugo-theme-ananke.git";
    isSetupRunning = false;
  }

  function initSteps(labels: string[]): Step[] {
    return labels.map((label) => ({ label, status: "pending" as StepStatus, message: "" }));
  }

  function updateStep(index: number, status: StepStatus, message: string = "") {
    steps[index].status = status;
    steps[index].message = message;
    steps = steps;
  }

  const statusIcon = { done: Check, running: LoaderCircle, pending: Circle, error: X, warn: CircleAlert };

  async function checkSshConnection(): Promise<boolean> {
    try {
      await invoke("execute_ssh", { cmd: "echo ok" });
      return true;
    } catch {
      return false;
    }
  }

  // ── New Site: show form ──
  async function showNewSiteForm() {
    errorMessage = "";
    if (!(await checkSshConnection())) {
      errorMessage = "SSH에 연결되지 않았습니다. 연결 정보를 먼저 저장하세요.";
      return;
    }
    mode = "new_site_form";
  }

  // ── New Site: run all steps ──
  async function runNewSiteSetup() {
    mode = "new_site_running";
    isSetupRunning = true;
    errorMessage = "";

    steps = initSteps([
      "필수 도구 확인",
      "Hugo 확인 및 설치",
      "사이트 생성 및 Git 초기화",
      "테마 설치",
      "경로 설정",
    ]);

    try {
      // Step 0: prerequisites
      updateStep(0, "running");
      const prereq: PrerequisiteResult = await invoke("check_prerequisites_cmd");
      if (!prereq.curl || !prereq.tar) {
        updateStep(0, "error", `설치 필요 · ${!prereq.curl ? "curl " : ""}${!prereq.tar ? "tar" : ""}`);
        errorMessage = "서버에 curl과 tar가 필요합니다.";
        return;
      }
      if (!prereq.git) {
        updateStep(0, "error", "Git을 찾지 못했습니다.");
        errorMessage = "테마 설치에는 Git이 필요합니다. 서버에 Git을 설치하세요.";
        return;
      }
      updateStep(0, "done");

      // Step 1: check / install hugo
      updateStep(1, "running");
      let hugoPath: string | null = await invoke("check_hugo_installed_cmd");
      if (!hugoPath) {
        updateStep(1, "running", "Hugo 설치 중…");
        const [os, arch]: [string, string] = await invoke("detect_server_platform_cmd");
        let version = hugoVersion.trim();
        if (version === "latest" || version === "") {
          version = await invoke("get_latest_hugo_version_cmd");
        }
        hugoPath = await invoke("install_hugo_cmd", { os, arch, version });
      }
      updateStep(1, "done", hugoPath!);

      // Step 2: create site & git init
      updateStep(2, "running");
      const [siteName, sitePath]: [string, string] = await invoke("generate_site_name_cmd");
      await invoke("create_hugo_site_cmd", { hugoCmdPath: hugoPath!, sitePath });
      await invoke("git_init_site_cmd", { sitePath });
      updateStep(2, "done", `${siteName} (${sitePath})`);

      // Step 3: install theme
      updateStep(3, "running");
      if (themeUrl.trim()) {
        const themeName: string = await invoke("install_theme_cmd", {
          themeUrl: themeUrl.trim(),
          sitePath,
        });
        updateStep(3, "done", themeName);
      } else {
        updateStep(3, "warn", "테마 주소가 없어 건너뛰었습니다.");
      }

      // Step 4: fill config
      updateStep(4, "running");
      config.cms_config.hugo_config.hugo_cmd_path = hugoPath!;
      config.cms_config.hugo_config.base_path = sitePath;
      config.cms_config.hugo_config.content_paths = ["posts"];
      config.cms_config.hugo_config.image_path = "static";
      // URL 자동 세팅: https:// + SSH host
      const activeServer = config.servers?.find(s => s.id === config.active_server);
      if (activeServer?.ssh_config?.host) {
        config.cms_config.hugo_config.url = `https://${activeServer.ssh_config.host}`;
      }
      config = config;
      updateStep(4, "done", "설정값을 입력했습니다.");

    } catch (e: unknown) {
      const failIdx = steps.findIndex((s) => s.status === "running");
      if (failIdx >= 0) updateStep(failIdx, "error", String(e));
      errorMessage = String(e);
    } finally {
      isSetupRunning = false;
    }
  }

  // ── Connect Existing Flow ──
  async function connectExisting() {
    errorMessage = "";
    successMessage = "";

    try {
      // The site tab already loaded the saved server. Validation does not write settings.
      const hugo = config.cms_config.hugo_config;
      if (!hugo.base_path || !hugo.content_paths || hugo.content_paths.length === 0) {
        errorMessage = "사이트 설정 폴더의 .inn_server_config.json과 Hugo 경로를 확인하세요.";
        return;
      }

      // Validate the existing project before saving.
      const isValid: boolean = await invoke("validate_hugo_project_cmd", { path: hugo.base_path });
      if (!isValid) {
        errorMessage = `Hugo 프로젝트를 찾을 수 없습니다. ${hugo.base_path}`;
        return;
      }

      successMessage = "사이트를 확인했습니다. 저장 후 연결을 누르세요.";
    } catch (e: unknown) {
      errorMessage = String(e);
    }
  }
</script>

<div class="setup-container">
  {#if mode === "idle"}
    <div class="setup-title">빠른 설정</div>
    <div class="button-row">
      <button class="setup-btn" on:click={showNewSiteForm}>새 사이트</button>
      <button class="setup-btn" on:click={connectExisting}>기존 사이트 확인</button>
    </div>
    {#if successMessage}
      <div class="success-box">{successMessage}</div>
    {/if}
    {#if errorMessage}
      <div class="error-box">{errorMessage}</div>
    {/if}

  {:else if mode === "new_site_form"}
    <div class="setup-title">새 사이트 설정</div>
    <div class="form-section">
      <label class="input-label" for="hugo-version-input">Hugo 버전</label>
      <input
        id="hugo-version-input"
        type="text"
        class="form-input"
        bind:value={hugoVersion}
        placeholder="latest"
      />
    </div>
    <div class="form-section">
      <label class="input-label" for="theme-url-input">테마 Git 주소 (선택)</label>
      <input
        id="theme-url-input"
        type="text"
        class="form-input"
        bind:value={themeUrl}
      />
    </div>
    <div class="button-row">
      <button class="setup-btn" on:click={runNewSiteSetup}>설정 시작</button>
      <button class="setup-btn" on:click={resetState}>취소</button>
    </div>

  {:else}
    <!-- Step list -->
    <div class="steps-list">
      {#each steps as step, i}
        <div class="step-row" class:step-done={step.status === "done"} class:step-error={step.status === "error"} class:step-warn={step.status === "warn"} class:step-running={step.status === "running"}>
          <span class="step-icon"><svelte:component this={statusIcon[step.status]} size={14}/></span>
          <span class="step-label">{step.label}</span>
          {#if step.message}
            <span class="step-message">- {step.message}</span>
          {/if}
        </div>
      {/each}
    </div>

    <!-- Error message + retry -->
    {#if errorMessage}
      <div class="error-box">{errorMessage}</div>
    {/if}

    <button class="retry-btn" on:click={resetState}>
      {errorMessage ? "다시 시도" : "뒤로"}
    </button>
  {/if}
</div>

<style>
  .setup-container {
    margin-bottom: 1rem;
    padding: 0.75rem;
    border: 1px solid var(--border-color);
    border-radius: 3px;
  }

  .setup-title {
    font-weight: bold;
    margin-bottom: 0.5rem;
    font-size: 0.9rem;
  }

  .button-row {
    display: flex;
    gap: 0.5rem;
  }

  .setup-btn {
    flex: 1;
    padding: 0.4rem 0.8rem;
    font-size: 0.85rem;
  }

  .form-section {
    margin-bottom: 0.5rem;
  }

  .form-input {
    width: 100%;
    padding: 0.4rem 0.6rem;
    font-size: 0.85rem;
    box-sizing: border-box;
  }

  .input-label {
    font-size: 0.8rem;
    margin-bottom: 0.25rem;
    display: block;
    opacity: 0.8;
  }

  .steps-list {
    margin-bottom: 0.5rem;
  }

  .step-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.2rem 0;
    font-size: 0.85rem;
  }

  .step-icon {
    width: 1.2rem;
    text-align: center;
    flex-shrink: 0;
  }

  .step-done .step-icon { color: var(--success-color); }
  .step-error .step-icon { color: var(--error-color); }
  .step-warn .step-icon { color: var(--warning-color); }
  .step-running .step-icon { color: var(--info-color); }

  .step-label {
    font-weight: 500;
  }

  .step-message {
    color: var(--reverse-secondary-color);
    opacity: 0.7;
    font-size: 0.8rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .success-box {
    color: var(--success-color);
    font-size: 0.8rem;
    padding: 0.4rem;
    margin: 0.5rem 0;
    border: 1px solid var(--success-color);
    border-radius: 0.25rem;
  }

  .error-box {
    color: var(--error-color);
    font-size: 0.8rem;
    padding: 0.4rem;
    margin: 0.5rem 0;
    border: 1px solid var(--error-color);
    border-radius: 0.25rem;
  }

  .retry-btn {
    width: 100%;
    padding: 0.4rem;
    font-size: 0.85rem;
    margin-top: 0.5rem;
  }
</style>
