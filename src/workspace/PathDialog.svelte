<script lang="ts">
  // B47. Creation and direct path moves share the same actions as the tree and drag-and-drop.
  import { resetSelection } from "../sidebar/treeSelection";
  import Popup from "../component/Popup.svelte";
  import { describe, relative } from "./api";
  import { session } from "./session";
  import FolderPrefix from "./FolderPrefix.svelte";
  import { newPost } from "./newPost";
  export let onFileCreated: () => void;
  const { site, busy, tree } = session();
  let show = false;
  let action: "file" | "directory" | "move" = "file";
  let source = "";
  let directory = false;
  let title = "";
  let path = "";
  let filename = "";
  let nameInput: HTMLInputElement;
  $: post = newPost(path, filename);
  let error = "";

  let group: string[] = [];
  export function promptBatch(items: string[]) {
    promptPath("move", "/", true);
    group = items;
    path = "/" + tree.sectionOf(items[0]);
  }

  export function promptPath(mode: typeof action, target: string, folder = false) {
    if (mode === "move" ? !tree.canChange() : !tree.canCreate()) return;
    group = [];
    action = mode;
    source = target;
    title = "";
    filename = "";
    directory = mode === "directory" || (mode === "move" && folder);
    path = relative(target) + (mode !== "move" && target !== "/" ? "/" : "");
    error = "";
    show = true;
  }

  async function submit() {
    if (action === "move" ? !tree.canChange() : !tree.canCreate()) return;
    // B193. Moves keep their single path field. Only creation separates
    // the selected parent from the initial, empty filename selection.
    let name = action === "file" ? post.path : path.trim();
    if (!name) return;
    if (action === "move" && !directory && !name.endsWith(".md")) name += ".md";
    if (tree.grouped && action !== "move" && tree.sectionOf(source) !== tree.sectionOf("/" + name)) {
      error = tree.label(tree.sectionOf(source)) + " 영역 안의 경로를 입력하세요.";
      return;
    }
    error = "";
    try {
      const next = "/" + name;
      if (group.length) {
        const dest = name.replace(/^\/+|\/+$/g, "");
        if (dest && dest.split("/").some(part => !part || part === "." || part === ".."))
          throw new Error("이동할 폴더 경로를 확인하세요.");
        await tree.batch(group, "/" + dest);
        resetSelection();
      } else if (action === "move") {
        await tree.move(source, next);
      } else {
        await tree.create(name, directory, title.trim() || undefined);
        if (action === "file") onFileCreated();
      }
      show = false;
    } catch (e) { error = describe(e); }
  }
  $: heading = group.length ? group.length + "개 항목 이동" : action === "move" ? "이동·이름 변경" : directory ? "새 폴더" : tree.createLabel(tree.sectionOf(source));
</script>

<Popup {show} title={heading} width="430px" busy={$busy} closePopup={() => show = false}>
  <form id="workspace-path" on:submit|preventDefault={submit} on:input={() => error = ""}>
    {#if action === "file"}
      <label for="new-post-name">파일명</label>
      <div class="filename">
        <FolderPrefix bind:folder={path} prefix={post.prefix} filename={nameInput} />
        <input id="new-post-name" bind:this={nameInput} data-initial-focus required bind:value={filename}
          placeholder="파일명" autocomplete="off" spellcheck="false" aria-describedby="new-post-hint"
          aria-invalid={post.issue ? "true" : undefined} />
        {#if post.appendExtension}<span class="extension" aria-hidden="true">.md</span>{/if}
      </div>
      <p id="new-post-hint">
        <span class="sr-only">저장 폴더 {post.prefix}. </span>왼쪽 경로를 눌러 폴더 변경 · .md 자동 추가
      </p>
      <div class="title-label"><label for="new-post-title">제목</label><span class="optional">선택</span></div>
      <input id="new-post-title" bind:value={title} placeholder={post.path ? post.stem : "비우면 파일명을 사용합니다"} />
    {:else}
      <label>{directory ? "폴더 경로" : "파일 경로"}<input data-initial-focus required bind:value={path} placeholder={directory ? "예) rust" : "예) rust/start.md"} /></label>
      <p>{site.content_dir || "선택한 폴더"} 기준 경로입니다. {group.length ? tree.usesSections ? "기존 섹션이나 그 안의 폴더를 입력하세요." : "기존 폴더를 입력하세요. 최상위는 / 입니다." : "필요한 상위 폴더는 자동으로 만듭니다."}</p>
    {/if}
    {#if action === "file" && post.issue}<p role="alert">{post.issue}</p>
    {:else if error}<p role="alert">{error}</p>{/if}
  </form>
  <svelte:fragment slot="actions">
    <button type="button" disabled={$busy} on:click={() => show = false}>취소</button>
    <button class="btn-primary" type="submit" form="workspace-path"
      disabled={$busy || !(action === "file" ? post.path : path.trim())}>{action === "move" ? "이동" : "만들기"}</button>
  </svelte:fragment>
</Popup>

<style>
  label:first-child { margin-top:0; }
  label { display:block; margin:15px 0 7px; font-weight:550; }
  input { display:block; margin-top:6px; width:100%; padding:5px 7px; font-weight:400; background:var(--input-bg-color); }
  p { font-size:12px; color:var(--text-color); overflow-wrap:anywhere; }
  p[role=alert] { margin:12px 0 0; color:var(--error-color); }
  .filename {
    display:flex; align-items:stretch; border:1px solid var(--input-border); border-radius:3px;
    background:var(--input-bg-color); font:13px/20px var(--font-mono);
  }
  .filename:focus-within { border-color:var(--accent-color); }
  .filename input { flex:1; min-width:0; width:0; border:0; margin:0; font:inherit; outline:none; }
  .extension { align-self:center; padding-right:8px; user-select:none; color:var(--muted-fg); }
  .optional, #new-post-hint { font-size:12px; font-weight:400; color:var(--muted-fg); }
  .title-label { display:flex; align-items:baseline; gap:6px; margin-top:15px; }
  .title-label label { margin:0; }
  #new-post-hint { margin:5px 0 0; }
</style>
