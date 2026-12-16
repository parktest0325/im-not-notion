<script lang="ts">
  // B75. Keep animation out of the SVG country/point tree. Pause when the tab is hidden.
  import { onMount } from "svelte";
  import { darkTheme } from "../theme";
  import { arc, type Coordinates, type View } from "./mapGeometry";
  import { drawTrails } from "./trails";
  export let origins: Coordinates[];
  export let destination: Coordinates;
  export let view: View;
  let canvas: HTMLCanvasElement;
  let visible = false;
  let still = false;
  let pixels = 0;
  let started = 0;
  let frame = 0;
  $: paths = origins.map(origin => arc(origin, destination));
  $: color = $darkTheme ? "#54f5df" : "#00766f";

  function draw(now: number) {
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    drawTrails(ctx, view, paths, Math.max(0, now - started), pixels, color, still);
    if (!still) frame = requestAnimationFrame(draw);
  }
  function redraw() {
    cancelAnimationFrame(frame);
    if (visible && pixels && !document.hidden) frame = requestAnimationFrame(draw);
  }
  function replay() {
    started = performance.now();
    redraw();
  }
  $: if (paths.length) replay();
  $: if (view && color && pixels) redraw();
  onMount(() => {
    const motion = matchMedia("(prefers-reduced-motion: reduce)");
    function preference() {
      still = motion.matches;
      redraw();
    }
    const intersection = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      redraw();
    });
    const size = new ResizeObserver(([entry]) => {
      pixels = entry.contentRect.width;
      const ratio = Math.min(devicePixelRatio || 1, 2);
      canvas.width = Math.round(pixels * ratio);
      canvas.height = Math.round(entry.contentRect.height * ratio);
      redraw();
    });
    preference();
    size.observe(canvas);
    intersection.observe(canvas);
    document.addEventListener("visibilitychange", redraw);
    motion.addEventListener("change", preference);
    return () => {
      size.disconnect();
      intersection.disconnect();
      motion.removeEventListener("change", preference);
      document.removeEventListener("visibilitychange", redraw);
      cancelAnimationFrame(frame);
    };
  });
</script>

<canvas bind:this={canvas} data-testid="visit-trails" data-still={still} aria-hidden="true"></canvas>

<style>
  canvas { position:absolute; inset:0; width:100%; height:100%; pointer-events:none; }
</style>
