<script lang="ts">
  // B45. One menu for all saved connections, including the two initial package entries.
  import { tick } from "svelte";
  import { Check, ChevronDown, Plus, Settings, PanelsTopLeft } from "lucide-svelte";
  import type { ConnectionAction, ConnectionMenuState } from "./connections";

  export let menu: ConnectionMenuState;
  export let change: (action: ConnectionAction) => void;
  let expanded = false;
  let host: HTMLDivElement;
  let trigger: HTMLButtonElement;
  let panel: HTMLDivElement;

  async function toggle() {
    expanded = !expanded;
    if (expanded) {
      await tick();
      const active = panel?.querySelector<HTMLButtonElement>('button[aria-current="true"]');
      (active ?? panel?.querySelector("button"))?.focus();
    }
  }

  function outside(event: Event) {
    if (expanded && !host.contains(event.target as Node)) expanded = false;
  }

  function choose(action: ConnectionAction) {
    expanded = false;
    trigger.focus();
    if (typeof action === "object" && !menu.error && menu.selected?.id === action.open) return;
    change(action);
  }

  function onKey(event: KeyboardEvent) {
    if (!expanded) return;
    if (event.key === "Escape") {
      event.preventDefault();
      expanded = false;
      trigger.focus();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const buttons = Array.from(panel.querySelectorAll("button"));
      const delta = event.key === "ArrowDown" ? 1 : -1;
      const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
      buttons[(index + delta + buttons.length) % buttons.length]?.focus();
    }
  }
</script>

<svelte:window on:pointerdown={outside} on:focusin={outside} on:keydown={onKey}/>

<div class="connections" bind:this={host}>
  <button class="trigger" bind:this={trigger} disabled={menu.busy} on:click={toggle}
    aria-expanded={expanded} aria-label={"연결 메뉴 · " + (menu.selected?.name ?? "연결 선택")}>
    <PanelsTopLeft size={14}/>
    <span>{menu.busy ? "연결 중…" : menu.selected?.name || "연결 선택"}</span>
    <ChevronDown size={13}/>
  </button>
  {#if expanded}
    <div class="panel" bind:this={panel} role="group" aria-label="연결 목록">
      {#if menu.entries.length}
        <div class="items">
          {#each menu.entries as item (item.id)}
            {@const active = !menu.error && menu.selected?.id === item.id}
            <button class:active aria-current={active ? "true" : undefined} title={item.name}
              on:click={() => choose({ open: item.id })}>
              <span>{item.name}</span>
              {#if active}<Check size={15}/>{/if}
            </button>
          {/each}
        </div>
      {/if}
      <button on:click={() => choose("add")}><Plus size={15}/>연결 추가</button>
      <button on:click={() => choose("manage")}><Settings size={15}/>연결 관리</button>
    </div>
  {/if}
</div>

<style>
  .connections { position:relative; min-width:0; z-index:15; }
  button { display:flex; align-items:center; gap:7px; width:100%; padding:4px 8px; border:0; border-radius:2px; font-size:13px; color:var(--reverse-secondary-color); text-align:left; background:transparent; }
  button :global(svg) { flex:none; }
  .trigger { font-size:12px; height:25px; padding:0 5px; }
  .panel { position:absolute; right:0; width:clamp(198px,calc(24vw - 16px),294px); top:calc(100% + 4px); max-height:calc(100vh - 70px); overflow:auto; padding:4px; border:1px solid var(--border-color); border-radius:4px; background:var(--popup-bg-color); box-shadow:var(--shadow-popup); }
  .items { max-height:min(40vh,310px); overflow:auto; border-bottom:1px solid var(--border-color); padding-bottom:4px; margin-bottom:4px; }
  button.active { background:var(--list-selected); color:var(--list-selected-text); }
  button:hover, button:focus-visible { background:var(--button-hover-bg-color); }
  .panel button:hover, .panel button:focus-visible { background:var(--btn-confirm-bg); color:white; }
  span { flex:1; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
</style>
