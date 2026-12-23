<script lang="ts">
  // B160. Share the explorer menu placement, including at a narrow window edge.
  import { ListPlus, ListMinus } from "lucide-svelte";
  import { positionMenu } from "../component/dialogs";
  import { describeFilter, type MenuTarget } from "./visitFilters";

  export let target: MenuTarget;
  export let close: () => void;
  export let choose: (exclude: boolean) => void;
  let panel: HTMLDivElement;
  let add: HTMLButtonElement;
  let omit: HTMLButtonElement;
  let anchor: DOMRect;

  function mount(node: HTMLDivElement) {
    // The scrollable statistics panel establishes its own positioning context.
    panel = node;
    anchor = target.button.getBoundingClientRect();
    document.body.append(node);
    const position = positionMenu(node, target);
    target.button.setAttribute("aria-expanded", "true");
    node.querySelector("button")?.focus({preventScroll: true});
    return {
      destroy() {
        target.button.removeAttribute("aria-expanded");
        position.destroy();
        node.remove();
      },
    };
  }
  function outside(event: Event) {
    if (event.target instanceof Node && panel && !panel.contains(event.target)) close();
  }
  function scrolled() {
    // B169. WebView2 can deliver a queued scroll after the context menu opened.
    // Only dismiss it if the original cell actually moved out from under it.
    if (!anchor) return;
    const rect = target.button.getBoundingClientRect();
    if (!target.button.isConnected || anchor.x !== rect.x || anchor.y !== rect.y) close();
  }
  function onKey(event: KeyboardEvent) {
    if (event.key === "Escape") {
      close();
      target.button.focus({preventScroll:true});
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      (document.activeElement === add ? omit : add).focus();
    } else if (event.key === "Home") add.focus();
    else if (event.key === "End") omit.focus();
    else if (event.key === "Tab") { close(); return; }
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<svelte:window on:pointerdown|capture={outside} on:focusin={outside} on:keydown|capture={onKey}
  on:scroll|capture={scrolled} on:blur={close}/>

<div role="menu" aria-label="방문 기록 필터" class="context-actions modal-surface visit-menu" use:mount>
  <div class="target" title={describeFilter(target.item)}>{describeFilter(target.item)}</div>
  <button bind:this={add} class="btn-plain" role="menuitem" tabindex="-1" on:click={() => choose(false)}>
    <ListPlus size={15}/>필터 추가
  </button>
  <button bind:this={omit} class="btn-plain" role="menuitem" tabindex="-1" on:click={() => choose(true)}>
    <ListMinus size={15}/>필터 제외
  </button>
</div>

<style>
  .visit-menu { z-index:1100; min-width:min(190px,calc(100vw - 8px)); }
  .target { font-size:12px; max-width:100%; padding:4px 10px 7px; color:var(--muted-fg);
    overflow:hidden; text-overflow:ellipsis; white-space:nowrap; margin-bottom:3px;
    border-bottom:1px solid var(--border-color); }
  .visit-menu button { display:flex; align-items:center; gap:9px; height:29px; font:inherit; border-radius:3px; }
  .visit-menu button:hover, .visit-menu button:focus-visible {
    outline:none; background:var(--accent-tint); color:var(--accent-strong);
  }
</style>
