<script lang="ts">
  // B69/B80. Choose the final state without publishing an intermediate version.
  import { tick } from "svelte";
  import { Eye, EyeOff, FilePenLine, Check, CircleAlert } from "lucide-svelte";
  import { addToast } from "../stores";
  import { session } from "../workspace/session";
  import { describe } from "../workspace/api";
  import { publication, togglePublication, type Publication } from "../workspace/frontmatter";
  import type { WorkspaceDocument } from "../types/generated";

  export let doc: WorkspaceDocument;
  export let saveMetadata: (change: (text: string) => string) => Promise<boolean>;
  const { tree, busy, current } = session();
  const choices = [
    { key: "public", label: "공개", icon: Eye, hint: "목록·검색·RSS에 표시" },
    { key: "private", label: "숨김", icon: EyeOff, hint: "주소를 아는 사람만 접근" },
    { key: "draft", label: "초안", icon: FilePenLine, hint: "주소로도 접근 불가" },
  ] as const;
  let button: HTMLButtonElement;
  let panel: HTMLDivElement | undefined;
  let expanded = false;
  $: state = publication(doc.text);
  $: selected = choices.find(item => item.key === state);

  function close() {
    expanded = false;
    button?.focus();
  }

  async function toggle() {
    if (expanded) { close(); return; }
    if (!selected || !tree.canChange()) return;
    expanded = true;
    await tick();
    panel?.querySelector<HTMLButtonElement>('button[aria-pressed="true"]')?.focus();
  }

  function outside(event: Event) {
    if (!expanded || !(event.target instanceof Node)) return;
    if (!button.contains(event.target) && !panel?.contains(event.target)) expanded = false;
  }

  function key(event: KeyboardEvent) {
    if (!expanded || !panel) return;
    const items = Array.from(panel.querySelectorAll("button"));
    const index = items.findIndex(el => el === document.activeElement);
    if (event.key === "Escape") close();
    else if (event.key === "ArrowDown") items[(index + 1) % items.length].focus();
    else if (event.key === "ArrowUp") items[(index + items.length - 1) % items.length].focus();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  async function choose(next: Publication) {
    close();
    if (!state || state === next || $current !== doc || !tree.canChange()) return;
    try {
      if (await saveMetadata(text => togglePublication(text, next))) {
        const label = choices.find(item => item.key === next)?.label;
        addToast(`공개 범위를 ‘${label}’ 상태로 변경했습니다.`, "success");
      }
    } catch (error) { addToast(describe(error)); }
  }
</script>

<svelte:window on:pointerdown={outside} on:focusin={outside} on:keydown|capture={key} />

<button bind:this={button} class="editor-icon" on:click={toggle} disabled={$busy || !selected}
  aria-label={selected ? "공개 범위 · " + selected.label : "공개 범위 확인"}
  data-hint={selected?.hint ?? "원문의 공개 범위를 확인하세요."}
  aria-describedby="post-visibility-hint" aria-expanded={expanded}
  aria-controls={expanded ? "visibility-options" : undefined}
  class:limited={state === "private" || state === "draft"}>
  <svelte:component this={selected?.icon ?? CircleAlert} size={16}/>
</button>
<span hidden id="post-visibility-hint">{selected?.hint ?? "원문의 공개 범위를 확인하세요."}</span>
{#if expanded}
  <div id="visibility-options" class="picker modal-surface" role="group" aria-label="공개 범위 선택" bind:this={panel}>
    {#each choices as item (item.key)}
      <button on:click={() => choose(item.key)} aria-pressed={state === item.key} aria-label={item.label}
        aria-describedby={"hint-" + item.key}>
        <svelte:component this={item.icon} size={15}/>
        <span>{item.label}<small id={"hint-" + item.key}>{item.hint}</small></span>
        {#if state === item.key}<Check size={15}/>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .editor-icon.limited { color:var(--accent-strong); background:var(--accent-tint); }
  .picker {
    position:absolute; z-index:30; right:8px; top:calc(100% + 3px); width:216px;
    padding:4px; border-radius:4px;
  }
  .picker button {
    display:flex; width:100%; align-items:center; gap:10px; padding:6px 9px;
    border:none; border-radius:3px; text-align:left; font-size:13px; line-height:1.5;
    background:transparent; color:var(--reverse-primary-color);
  }
  .picker button[aria-pressed=true] { color:var(--accent-strong); }
  .picker button:hover, .picker button:focus-visible { background:var(--list-hover); }
  span { flex:1; }
  small { display:block; font-size:11px; color:var(--muted-fg); }
</style>
