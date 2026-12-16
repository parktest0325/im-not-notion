<script lang="ts">
  // B74/B75. Local equirectangular country paths and recorded MMDB points. No tile requests.
  import { Minus, Plus, Scan } from "lucide-svelte";
  import { open } from "@tauri-apps/plugin-shell";
  import { geography, placeName } from "./places";
  import countries from "./countries.json";
  import MapDestination from "./MapDestination.svelte";
  import VisitTrails from "./VisitTrails.svelte";
  import { HOME, WIDTH, HEIGHT, MAX_ZOOM, pan, scale, project, clamp, wheelFactor, focusOn,
    validCoordinates, type Coordinates } from "./mapGeometry";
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
  let view = HOME;
  let map: SVGSVGElement;
  let pixels = 600;
  export let correction: Coordinates | undefined;
  let selected: VisitPoint | undefined;
  let drag: { id: number; x: number; y: number; left: number; top: number; unit: number } | null = null;
  let moved = false;
  function wheel(e: WheelEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (!e.deltaY || drag) return;
    const rect = map.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    view = scale(view, wheelFactor(e.deltaY, e.deltaMode),
      clamp((e.clientX - rect.left) / rect.width, 0, 1),
      clamp((e.clientY - rect.top) / rect.height, 0, 1));
  }
  function begin(e: PointerEvent) {
    if (!e.isPrimary || e.button !== 0) return;
    moved = false;
    if (view.zoom === 1) return;
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, left: view.x, top: view.y,
      unit: WIDTH / (map.getBoundingClientRect().width * view.zoom) };
    (e.target as Element).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const x = drag.x - e.clientX, y = drag.y - e.clientY;
    if (!moved && Math.abs(x) + Math.abs(y) < 3) return;
    moved = true;
    view = pan(drag.left + x * drag.unit, drag.top + y * drag.unit, view.zoom);
  }
  function end(e: PointerEvent) {
    if (drag?.id === e.pointerId) drag = null;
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
  function center(filter: string, points: VisitPoint[], target?: Coordinates) {
    const key = JSON.stringify([filter, target?.latitude, target?.longitude]);
    if (key === lastFocus) return;
    lastFocus = key;
    view = filter && points.length === 1 ? focusOn(points[0], target) : HOME;
  }
  $: destination = lifetime ? undefined : correction ?? report.destination;
  $: target = validCoordinates(destination) ? project(destination) : undefined;
  $: targetX = target ? (target.x - view.x) / WIDTH * view.zoom : -1;
  $: targetY = target ? (target.y - view.y) / HEIGHT * view.zoom : -1;
  $: unit = WIDTH / (Math.max(pixels, 1) * view.zoom);
  $: overlap = !!target && report.points.some(point => {
    const origin = project(point);
    return Math.hypot(origin.x - target.x, origin.y - target.y) < 8 * unit;
  });
  $: active = selected && report.points.includes(selected) ? selected : undefined;
  $: center(focus, report.points, destination);
  $: records = byCountry(report.countries);
  $: topCountry = Math.max(1, ...report.countries.map(row => row.views));
  $: topPoint = Math.max(1, ...report.points.map(row => row.views));
</script>

<div class="map">
  <div class="chart" data-testid="visit-map" on:wheel|nonpassive={wheel}>
    <div class="plot" bind:clientWidth={pixels}>
      <svg bind:this={map} class:pan={view.zoom > 1} class:dragging={drag !== null} role="group" aria-label="접속 지역 지도"
        viewBox={`${view.x} ${view.y} ${WIDTH / view.zoom} ${HEIGHT / view.zoom}`}
        on:pointerdown={begin} on:pointermove={move} on:pointerup={end}
        on:pointercancel={end} on:lostpointercapture={end}>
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
            cx={project(point).x} cy={project(point).y}
            r={(3.4 + 2.6 * Math.sqrt(point.views / topPoint)) * unit}
            on:pointerenter={() => selected = point} on:pointerleave={() => selected = undefined}
            on:focus={() => selected = point} on:blur={() => selected = undefined}
            on:click={() => { if (!moved) selectRegion(point); }} on:keydown={e => activate(e, point)}>
            <title>{placeName(point)} · {point.views.toLocaleString()}건</title>
          </circle>
        {/each}
      </svg>
      {#if target && destination}
        {#if report.points.length}
          <VisitTrails {view} origins={active ? [active] : report.points} {destination}/>
        {/if}
        {#if targetX >= 0 && targetX <= 1 && targetY >= 0 && targetY <= 1}
          <div class="target" data-testid="visit-destination" class:overlap class:below={targetY < .16}
            class:at-left={targetX < .06} class:at-right={targetX > .94}
            style:left={`${100 * targetX}%`} style:top={`${100 * targetY}%`}>
            <span>서버</span>
          </div>
        {/if}
      {/if}
    </div>
    {#if active}
      <div class="tooltip">{placeName(active)}{target ? " → 서버" : ""} · {active.views.toLocaleString()}건</div>
    {/if}
    <div class="controls">
      <button class="editor-icon" aria-label="지도 확대" title="지도 확대" disabled={view.zoom === MAX_ZOOM} on:click={() => view = scale(view, 2)}><Plus size={15}/></button>
      <button class="editor-icon" aria-label="지도 축소" title="지도 축소" disabled={view.zoom === 1} on:click={() => view = scale(view, .5)}><Minus size={15}/></button>
      <button class="editor-icon" aria-label="지도 원래 크기" title="지도 원래 크기" disabled={view.zoom === 1} on:click={() => view = HOME}><Scan size={14}/></button>
    </div>
    <div class="credit">
      <a href="https://www.naturalearthdata.com/" on:click|preventDefault={() => open("https://www.naturalearthdata.com/")}>Natural Earth</a>
      · <a href="https://db-ip.com/" on:click|preventDefault={() => open("https://db-ip.com/")}>IP Geolocation by DB-IP</a>
      · <a href="https://creativecommons.org/licenses/by/4.0/" on:click|preventDefault={() => open("https://creativecommons.org/licenses/by/4.0/")}>CC BY 4.0</a>
    </div>
  </div>
  {#if !lifetime}
    <MapDestination {report} bind:correction>
      <span class="hint">휠로 확대·축소 · 드래그로 이동</span>
    </MapDestination>
  {/if}
</div>

<style>
  .map { display:flex; flex-direction:column; min-width:0; --arrival:#00766f; }
  :global(.dark) .map { --arrival:#54f5df; }
  .chart {
    flex:1;
    --ocean: color-mix(in srgb, var(--primary-color) 91%, var(--accent-tint));
    --land: color-mix(in srgb, var(--primary-color) 78%, var(--muted-fg));
    position:relative;
    background:var(--ocean);
    min-width:0;
    display:grid;
    align-items:center;
    overflow:hidden;
  }
  .plot { position:relative; width:100%; aspect-ratio:2; }
  svg { width:100%; height:100%; display:block; user-select:none; touch-action:pan-y; }
  .target { position:absolute; pointer-events:none; width:9px; height:9px; transform:translate(-50%,-50%); border-radius:50%; background:var(--arrival); box-shadow:0 0 0 1.5px var(--ocean), 0 0 0 3px var(--arrival),0 0 12px var(--arrival); }
  .target.overlap { width:14px; height:14px; background:transparent; box-shadow:0 0 0 2px var(--arrival),0 0 12px var(--arrival); }
  .target span,.tooltip { position:absolute; border:1px solid var(--border-color); background:var(--primary-color); font:11px/1.4 var(--font-ui); border-radius:3px; padding:2px 6px; pointer-events:none; }
  .target span { bottom:17px; left:50%; transform:translateX(-50%); color:var(--arrival); white-space:nowrap; font-weight:600; }
  .at-left span { transform:translateX(0); }
  .at-right span { transform:translateX(-100%); }
  .target.below span { top:17px; bottom:auto; }
  .tooltip { top:9px; right:9px; max-width:calc(100% - 75px); overflow-wrap:anywhere; }
  .hint { white-space:nowrap; margin-left:auto; }
  @container (max-width:520px) { .hint { display:none; } }
  svg.pan { cursor:grab; touch-action:none; }
  svg.dragging { cursor:grabbing; }
  path { stroke:var(--ocean); stroke-width:.65; vector-effect:non-scaling-stroke; fill-rule:evenodd; }
  .place { cursor:pointer; }
  .place:hover, .place:focus-visible { stroke:var(--reverse-primary-color); stroke-width:1.5; outline:none; }
  circle { fill:#f59644; stroke:var(--primary-color); stroke-width:1.4; vector-effect:non-scaling-stroke; }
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
