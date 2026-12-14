<script lang="ts">
  // B74. Local equirectangular country paths and recorded MMDB points. No tile requests.
  import { Minus, Plus, Scan } from "lucide-svelte";
  import { open } from "@tauri-apps/plugin-shell";
  import { geography, placeName } from "./places";
  import countries from "./countries.json";
  import type { VisitCountry, VisitPoint, VisitReport } from "../types/generated";

  export let report: VisitReport;
  export let lifetime: boolean;
  export let focus: string;

  // Keep the previous zoom on pagination, but center a newly selected city.
  let lastFocus = "";
  export let selectRegion: (place: { country: string; region?: string; city?: string }) => void;

  function byCountry(list: VisitCountry[]) {
    const found = new Map<string, VisitCountry>();
    for (const row of list) {
      const code = geography(row.country_code || row.country)?.code;
      if (code) found.set(code, row);
    }
    return found;
  }
  const width = 3600, height = 1570;
  const clamp = (x: number, a: number, b: number) => Math.min(b, Math.max(a, x));
  let zoom = 1, left = 0, top = 0;
  let drag: { x: number; y: number; left: number; top: number; scale: number } | null = null;
  let moved = false;
  function move(x: number, y: number) {
    left = clamp(x, 0, width - width / zoom);
    top = clamp(y, 0, 1800 - height / zoom);
  }
  function scale(factor: number) {
    const x = left + width / zoom / 2;
    const y = top + height / zoom / 2;
    zoom = clamp(zoom * factor, 1, 32);
    move(x - width / zoom / 2, y - height / zoom / 2);
    if (zoom === 1) move(0, 0);
  }
  function begin(e: PointerEvent & { currentTarget: SVGSVGElement }) {
    moved = false;
    if (zoom === 1 || e.button !== 0) return;
    drag = { x: e.clientX, y: e.clientY, left, top, scale: width / (e.currentTarget.clientWidth * zoom) };
    (e.target as Element).setPointerCapture(e.pointerId);
  }
  function pan(e: PointerEvent) {
    if (!drag) return;
    const x = drag.x - e.clientX, y = drag.y - e.clientY;
    if (Math.abs(x) + Math.abs(y) < 3) return;
    moved = true;
    move(drag.left + x * drag.scale, drag.top + y * drag.scale);
  }
  function activate(e: KeyboardEvent, place: VisitCountry | VisitPoint) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      selectRegion(place);
    }
  }
  function shade(count: number, max: number) {
    const strength = Math.round(24 + 49 * Math.sqrt(count / max));
    return `color-mix(in srgb, var(--accent-color) ${strength}%, var(--land))`;
  }
  function center(selected: string, points: VisitPoint[]) {
    if (selected === lastFocus) return;
    lastFocus = selected;
    if (selected && points.length === 1) {
      zoom = 4;
      move((180 + points[0].longitude) * 10 - width / 8, (90 - points[0].latitude) * 10 - height / 8);
    } else {
      scale(0);
    }
  }
  $: center(focus, report.points);
  $: records = byCountry(report.countries);
  $: topCountry = Math.max(1, ...report.countries.map(row => row.views));
  $: topPoint = Math.max(1, ...report.points.map(row => row.views));
</script>

<div class="chart" data-testid="visit-map">
  <svg class:pan={zoom > 1} class:dragging={drag !== null} role="group" aria-label="접속 지역 지도"
    viewBox={`${left} ${top} ${width / zoom} ${height / zoom}`}
    on:pointerdown={begin} on:pointermove={pan} on:pointerup={() => drag = null}
    on:pointercancel={() => drag = null} on:lostpointercapture={() => drag = null}>
    {#each countries as country}
      {@const row = records.get(country.code)}
      {#if row && !lifetime}
        <path role="button" tabindex="0" class="place" aria-label={`${country.name} · ${row.views}건`}
          fill={shade(row.views, topCountry)} d={country.d}
          on:click={() => { if (!moved) selectRegion(row); }} on:keydown={e => activate(e, row)}>
          <title>{country.name} · {row.views.toLocaleString()}건</title>
        </path>
      {:else}
        <path d={country.d} fill={row ? shade(row.views, topCountry) : "var(--land)"}>
          <title>{country.name}{row ? " · " + row.views.toLocaleString() + "회" : ""}</title>
        </path>
      {/if}
    {/each}
    {#each report.points as point}
      <circle role="button" tabindex="0" class="place" aria-label={`${placeName(point)} · ${point.views}건`}
        cx={(180 + point.longitude) * 10} cy={(90 - point.latitude) * 10}
        r={(20 + 29 * Math.sqrt(point.views / topPoint)) / zoom}
        on:click={() => { if (!moved) selectRegion(point); }} on:keydown={e => activate(e, point)}>
        <title>{placeName(point)} · {point.views.toLocaleString()}건</title>
      </circle>
    {/each}
  </svg>
  <div class="controls">
    <button class="editor-icon" aria-label="지도 확대" title="지도 확대" disabled={zoom === 32} on:click={() => scale(2)}><Plus size={15}/></button>
    <button class="editor-icon" aria-label="지도 축소" title="지도 축소" disabled={zoom === 1} on:click={() => scale(0.5)}><Minus size={15}/></button>
    <button class="editor-icon" aria-label="지도 원래 크기" title="지도 원래 크기" disabled={zoom === 1} on:click={() => scale(0)}><Scan size={14}/></button>
  </div>
  <div class="credit">
    <a href="https://www.naturalearthdata.com/" on:click|preventDefault={() => open("https://www.naturalearthdata.com/")}>Natural Earth</a>
    · <a href="https://db-ip.com/" on:click|preventDefault={() => open("https://db-ip.com/")}>IP Geolocation by DB-IP</a>
  </div>
</div>

<style>
  .chart {
    --ocean: color-mix(in srgb, var(--primary-color) 91%, var(--accent-tint));
    --land: color-mix(in srgb, var(--primary-color) 78%, var(--muted-fg));
    position:relative;
    background:var(--ocean);
    min-width:0;
    display:grid;
    align-items:center;
    overflow:hidden;
  }
  svg { width:100%; display:block; user-select:none; touch-action:pan-y; }
  svg.pan { cursor:grab; touch-action:none; }
  svg.dragging { cursor:grabbing; }
  path { stroke:var(--ocean); stroke-width:.65; vector-effect:non-scaling-stroke; fill-rule:evenodd; }
  .place { cursor:pointer; }
  .place:hover, .place:focus-visible { stroke:var(--reverse-primary-color); stroke-width:1.5; outline:none; }
  circle { fill:#e88332; stroke:var(--primary-color); stroke-width:1.4; vector-effect:non-scaling-stroke; }
  .controls {
    position:absolute;
    top:9px;
    left:9px;
    display:flex;
    flex-direction:column;
    gap:1px;
    padding:2px;
    border:1px solid var(--border-color);
    border-radius:5px;
    background:var(--primary-color);
  }
  .credit { position:absolute; right:4px; bottom:2px; font-size:10px; padding:1px 4px; background:var(--ocean); color:var(--muted-fg); }
  a { color:inherit; text-decoration:none; }
  a:hover { text-decoration:underline; }
</style>
