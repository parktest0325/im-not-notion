<script lang="ts">
  // B47. Creation and direct path moves share the same actions as the tree and drag-and-drop.
  import { resetSelection } from "../sidebar/treeSelection";
  import Popup from "../component/Popup.svelte";
  import { describe, relative } from "./api";
  import { session } from "./session";
  const { site, busy, tree } = session();
  let show = false;
  let action: "file" | "directory" | "move" = "file";
  let source = "";
  let directory = false;
  let title = "";
  let path = "";
  let error = "";

  let group: string[] = [];
  export function promptBatch(items: string[]) {
    promptPath("move", "/", true);
    group = items;
    path = tree.sections ? "/" + tree.sectionOf(items[0]) : "/";
  }

  export function promptPath(mode: typeof action, target: string, folder = false) {
    if (!tree.canChange()) return;
    group = [];
    action = mode;
    source = target;
    title = "";
    directory = mode === "directory" || (mode === "move" && folder);
    path = relative(target) + (mode !== "move" && target !== "/" ? "/" : "");
    error = "";
    show = true;
  }

  async function submit() {
    if (!tree.canChange()) return;
    let name = path.trim();
    if (!directory && !name.endsWith(".md")) name += ".md";
    if (tree.splitProjects && action !== "move" && tree.sectionOf(source) !== tree.sectionOf("/" + name)) {
      error = "블로그와 프로젝트의 경로를 확인하세요.";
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
        await tree.create(name, directory, title);
      }
      show = false;
    } catch (e) { error = describe(e); }
  }
  $: heading = group.length ? group.length + "개 항목 이동" : action === "move" ? "이동·이름 변경" : directory ? "새 폴더" : tree.splitProjects && tree.sectionOf(source) ? "새 프로젝트" : "새 글";
</script>

<Popup {show} title={heading} width="430px" busy={$busy} closePopup={() => show = false}>
  <form id="workspace-path" on:submit|preventDefault={submit}>
    {#if action === "file"}<label>제목<input data-initial-focus required bind:value={title} placeholder="글 제목" /></label>{/if}
    <label>{directory ? "폴더 경로" : "파일 경로"}<input data-initial-focus required bind:value={path} placeholder={directory ? "예) rust" : "예) rust/start.md"} /></label>
    <p>{site.content_dir || "선택한 폴더"} 기준 경로입니다. {group.length ? tree.sections ? "기존 섹션이나 그 안의 폴더를 입력하세요." : "기존 폴더를 입력하세요. 최상위는 / 입니다." : "필요한 상위 폴더는 자동으로 만듭니다."}</p>
    {#if error}<p role="alert">{error}</p>{/if}
  </form>
  <svelte:fragment slot="actions">
    <button type="button" disabled={$busy} on:click={() => show = false}>취소</button>
    <button class="btn-primary" type="submit" form="workspace-path"
      disabled={$busy || !path.trim() || (action === "file" && !title.trim())}>{action === "move" ? "이동" : "만들기"}</button>
  </svelte:fragment>
</Popup>

<style>
  label:first-child { margin-top:0; }
  label { display:block; margin:15px 0 7px; font-weight:550; }
  input { display:block; margin-top:6px; width:100%; padding:5px 7px; font-weight:400; background:var(--input-bg-color); }
  p { font-size:12px; color:var(--text-color); overflow-wrap:anywhere; }
  p[role=alert] { margin:12px 0; color:var(--error-color); }
</style>
