<script lang="ts">
  // CMS-12, B45. Choose a transport here. Site discovery still belongs to the backend.
  import { open } from "@tauri-apps/plugin-dialog";
  import { FolderOpen } from "lucide-svelte";
  import type { ServerEntry } from "../types/generated";
  import { createDefaultSshConfig } from "../types/setting";
  import { addToast } from "../stores";
  import { describe } from "./api";

  export let entry: ServerEntry;
  export let adding: boolean;
  export let disabled: boolean;
  let reveal = false;

  function useFolder(local: boolean) {
    if (local === !!entry.local) return;
    entry = { ...entry, ssh_config: createDefaultSshConfig(),
      local: local ? { root: "", config: "", shortcuts: {} } : undefined };
  }

  async function browse() {
    try {
      const path = await open({ directory: true, multiple: false, title: "작업 폴더 선택" });
      if (entry.local && typeof path === "string") entry.local.root = path;
    } catch (e) { addToast(describe(e)); }
  }
</script>

<fieldset {disabled}>
  {#if adding}
    <label>연결 방식
      <select value={entry.local ? "folder" : "ssh"} on:change={event => useFolder(event.currentTarget.value === "folder")}>
        <option value="ssh">SSH 서버</option>
        <option value="folder">로컬 폴더</option>
      </select>
    </label>
  {/if}
  <label>연결 이름<input bind:value={entry.name} placeholder="목록에 표시할 이름" /></label>
  {#if entry.local}
    <div class="row">
      <label for="connection-root">폴더</label>
      <div class="input-row">
        <input id="connection-root" bind:value={entry.local.root} placeholder="블로그 또는 Markdown 폴더" />
        <button type="button" on:click={browse}><FolderOpen size={15}/>찾기</button>
      </div>
    </div>
    <p>사이트 설정이 없으면 Markdown으로 엽니다. 설정 파일과 미리보기 포트는 사이트 탭에서 지정할 수 있습니다.</p>
  {:else}
    <label>호스트<input bind:value={entry.ssh_config.host} placeholder="서버 도메인 또는 IP" /></label>
    <label>포트<input inputmode="numeric" bind:value={entry.ssh_config.port} placeholder="22" /></label>
    <label>사용자 이름<input autocomplete="off" bind:value={entry.ssh_config.username}/></label>
    <div class="row">
      <label for="connection-password">비밀번호</label>
      <div class="input-row">
        {#if reveal}
          <input id="connection-password" bind:value={entry.ssh_config.password} autocomplete="off" />
        {:else}
          <input id="connection-password" type="password" bind:value={entry.ssh_config.password} autocomplete="off" />
        {/if}
        <button type="button" on:click={() => reveal = !reveal}>{reveal ? "숨기기" : "보기"}</button>
      </div>
    </div>
    <p>사이트 탭을 열면 연결 정보를 저장하고 SSH로 로그인합니다.</p>
  {/if}
</fieldset>

<style>
  fieldset { display:grid; gap:10px; min-width:0; padding:2px; }
  fieldset > label,.row { display:grid; grid-template-columns:104px minmax(0,1fr); align-items:center; gap:10px; }
  label { font-size:13px; font-weight:500; }
  .input-row,button { display:flex; gap:6px; align-items:center; min-width:0; }
  button { flex-shrink:0; padding:9px 12px; font-size:13px; }
  input,select { min-width:0; width:100%; padding:8px 10px; font-weight:400; font-size:13px; color:var(--reverse-primary-color); border:1px solid var(--border-color); background:var(--input-bg-color); border-radius:6px; }
  p { font-size:12px; color:var(--text-color); line-height:1.55; }
</style>
