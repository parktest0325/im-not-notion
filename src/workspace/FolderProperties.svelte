<script lang="ts">
  // B161, B162, B163, B189. The document editor stays open while the directory is edited.
  import { onMount, tick } from "svelte";
  import { Folder, LockKeyhole, EyeOff, Globe } from "lucide-svelte";
  import { addToast, relativeFilePath, selectedCursor } from "../stores";
  import Popup from "../component/Popup.svelte";
  import FolderSummary from "./FolderSummary.svelte";
  import { session } from "./session";
  import { describe, conflict, relative } from "./api";
  import { folderValues, saveFolderValues, folderSource, folderScope, type FolderValues } from "./folderProperties";
  import { FolderField, type FolderDocument } from "../types/generated";

  export let directory: string;
  export let close: () => void;
  export let saved: (path: string) => Promise<void>;
  const { api, site, tree, tabs, dirty, current } = session();
  const name = directory.split("/").pop() || site.content_dir;
  const path = tree.folderFile(directory);
  const spec = site.capabilities.folder!;
  $: editingSource = $dirty && $current?.path === relative(path);
  let loading = false;
  let saving = false;
  let error = "";
  let stale = false;
  let doc: FolderDocument | null = null;
  let source = "";
  let values: FolderValues = {title: "", description: "", weight: undefined, visibility: "public"};
  function openSource() {
    close();
    tree.reveal(path);
    selectedCursor.set(tree.cursorFor(path));
    relativeFilePath.set(path);
    tabs.select(null);
  }
  let first: HTMLInputElement | undefined;
  let active = true;
  const labels = { public: "공개", private: "비공개", draft: "초안" };
  const choices = ["public", "private", "draft"] as const;
  const details = {
    public: "하위 글마다 설정한 공개 범위를 따릅니다.",
    private: "모든 하위 글을 메뉴·목록·검색·RSS에서 숨깁니다. 글 주소를 아는 사람은 열 수 있습니다.",
    draft: "하위 글의 주소로 직접 접속해도 404가 표시됩니다.",
  };
  $: effective = folderScope(doc?.inherited ?? "public", values.visibility);

  onMount(() => {
    void load();
    return () => { active = false; };
  });

  async function load() {
    loading = true;
    doc = null;
    error = "";
    stale = false;
    try {
      const result = await api.folder(directory);
      source = folderSource(result);
      values = folderValues(source, result.fields);
      doc = result;
    } catch (e) {
      error = describe(e);
    } finally {
      loading = false;
      await tick();
      if (active) first?.focus();
    }
  }

  async function save() {
    if (!doc || loading || saving || stale || editingSource) return;
    saving = true;
    error = "";
    try {
      const text = saveFolderValues(source, values, doc.fields);
      await tree.saveFolder(directory, doc.revision, text);
      await saved(path);
      if (!active) return;
      addToast(name + " 폴더 속성을 저장했습니다.", "success");
      close();
    } catch (e) {
      stale = conflict(e);
      error = stale ? "폴더 또는 상위 설정이 바뀌었습니다. 다시 불러온 뒤 수정하세요." : describe(e);
    } finally {
      saving = false;
    }
  }
</script>

