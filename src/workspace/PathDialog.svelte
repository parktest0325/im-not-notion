<script lang="ts">
  // B47. Creation and direct path moves share the same actions as the tree and drag-and-drop.
  import { tick } from "svelte";
  import { selectedCursor, relativeFilePath } from "../stores";
  import { describe, relative } from "./api";
  import { session } from "./session";
  const { site, api, busy, tree } = session();
  let dialog: HTMLDialogElement;
  let action: "file" | "directory" | "move" = "file";
  let source = "";
  let directory = false;
  let title = "";
  let path = "";
  let error = "";

  export async function promptPath(mode: typeof action, target: string, folder = false) {
    if (!tree.canChange()) return;
    action = mode;
    source = target;
    title = "";
    directory = mode === "directory" || (mode === "move" && folder);
    path = relative(target) + (mode !== "move" && target !== "/" ? "/" : "");
    error = "";
    await tick();
    dialog.showModal();
  }

  async function submit() {
    if (!tree.canChange()) return;
    let name = path.trim();
    if (!directory && !name.endsWith(".md")) name += ".md";
    error = "";
    try {
      const next = "/" + name;
      if (action === "move") {
        await tree.move(source, next);
      } else {
        await tree.write(async () => {
          if (directory) await api.mkdir(name);
          else await api.create(name, title);
        });
        tree.reveal(next);
        selectedCursor.set(next);
        if (!directory) relativeFilePath.set(next);
        await tree.refreshList();
      }
      dialog.close();
    } catch (e) { error = describe(e); }
  }
  $: heading = action === "move" ? "이동·이름 변경" : directory ? "새 폴더" : "새 글";
</script>

<dialog bind:this={dialog} aria-label={heading} on:cancel={(e) => { if ($busy) e.preventDefault(); }}>
  <form on:submit|preventDefault={submit}>
    <h2>{heading}</h2>
    {#if action === "file"}<label>제목<input required bind:value={title} placeholder="글 제목" /></label>{/if}
    <label>{directory ? "폴더 경로" : "파일 경로"}<input required bind:value={path} placeholder={directory ? "예) rust" : "예) rust/start.md"} /></label>
    <p>{site.content_dir || "선택한 폴더"} 기준 경로입니다. 필요한 상위 폴더는 자동으로 만듭니다.</p>
    {#if error}<p role="alert">{error}</p>{/if}
    <footer>
      <button type="button" disabled={$busy} on:click={() => dialog.close()}>취소</button>
      <button class="btn-primary" disabled={$busy || !path.trim() || (action === "file" && !title.trim())}>{action === "move" ? "이동" : "만들기"}</button>
    </footer>
  </form>
</dialog>

<style>
  footer { display:flex; align-items:center; }
  button:disabled { opacity:.45; cursor:default; }
  dialog { margin:auto; width:min(430px,90vw); color:var(--reverse-primary-color); background:var(--popup-bg-color); border-radius:4px; box-shadow:var(--shadow-popup); padding:20px; border:1px solid var(--border-color); }
  dialog::backdrop { background:var(--overlay-bg-color); }
  h2 { font-size:14px; font-weight:600; }
  label { display:block; margin:15px 0 7px; font-weight:550; }
  input { display:block; margin-top:6px; width:100%; padding:5px 7px; font-weight:400; background:var(--input-bg-color); }
  p { font-size:12px; color:var(--text-color); overflow-wrap:anywhere; }
  p[role=alert] { margin:12px 0; color:var(--error-color); }
  footer { margin-top:20px; justify-content:flex-end; gap:8px; }
</style>
