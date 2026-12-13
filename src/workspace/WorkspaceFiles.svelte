<script lang="ts">
  import { registerAction, unregisterAction } from "../shortcut";
  import { onDestroy, tick } from "svelte";
  import { FilePlus, RefreshCw, FolderInput } from "lucide-svelte";
  import { selectedCursor, relativeFilePath, renameOpenTabs, addToast } from "../stores";
  import { describe, relative } from "./api";
  import { session } from "./session";
  import FileTree from "./FileTree.svelte";

  const { site, api, current, dirty, busy } = session();
  let expanded = new Set<string>();
  let version = 0;
  let dialog: HTMLDialogElement;
  let moving = false;
  let title = "";
  let path = "";
  let error = "";

  registerAction("rename", () => {
    if ($current && !dialog.open) promptPath(true);
  });
  onDestroy(() => unregisterAction("rename"));

  function openFile(file: string) {
    selectedCursor.set("/" + file);
    relativeFilePath.set("/" + file);
  }

  async function promptPath(move: boolean) {
    if ($dirty || $busy) {
      addToast("열린 글을 저장한 뒤 다시 시도하세요.", "info");
      return;
    }
    moving = move;
    title = "";
    const opened = $current?.path ?? "";
    path = move ? opened : opened.slice(0, opened.lastIndexOf("/") + 1);
    error = "";
    await tick();
    dialog.showModal();
  }

  async function submit() {
    if ($busy) return;
    const name = path.trim().endsWith(".md") ? path.trim() : path.trim() + ".md";
    const original = $current;
    if ($dirty || (moving && !original)) { error = "현재 글을 먼저 확인하세요."; return; }
    $busy = true;
    error = "";
    try {
      const result = moving && original
        ? await api.move(original, name)
        : await api.create(name, title);
      if (moving && original) renameOpenTabs("/" + original.path, "/" + result.path);
      const parts = result.path.split("/");
      for (let i = 1; i < parts.length; i++) expanded.add(parts.slice(0, i).join("/"));
      version++;
      dialog.close();
      openFile(result.path);
    } catch (e) { error = describe(e); }
    finally { $busy = false; }
  }
</script>

<div class="files">
  <header>
    <strong title={site.content_dir}>{site.content_dir || "Markdown"}</strong>
    <button title="새 글" aria-label="새 글" disabled={$busy} on:click={() => promptPath(false)}><FilePlus size={16}/></button>
    <button title="이동·이름 변경" aria-label="이동·이름 변경" disabled={!$current || $busy} on:click={() => promptPath(true)}><FolderInput size={16}/></button>
    <button title="목록 새로고침" aria-label="목록 새로고침" disabled={$busy} on:click={() => version++}><RefreshCw size={15}/></button>
  </header>
  <nav aria-label="글 목록">
    {#key version}
      <FileTree {api} selected={relative($relativeFilePath)} disabled={$busy} {openFile} bind:expanded />
    {/key}
  </nav>
</div>

<dialog bind:this={dialog} aria-label={moving ? "글 이동" : "새 글"} on:cancel={(e) => { if ($busy) e.preventDefault(); }}>
  <form on:submit|preventDefault={submit}>
    <h2>{moving ? "이동·이름 변경" : "새 글"}</h2>
    {#if !moving}<label>제목<input required bind:value={title} placeholder="글 제목" /></label>{/if}
    <label>파일 경로<input required bind:value={path} placeholder="예) rust/start.md" /></label>
    <p>{site.content_dir || "선택한 폴더"} 기준 경로입니다. 폴더는 필요한 경우 자동으로 만듭니다.</p>
    {#if error}<p role="alert">{error}</p>{/if}
    <footer>
      <button type="button" disabled={$busy} on:click={() => dialog.close()}>취소</button>
      <button class="btn-primary" disabled={$busy || !path.trim() || (!moving && !title.trim())}>{moving ? "이동" : "만들기"}</button>
    </footer>
  </form>
</dialog>

<style>
  .files { display:flex; flex-direction:column; flex:1; min-height:0; min-width:250px; padding:8px 12px; }
  header,footer { display:flex; gap:5px; align-items:center; }
  header { margin:0 3px 10px; }
  strong { flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  header button { padding:7px; }
  nav { min-height:0; overflow:auto; }
  button:disabled { opacity:.45; cursor:default; }
  dialog { margin:auto; width:min(430px,90vw); color:var(--reverse-primary-color); background:var(--input-bg-color); border-radius:12px; padding:24px; border:1px solid var(--border-color); }
  dialog::backdrop { background:#09152270; }
  h2 { font-size:18px; font-weight:650; }
  label { display:block; margin:15px 0 7px; font-weight:550; }
  input { display:block; margin-top:6px; width:100%; padding:9px; font-weight:400; background:var(--primary-color); }
  p { font-size:12px; color:var(--text-color); overflow-wrap:anywhere; }
  p[role=alert] { margin:12px 0; color:var(--error-color); }
  footer { margin-top:20px; justify-content:flex-end; gap:8px; }
</style>
