<script lang="ts">
  // B79/B83. The explorer and search results share both labels and the same color rules.
  import { Lock, LockKeyhole, EyeOff, FilePenLine } from "lucide-svelte";
  import { PostLock } from "../types/generated";

  export let name: string;
  export let directory = "";
  export let hidden: boolean;
  export let draft = false;
  export let lock: PostLock | undefined;
  export let selected = false;
  $: personal = lock === PostLock.Individual;
  $: shared = lock === PostLock.Shared;
  $: kind = personal ? "개인" : shared ? "공용" : "보호";
</script>

<span class="post-label" class:selected>
  <span class="filename" class:unlisted={hidden} class:draft
    class:locked={!!lock && !draft} class:personal={personal && !draft}>{name}</span>
  {#if directory}<span class="dir">{directory}</span>{/if}
  {#if lock}
    <span class="publication locked" class:personal
      title={personal || shared ? kind + " 비밀번호로 보호" : "비밀번호로 보호된 글"}>
      {#if personal}<LockKeyhole size={13}/>{:else}<Lock size={12}/>{/if}{kind}
    </span>
  {/if}
  {#if hidden}
    <span class="publication unlisted" title="목록에서 숨긴 글"><EyeOff size={13}/>숨김</span>
  {:else if draft}
    <span class="publication draft" title="아직 게시하지 않은 글"><FilePenLine size={12}/>초안</span>
  {/if}
</span>

<style>
  .post-label { display:flex; flex:1; min-width:0; align-items:center; gap:6px; }
  .filename, .dir { min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .filename { flex:1; }
  .dir { max-width:34%; color:var(--muted-fg); font-size:11px; }
  .publication { flex:none; display:inline-flex; align-items:center; gap:3px; font:11px/1.5 var(--font-ui); }
  .filename.unlisted { font-style:italic; }
  .unlisted { color:var(--reverse-third-color); }
  .selected .unlisted { color:var(--reverse-third-color-selected); }
  .draft { color:var(--draft-fg); }
  .selected .draft { color:var(--draft-selected); }
  .locked { color:var(--protected-fg); }
  .selected .locked { color:var(--protected-selected); }
  .personal { color:var(--personal-fg); }
  .selected .personal { color:var(--personal-selected); }
</style>
