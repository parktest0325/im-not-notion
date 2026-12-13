<script lang="ts">
  // B45. One menu for all saved connections, including the two initial package entries.
  import { tick } from "svelte";
  import { Check, ChevronsUpDown, Plus, Settings, Library } from "lucide-svelte";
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
    <Library size={16}/>
    <span>{menu.busy ? "연결 중…" : menu.selected?.name || "연결 선택"}</span>
    <ChevronsUpDown size={15}/>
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
  .connections { position:relative; margin:0 12px 12px; min-width:240px; z-index:15; }
  button { display:flex; align-items:center; gap:10px; width:100%; padding:9px 11px; border-radius:7px; font-size:13px; color:var(--reverse-primary-color); text-align:left; }
  .trigger { font-weight:600; background:var(--input-bg-color); border:1px solid var(--border-color); }
  .panel { position:absolute; width:100%; top:calc(100% + 6px); max-height:calc(100vh - 140px); overflow:auto; padding:5px; border:1px solid var(--border-color); border-radius:10px; background:var(--popup-bg-color); box-shadow:var(--shadow-popup); }
  .panel button { background:transparent; border:0; }
  .items { max-height:min(35vh,300px); overflow:auto; border-bottom:1px solid var(--border-color); padding-bottom:5px; margin-bottom:5px; }
  button.active,button:hover,button:focus-visible { background:var(--accent-tint); color:var(--accent-strong); }
  span { flex:1; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
</style>