<Popup title="폴더 속성" width="460px" isLoading={loading} busy={saving} closePopup={close}>
  <svelte:fragment slot="leading"><Folder size={16} /></svelte:fragment>
  <p class="path">{[site.content_dir, directory].filter(Boolean).join("/")}/<strong>{spec.filename}</strong></p>
  {#if doc || (error && !loading)}
    <FolderSummary {directory} effective={doc ? effective : undefined}/>
  {/if}
  {#if doc}
    <form id="folder-properties" on:submit|preventDefault={save}>
      {#if doc.fields.includes(FolderField.Title) || doc.fields.includes(FolderField.Weight)}
        <div class="row">
          {#if doc.fields.includes(FolderField.Title)}
            <label>표시 이름<input bind:this={first} bind:value={values.title} placeholder={name} /></label>
          {/if}
          {#if doc.fields.includes(FolderField.Weight)}
            <label>순서<input type="number" step="1" min="-2147483648" max="2147483647" bind:value={values.weight} placeholder="0" /></label>
          {/if}
        </div>
        {#if spec.page}
          <p>폴더 소개 페이지의 제목과 정렬 순서입니다. 블로그에 표시되는 방식은 테마에 따라 달라집니다.</p>
        {:else if site.capabilities.folder_navigation}
          <p>블로그와 탐색기에서 작은 숫자부터 표시합니다. 0과 빈칸은 맨 뒤에 두고, 순서가 같으면 표시 이름으로 정렬합니다.</p>
        {:else}
          <p>현재 테마는 카테고리 메뉴를 사용합니다. 이름과 순서는 테마에서 폴더 메뉴를 켜면 표시됩니다.</p>
        {/if}
      {/if}
      {#if doc.fields.includes(FolderField.Description)}
        <label>설명<textarea bind:value={values.description} rows="2" placeholder="폴더 제목 아래에 표시할 설명"></textarea></label>
      {/if}
      {#if doc.fields.includes(FolderField.Draft)}
        <label class="draft"><input type="checkbox" bind:checked={values.draft} />초안</label>
        <p>이 페이지의 초안 설정만 바꿉니다. 하위 글의 속성은 수정하지 않습니다.</p>
      {/if}
      {#if doc.fields.includes(FolderField.Visibility)}
        <fieldset>
          <legend>공개 범위</legend>
          <div class="scope">
            {#each choices as option}
              <button type="button" aria-pressed={values.visibility === option}
                on:click={() => values.visibility = option}>
                {#if option === "public"}<Globe size={14}/>공개
                {:else if option === "private"}<EyeOff size={14}/>비공개
                {:else}<LockKeyhole size={14}/>초안{/if}
              </button>
            {/each}
          </div>
        </fieldset>
        <div class="note" role="status">
          {#if effective !== values.visibility}
            <strong>상위 폴더 설정에 따라 {labels[effective]} 상태가 적용됩니다.</strong>
          {/if}
          <p>{details[effective]}</p>
          <p>글별 공개 범위와 비밀번호는 그대로 유지됩니다.</p>
        </div>
      {/if}
    </form>
  {/if}
  {#if editingSource}<p role="alert">편집 중인 원문을 먼저 저장하세요.</p>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
  <svelte:fragment slot="actions">
    {#if doc?.text !== undefined || (!doc && error)}
      <button type="button" class="source" disabled={saving} on:click={openSource}>원문 열기</button>
    {/if}
    <button type="button" disabled={saving} on:click={close}>취소</button>
    {#if stale || !doc}
      <button type="button" class="btn-primary" on:click={load}>다시 불러오기</button>
    {:else}
      <button type="submit" class="btn-primary" form="folder-properties" disabled={saving || editingSource}>{saving ? "저장 중…" : "저장"}</button>
    {/if}
  </svelte:fragment>
</Popup>

<style>
  form { display:grid; gap:12px; }
  .row { display:grid; grid-template-columns:minmax(0, 1fr) 125px; gap:12px; }
  label, legend { display:block; font-weight:550; }
  fieldset { padding:0; margin:0; min-width:0; border:0; }
  input, textarea {
    box-sizing:border-box; display:block; margin-top:5px; width:100%; padding:6px 8px;
    font:inherit; font-weight:400; background:var(--input-bg-color); color:inherit;
    border:1px solid var(--border-color); border-radius:3px;
  }
  .draft { display:flex; align-items:center; gap:6px; }
  .draft input { width:auto; margin:0; }
  .source { margin-right:auto; }
  textarea { resize:vertical; min-height:52px; }
  .path, p { margin:0; color:var(--text-color); font-size:12px; overflow-wrap:anywhere; }
  .row + p { margin-top:-6px; }
  .path { font-family:Consolas, monospace; }
  strong { color:var(--reverse-primary-color); }
  .scope { margin-top:6px; display:flex; gap:5px; }
  .scope button { display:flex; flex:1; gap:6px; justify-content:center; align-items:center; padding:6px; border:1px solid var(--border-color); border-radius:3px; color:inherit; }
  .scope button[aria-pressed="true"] { border-color:var(--accent-color); color:var(--accent-strong); background:var(--accent-tint); }
  .scope button:hover { background:var(--input-bg-color); }
  .note { padding:10px; background:var(--secondary-color); border-radius:3px; font-size:12px; }
  .note p + p, .note strong + p { margin-top:5px; }
  p[role=alert] { color:var(--error-color); }
</style>
