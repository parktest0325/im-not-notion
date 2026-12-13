<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { open as openBrowser } from "@tauri-apps/plugin-shell";
  import { ArrowRight, ExternalLink, FolderOpen, Server, Settings, SunMoon } from "lucide-svelte";
  import type { OpenedWorkspace, SavedSite } from "../types/generated";
  import { cycleTheme } from "../theme";
  import Logo from "../resource/LogoSVG.svelte";
  import Toast from "../component/Toast.svelte";
  import SettingsPopup from "../sidebar/SettingsPopup.svelte";
  import { describe } from "./api";
  import type App from "../App.svelte";

  let entries: SavedSite[] = [];
  let loaded = false;
  $: preview = !!entries[0]?.preview_url;
  let Editor: typeof App;
  let local = "";
  let config = "";
  let busy = true;
  let error = "";
  let managing = false;
  let changed = false;
  let opened: OpenedWorkspace | null = null;

  onMount(() => { refresh(true); });

  function leave(settingsRequested: boolean) {
    opened = null;
    managing = settingsRequested;
    error = "";
  }

  async function run(task: () => Promise<void>) {
    busy = true;
    error = "";
    try { await task(); }
    catch (e) { error = describe(e); }
    finally { busy = false; }
  }

  async function connect(serverId: string) {
    // CMS-03. Only the backend knows how the selected server stores posts.
    Editor = (await import("../App.svelte")).default;
    opened = await invoke<OpenedWorkspace>("workspace_open_server", { serverId });
    entries = entries.map(entry => ({ ...entry, recent: entry.id === serverId }));
  }

  function viewSite(entry: SavedSite) {
    const url = entry.preview_url;
    if (url) return run(() => openBrowser(url));
  }

  function refresh(resume: boolean) {
    return run(async () => {
      entries = await invoke<SavedSite[]>("workspace_sites");
      loaded = true;
      const recent = entries.find(entry => entry.recent);
      if (resume && recent) await connect(recent.id);
    });
  }

  function closeSettings() {
    managing = false;
    refresh(changed);
    changed = false;
  }

  async function browse() {
    try {
      const selected = await open({ directory: true, multiple: false, title: "로컬 작업 폴더 선택" });
      if (typeof selected === "string") { local = selected; error = ""; }
    } catch (e) { error = describe(e); }
  }

  function openLocal() {
    if (busy || !local) return;
    return run(async () => {
      Editor = (await import("../App.svelte")).default;
      opened = await invoke<OpenedWorkspace>("workspace_open_local", { root: local.trim(), config: config.trim() || null });
    });
  }
</script>

