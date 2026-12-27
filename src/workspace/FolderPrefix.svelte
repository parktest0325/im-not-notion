<script lang="ts">
  // B193. The destination stays outside of the filename's selection and undo history.
  import { Folder } from "lucide-svelte";
  import { tick } from "svelte";

  export let folder: string;
  export let prefix: string;
  export let filename: HTMLInputElement;
  let editing = false;
  let previous = "";
  let input: HTMLInputElement;

  async function edit() {
    previous = folder;
    editing = true;
    await tick();
    input?.focus();
    input?.select();
  }

  function finish(event: KeyboardEvent) {
    if (event.isComposing || (event.key !== "Enter" && event.key !== "Escape")) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") folder = previous;
    filename.focus();
  }
</script>

{#if editing}
  <input bind:this={input} aria-label="폴더 경로" placeholder="/" spellcheck="false"
    bind:value={folder} on:keydown={finish} on:blur={() => editing = false} />
{:else}
  <button type="button" aria-label="폴더 경로 수정" title={prefix + " · 클릭하여 폴더 경로 수정"}
    on:click={edit}>
    <Folder size={14} aria-hidden="true" />
    <span dir="rtl"><bdi dir="ltr">{prefix}</bdi></span>
  </button>
{/if}

<style>
  button, input {
    min-width:0; border:0; border-right:1px solid var(--input-border); border-radius:0;
    font:inherit; padding:5px 8px;
  }
  button {
    display:flex; align-items:center; gap:6px; flex:none; max-width:48%;
    color:var(--muted-fg); background:var(--secondary-color);
  }
  button :global(svg) { flex:none; }
  span { overflow:hidden; white-space:pre; text-overflow:ellipsis; }
  button:hover, button:focus-visible {
    color:var(--accent-strong); background:var(--accent-tint);
  }
  input { width:58%; color:inherit; background:var(--input-bg-color); }
  input:focus-visible { outline-offset:-1px; }
</style>
