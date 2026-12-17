<script lang="ts">
  // B83. One primary click action, with direct choices on right click or Shift+F10.
  import { tick } from "svelte";
  import { Check, type Eye } from "lucide-svelte";

  type Key = $$Generic<string>;
  export let id: string;
  export let label: string;
  export let hint: string;
  export let menuLabel: string;
  export let selected: Key | null;
  export let choices: readonly { key: Key; label: string; hint: string; icon: typeof Eye; disabled?: boolean }[];
  export let disabled: boolean;
  export let pressed: boolean | undefined = undefined;
  export let limited = false;
  export let primary: () => void;
  export let choose: (key: Key) => void;

  let button: HTMLButtonElement;
  let panel: HTMLDivElement | undefined;
  let expanded = false;
  $: if (disabled) expanded = false;

  function close() {
    expanded = false;
    button?.focus();
  }

  async function show() {
    if (disabled) return;
    expanded = true;
    await tick();
    const checked = panel?.querySelector<HTMLButtonElement>('button[aria-pressed="true"]:enabled');
    (checked ?? panel?.querySelector<HTMLButtonElement>("button:enabled"))?.focus();
  }

  function outside(event: Event) {
    if (!expanded || !(event.target instanceof Node)) return;
    if (!button.contains(event.target) && !panel?.contains(event.target)) expanded = false;
  }

  function key(event: KeyboardEvent) {
    if (event.target === button && (event.key === "ContextMenu" ||
        (event.shiftKey && event.key === "F10") || (event.altKey && event.key === "ArrowDown"))) {
      event.preventDefault();
      event.stopPropagation();
      void show();
      return;
    }
    if (!expanded || !panel) return;
    const items = Array.from(panel.querySelectorAll<HTMLButtonElement>("button:enabled"));
    const index = items.findIndex(el => el === document.activeElement);
    if (event.key === "Escape") close();
    else if (event.key === "ArrowDown") items[(index + 1) % items.length]?.focus();
    else if (event.key === "ArrowUp") items[(index + items.length - 1) % items.length]?.focus();
    else if (event.key === "Home") items[0]?.focus();
    else if (event.key === "End") items.at(-1)?.focus();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<svelte:window on:pointerdown={outside} on:focusin={outside} on:keydown|capture={key}
  on:blur={() => expanded = false}/>

<button bind:this={button} class="editor-icon" class:limited {disabled}
  aria-label={label} data-hint={hint} aria-describedby={id + "-hint"} aria-pressed={pressed}
  aria-keyshortcuts="Shift+F10 Alt+ArrowDown" aria-expanded={expanded}
  aria-controls={expanded ? id : undefined} on:contextmenu|preventDefault|stopPropagation={show}
  on:click={() => { expanded = false; primary(); }}>
  <slot />
</button>
<span hidden id={id + "-hint"}>{hint}</span>
{#if expanded}
  <div {id} class="picker modal-surface" role="group" aria-label={menuLabel} bind:this={panel}>
    {#each choices as item (item.key)}
      <button on:click={() => { close(); choose(item.key); }} aria-pressed={selected === item.key}
        disabled={item.disabled} aria-label={item.label} aria-describedby={id + "-" + item.key}>
        <svelte:component this={item.icon} size={15}/>
        <span>{item.label}<small id={id + "-" + item.key}>{item.hint}</small></span>
        {#if selected === item.key}<Check size={15}/>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .editor-icon.limited { color:var(--accent-strong); background:var(--accent-tint); }
  .picker {
    position:absolute; z-index:30; right:8px; top:calc(100% + 3px);
    width:min(224px, 94vw); padding:4px; border-radius:4px;
  }
  .picker button {
    display:flex; width:100%; align-items:center; gap:10px; padding:6px 9px;
    border:none; border-radius:3px; text-align:left; font-size:13px; line-height:1.5;
    background:transparent; color:var(--reverse-primary-color);
  }
  .picker button[aria-pressed=true] { color:var(--accent-strong); }
  .picker button:enabled:is(:hover,:focus-visible) { background:var(--list-hover); }
  .picker button:disabled { cursor:default; color:var(--muted-fg); }
  span { flex:1; }
  small { display:block; font-size:11px; color:var(--muted-fg); }
</style>