{#if opened}
  {#key opened.site.id}
    <svelte:component this={Editor} {opened} {leave} server={entries.find(entry => entry.id === opened?.site.server_id)} />
  {/key}
{:else}
  <main class="launcher">
    <section class="opening">
      <header>
        <Logo />
        <button class="icon" on:click={cycleTheme} title="테마 변경" aria-label="테마 변경"><SunMoon size={18}/></button>
      </header>
      <div class="body">
        <div class="title">
          <h1>{preview ? "로컬 테스트 서버" : "블로그 서버"}</h1>
          {#if loaded && !preview}
            <button disabled={busy} on:click={() => { managing = true; }}><Settings size={15}/>서버 설정</button>
          {/if}
        </div>
        {#if busy}
          <p role="status">연결 정보를 확인하는 중…</p>
        {:else if !loaded}
          <button on:click={() => refresh(true)}>설정 다시 읽기</button>
        {:else if preview}
          <!-- B44. Only the portable editor receives loopback addresses. -->
          <p class="intro">서버를 열어 글을 편집하세요. 두 서버의 글은 각각 저장됩니다.</p>
          {#each entries as entry}
            <div class="test-entry">
              <button class="entry" on:click={() => run(() => connect(entry.id))}>
                <Server size={18}/>
                <span>{entry.name}<small>{entry.preview_url}</small></span>
                편집 <ArrowRight size={15}/>
              </button>
              <button class="browse" aria-label={entry.name + " 사이트 보기"}
                on:click={() => viewSite(entry)}>
                <ExternalLink size={14}/>사이트 보기
              </button>
            </div>
          {/each}
        {:else if entries.length}
          {#each entries as entry}
            <button class="entry" on:click={() => run(() => connect(entry.id))}>
              <Server size={18}/>
              <span>{entry.name}</span>
              {#if entry.recent}<small>최근 사용</small>{/if}
              <ArrowRight size={16}/>
            </button>
          {/each}
        {:else}
          <p>서버 설정에서 SSH 서버를 등록하고 사이트를 연결하세요.</p>
        {/if}
        {#if error}<div role="alert">{error}</div>{/if}
        {#if loaded && !preview}
        <form on:submit|preventDefault={openLocal}>
          <label for="folder">로컬 폴더 열기</label>
          <div class="pick">
            <input id="folder" required bind:value={local} placeholder="사이트 루트 또는 Markdown 폴더" />
            <button type="button" disabled={busy} on:click={browse}><FolderOpen size={16}/>찾기</button>
            <button class="submit" disabled={busy || !local.trim()}>열기</button>
          </div>
          <details>
            <summary>다른 설정 파일 사용</summary>
            <input bind:value={config} aria-label="설정 파일" placeholder="폴더 기준 상대경로 (예시 docs/preview.toml)" />
          </details>
        </form>
        {/if}
      </div>
    </section>
  </main>
  {#if managing}
    <SettingsPopup show closeSettings={closeSettings} onServerSwitch={() => { changed = true; }}/>
  {/if}
  <Toast />
{/if}

<style>
  .launcher { display:grid; min-height:100vh; align-items:center; padding:24px; background:var(--secondary-color); color:var(--reverse-primary-color); }
  .opening { width:min(100%, 610px); margin:auto; background:var(--input-bg-color); border:1px solid var(--border-color); border-radius:16px; box-shadow:0 14px 48px #132d410b; }
  header,button,.pick,.title { display:flex; align-items:center; gap:8px; }
  header { padding:19px 26px; justify-content:space-between; border-bottom:1px solid var(--border-color); }
  .title { justify-content:space-between; margin-bottom:18px; }
  button { padding:8px 12px; font-size:13px; line-height:20px; font-weight:550; border-radius:7px; white-space:nowrap; }
  button:disabled { cursor:default; opacity:.55; }
  .icon { padding:6px; background:transparent; border-color:transparent; }
  .entry { width:100%; margin-top:8px; gap:12px; padding:13px 15px; background:var(--primary-color); }
  .entry span { flex:1; text-align:left; overflow:hidden; text-overflow:ellipsis; color:var(--reverse-primary-color); font-size:14px; }
  .intro { margin:-6px 0 20px; line-height:1.65; }
  .test-entry { display:flex; align-items:stretch; gap:8px; margin-top:10px; }
  .test-entry .entry { flex:1; min-width:0; margin:0; }
  .test-entry small { display:block; overflow:hidden; text-overflow:ellipsis; font-family:var(--font-mono); }
  .browse { gap:7px; color:var(--accent-strong); }
  @media (max-width:470px) {
    .test-entry { flex-direction:column; gap:4px; margin-top:16px; }
    .browse { justify-content:center; }
  }
  .entry:hover,.icon:hover { background:var(--accent-tint); color:var(--accent-strong); }
  .body { padding:27px; }
  h1 { font-size:21px; font-weight:700; letter-spacing:-.03em; }
  p,small,summary { font-size:13px; color:var(--text-color); }
  small { font-weight:400; font-size:12px; }
  form { border-top:1px solid var(--border-color); margin-top:26px; padding-top:22px; }
  label { display:block; font-size:14px; font-weight:600; margin:0 0 9px; }
  input { width:100%; min-width:0; background:var(--input-bg-color); padding:9px 11px; color:var(--reverse-primary-color); border:1px solid var(--border-color); border-radius:7px; }
  summary { margin:12px 0 0; cursor:pointer; font-size:12px; }
  details input { margin-top:8px; }
  .submit { background:#0f766e; border-color:transparent; color:white; padding:9px 18px; }
  .submit:hover:not(:disabled) { background:#115e59; }
  [role=alert] { margin-top:14px; color:var(--error-color); overflow-wrap:anywhere; }
</style>
