<script lang="ts">
  // CMS-27, B61. There is one scroll position, owned by the preview or CodeMirror.
  import { onMount } from "svelte";
  import type { EditorView } from "@codemirror/view";
  import { darkTheme } from "../theme";
  import { minimapLayout, scrollAt, thumbTop } from "./minimap";
  import { paintMinimap, type SmallImage } from "./paintMinimap";

  export let pane: HTMLElement;
  export let view: EditorView | null;
  export let highlightVersion: number;

  let canvas: HTMLCanvasElement;
  let track: HTMLDivElement;
  const pictures = new Map<string, SmallImage>();
  let map = minimapLayout(0, 0, 0, 0, 0);
  let offset = 0;
  let value = 0;
  let drag: { id: number; grip: number } | null = null;
  let frame = 0, timer = 0, settling = 0;
  let active = false, pending = false;
  let line = 22;

  function position() {
    offset = thumbTop(map, pane.scrollTop);
    value = map.travel ? Math.round(100 * offset / map.travel) : 0;
  }

  function draw() {
    frame = 0;
    if (!track.clientWidth || !pane.isConnected) return;
    const style = getComputedStyle(pane);
    line = parseFloat(style.lineHeight);
    const indent = parseFloat(style.getPropertyValue("--editor-indent"));
    map = minimapLayout(track.clientWidth, track.clientHeight, pane.clientWidth - indent - 14,
      pane.scrollHeight, pane.clientHeight);
    position();
    // CodeMirror corrects estimated heights as it scrolls. Move the handle now,
    // then paint once after scrolling, instead of redrawing on each correction.
    pending = !!(drag || settling);
    if (!pending) paintMinimap(canvas, pane, map, view, pictures);
  }

  function schedule() {
    if (active && !frame) frame = requestAnimationFrame(draw);
  }

  function scroll() {
    position();
    if (pane.scrollHeight - pane.clientHeight !== map.max) schedule();
    clearTimeout(settling);
    settling = window.setTimeout(() => {
      settling = 0;
      if (pending) schedule();
    }, 95);
  }

  // Coalesce typing, background syntax highlighting and batches of loaded images.
  export function invalidate() {
    if (active && !timer) timer = window.setTimeout(() => { timer = 0; schedule(); }, 75);
  }

  $: if (!view && highlightVersion) invalidate();

  // Changing modes replaces the scroll element, but keeps this document's thumbnails.
  function observe(node: HTMLElement, initial: HTMLElement) {
    const observer = new ResizeObserver(schedule);
    function listen(target: HTMLElement) {
      observer.observe(node);
      observer.observe(target);
      const preview = target.querySelector(".preview-body");
      if (preview) observer.observe(preview);
      target.addEventListener("scroll", scroll, { passive: true });
      target.addEventListener("load", invalidate, true);
      target.addEventListener("error", invalidate, true);
      schedule();
      return () => {
        observer.disconnect();
        target.removeEventListener("scroll", scroll);
        target.removeEventListener("load", invalidate, true);
        target.removeEventListener("error", invalidate, true);
      };
    }
    let remove = listen(initial);
    return {
      update(next: HTMLElement) { remove(); remove = listen(next); },
      destroy() { remove(); },
    };
  }

  onMount(() => {
    active = true;
    const unsubscribe = darkTheme.subscribe(schedule);
    document.fonts.ready.then(schedule);
    return () => {
      active = false;
      unsubscribe();
      cancelAnimationFrame(frame);
      clearTimeout(timer);
      clearTimeout(settling);
    };
  });

  function move(event: PointerEvent) {
    if (event.pointerId !== drag?.id) return;
    const y = event.clientY - track.getBoundingClientRect().top;
    pane.scrollTop = scrollAt(map, y - drag.grip * map.thumb);
  }

  function down(event: PointerEvent) {
    if (!event.isPrimary || event.button !== 0 || !map.max) return;
    // Clicking the map must not blur the editor or change its selection.
    event.preventDefault();
    const y = event.clientY - track.getBoundingClientRect().top;
    const inside = y >= offset && y <= offset + map.thumb;
    drag = { id: event.pointerId, grip: inside ? (y - offset) / map.thumb : .5 };
    track.setPointerCapture(event.pointerId);
    if (!inside) move(event);
  }

  function up(event: PointerEvent) {
    if (drag?.id !== event.pointerId) return;
    drag = null;
    if (pending && !settling) schedule();
  }

  function wheel(event: WheelEvent) {
    if (event.ctrlKey || !event.deltaY) return;
    event.preventDefault();
    const factor = event.deltaMode === 1 ? line : event.deltaMode === 2 ? pane.clientHeight : 1;
    pane.scrollTop += event.deltaY * factor;
  }

  function key(event: KeyboardEvent) {
    const top = pane.scrollTop;
    let next: number;
    switch (event.key) {
      case "ArrowUp": next = top - line; break;
      case "ArrowDown": next = top + line; break;
      case "PageUp": next = top - pane.clientHeight; break;
      case "PageDown": next = top + pane.clientHeight; break;
      case "Home": next = 0; break;
      case "End": next = map.max; break;
      default: return;
    }
    event.preventDefault();
    pane.scrollTop = next;
  }
</script>

<div class="minimap" class:dragging={!!drag} bind:this={track} use:observe={pane}
  role="scrollbar" tabindex={map.max ? 0 : -1} aria-label="본문 미니맵"
  aria-controls="inn-document" aria-orientation="vertical" aria-valuenow={value}
  aria-valuemin="0" aria-valuemax="100" aria-disabled={!map.max}
  on:pointerdown={down} on:pointermove={move} on:pointerup={up} on:pointercancel={up}
  on:lostpointercapture={up} on:wheel|nonpassive={wheel} on:keydown={key}>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  {#if map.max}
    <div class="viewport" style:height="{map.thumb}px" style:transform="translateY({offset}px)"></div>
  {/if}
</div>

<style>
  .minimap {
    display:none;
    position:relative;
    flex:none;
    width:clamp(68px, 12.5cqw, 128px);
    overflow:hidden;
    background:var(--content-bg-color);
    box-shadow:-1px 0 var(--border-color);
    user-select:none;
    touch-action:none;
    cursor:pointer;
  }
  @container document (min-width:480px) {
    .minimap { display:block; }
  }
  .minimap[aria-disabled="true"] { cursor:default; }
  .minimap:focus-visible { outline:1px solid var(--accent-color); outline-offset:-1px; }
  canvas { display:block; width:100%; height:100%; opacity:.86; }
  .viewport {
    position:absolute;
    inset:0 0 auto;
    background:var(--scrollbar-thumb);
    border-right:3px solid var(--scrollbar-thumb-hover);
    cursor:grab;
  }
  .minimap:hover .viewport { background:color-mix(in srgb, var(--scrollbar-thumb-hover) 70%, transparent); }
  .minimap.dragging, .dragging .viewport { cursor:grabbing; }
  .dragging .viewport { background:var(--scrollbar-thumb-hover); }
</style>
