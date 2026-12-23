<script lang="ts">
  // B74/B75/B146/B150. Local equirectangular country paths and recorded MMDB points. No tile requests.
  import { ArrowRight, Minus, Plus, Scan, X } from "lucide-svelte";
  import { open } from "@tauri-apps/plugin-shell";
  import { boundaries, countryName, geography, neighbors, placeName, type Boundaries, type Geography } from "./places";
  import { clusterPoints, countryView, fit, labels, marker, relative, visible, visibleArc,
    type Location, type Cluster } from "./visitGeometry";
  import { network } from "./trails";
  import countries from "./countries.json";
  import MapDestination from "./MapDestination.svelte";
  import VisitTrails from "./VisitTrails.svelte";
  import KoreaCredit from "./KoreaCredit.svelte";
  import { detailLevel, districtsInView, districtView, KR_CITY_ZOOM, KR_TRANSFORM, mapNames,
    readNeighborhoods, readRegions, regionKey, townsInView, zoomLimit, type District, type Level,
    type Neighborhoods, type Region } from "./korea";
  import { HOME, WIDTH, HEIGHT, MAX_ZOOM, pan, scale, project, clamp, wheelFactor,
    validCoordinates, type Coordinates } from "./mapGeometry";
  import type { VisitCountry, VisitPoint, VisitQuery, VisitReport } from "../types/generated";
  import { placeFilter, type filterAction } from "./visitFilters";

  export let report: VisitReport;
  export let lifetime: boolean;
  export let query: VisitQuery;
  export let emphasis: Location | undefined;
  export let filter: ReturnType<typeof filterAction>;

  // Keep the previous zoom on pagination, but center a newly selected city.
  let lastFocus = "";
  export let selectRegion: (place: Location) => void;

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
  let selected: Cluster | undefined;
  let expanded: Cluster | undefined;
  let detail: Boundaries | undefined;
  let surroundings = new Map<string, string>();
  let requested = "";
  let drag: { id: number; x: number; y: number; left: number; top: number; unit: number } | null = null;
  let moved = false;
  function wheel(e: WheelEvent) {
    if (e.target instanceof Element && e.target.closest(".overlapping, .kr-credits")) return;
    e.preventDefault();
    e.stopPropagation();
    if (!e.deltaY || drag) return;
    expanded = undefined;
    const rect = map.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    view = scale(view, wheelFactor(e.deltaY, e.deltaMode),
      clamp((e.clientX - rect.left) / rect.width, 0, 1),
      clamp((e.clientY - rect.top) / rect.height, 0, 1), limit);
  }
  function begin(e: PointerEvent) {
    if (!e.isPrimary || e.button !== 0) return;
    moved = false;
    expanded = undefined;
    if (view.zoom === 1) return;
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, left: view.x, top: view.y,
      unit: WIDTH / (map.getBoundingClientRect().width * view.zoom) };
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const x = drag.x - e.clientX, y = drag.y - e.clientY;
    if (!moved && Math.abs(x) + Math.abs(y) < 3) return;
    // The district under the pointer can be culled during pan.
    if (!moved) map.setPointerCapture(e.pointerId);
    moved = true;
    view = pan(drag.left + x * drag.unit, drag.top + y * drag.unit, view.zoom);
  }
  function end(e: PointerEvent) {
    if (drag?.id === e.pointerId) drag = null;
  }
  function activate(e: KeyboardEvent, run: () => void) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      run();
    }
  }
  function choose(group: Cluster) {
    if (!query.country) {
      selectRegion({country: group.country});
    } else if (group.members.length === 1) {
      selectRegion(group.members[0]);
    } else {
      // Zooming cannot separate cities recorded at precisely the same coordinate.
      expanded = group;
    }
  }
  function caption(group: Cluster, detailView: boolean) {
    if (!detailView) return countryName(group.country);
    return group.members.length === 1 ? placeName(group.members[0])
      : countryName(group.country) + " · " + group.members.length + "개 지역";
  }
  function shade(count: number, max: number) {
    const strength = Math.round(24 + 49 * Math.sqrt(count / max));
    return `color-mix(in srgb, var(--accent-color) ${strength}%, var(--land))`;
  }
  function center(filter: VisitQuery, points: VisitPoint[], bounds: number[], totals: boolean, korean: boolean) {
    // B146/B147. New filters can move every point outside a previous manual zoom.
    // Paging and switching table columns should keep the current view.
    const key = JSON.stringify([filter.country, filter.region, filter.city, filter.ip,
      filter.days, filter.path, filter.referrer, filter.activity, filter.scope,
      filter.source, filter.client, filter.client_name, filter.prefix, filter.search, filter.exclude, totals]);
    if (key === lastFocus) return;
    lastFocus = key;
    expanded = selected = undefined;
    if (filter.city || filter.ip) view = fit([], points, korean ? KR_CITY_ZOOM : MAX_ZOOM);
    else if (filter.country) view = countryView(bounds, points);
    else view = HOME;
  }
  async function loadMap(place: Geography | undefined) {
    const code = place?.code ?? "";
    if (code === requested) return;
    requested = code;
    detail = undefined;
    surroundings = new Map();
    if (!place) return;
    const paths = await boundaries(code).catch(() => undefined);
    if (code !== requested || !paths) return;
    detail = paths;
    const nearby = await neighbors(place);
    if (code === requested) surroundings = nearby;
  }
  // B150. Ignore a late local import after panning away or selecting another country.
  let level: Level;
  let regions: Region[] = [];
  let townData: Neighborhoods = {};
  let hovered: {view: typeof HOME; level: Level; title: string} | undefined;
  let regionRequest = "", townRequest = "";
  async function loadRegions(key: string) {
    if (regionRequest === key) return;
    regionRequest = key;
    if (!key) { regions = []; return; }
    const shapes = await readRegions(key).catch(() => []);
    if (regionRequest === key) regions = shapes;
  }
  async function loadTowns(key: string) {
    if (townRequest === key) return;
    townRequest = key;
    if (!key) { townData = {}; return; }
    const shapes = await readNeighborhoods(key).catch(() => ({}));
    if (townRequest === key) townData = shapes;
  }
  function zoomDistrict(place: District, event?: MouseEvent) {
    const korea = records.get("KR");
    if (!query.country && korea && !lifetime) {
      selectRegion({country: korea.country});
      return;
    }
    expanded = undefined;
    const rect = map.getBoundingClientRect();
    view = event && rect.width && rect.height ? districtView(place, view,
      (event.clientX - rect.left) / rect.width, (event.clientY - rect.top) / rect.height)
      : districtView(place, view);
  }

  $: country = query.country ? geography(report.countries[0]?.country_code || query.country) : undefined;
  $: loadMap(country);
  $: center(query, report.points, country?.bounds ?? [], lifetime,
    country?.code === "KR" || (report.countries.length === 1 && report.countries[0].country_code === "KR"));
  $: countryCode = query.country ? country?.code ?? "unknown" : undefined;
  $: keyKR = regionKey(view, countryCode);
  $: limit = zoomLimit(view, countryCode);
  $: resolution = detailLevel(view, pixels);
  $: loadRegions(resolution !== "시·도" ? keyKR : "");
  $: districts = keyKR && resolution !== "시·도" ? districtsInView(regions, view) : [];
  $: loadTowns(resolution === "읍·면·동" ?
    [...new Set(districts.map(d => d.code.slice(0,2)))].join(",") : "");
  $: towns = townsInView(townData, districts, view);
  $: hasDistricts = districts.length > 0;
  $: level = !hasDistricts ? "시·도" : resolution === "읍·면·동" && !towns[districts[0].code]
    ? "시·군·구" : resolution;
  $: hoveredPlace = !drag && hovered?.view === view && hovered.level === level ? hovered.title : "";
  $: destination = lifetime ? undefined : correction ?? report.destination;
  $: target = validCoordinates(destination) ? marker(destination, view, keyKR ? pixels : 0) : undefined;
  $: position = target ? relative(target, view) : undefined;
  $: unit = WIDTH / (Math.max(pixels, 1) * view.zoom);
  $: groups = clusterPoints(report.points);
  $: onMap = groups.filter(group => visible(group, view));
  $: shown = new Set(onMap);
  $: overlap = target && !target.edge && onMap.some(point => {
    const origin = project(point);
    return Math.hypot(origin.x - target.x, origin.y - target.y) < 9 * unit;
  });
  $: active = selected && onMap.includes(selected) ? selected : undefined;
  $: list = expanded && onMap.includes(expanded) ? expanded : undefined;
  $: routes = target && destination
    ? onMap.map(group => visibleArc(group, destination, target, view, unit)) : [];
  $: tracks = network(routes);
  $: highlighted = active && routes.length ? [routes[onMap.indexOf(active)]]
    : emphasis ? routes.filter((_, i) => onMap[i].members.some(item => item.country === emphasis?.country
      && (!emphasis.city || (item.city === emphasis.city && item.region === emphasis.region)))) : [];
  $: cities = query.country ? labels(onMap, view, pixels, target, keyKR ? (pixels < 454 ? 39 : 21) : 0) : [];
  $: names = keyKR ? mapNames(view, pixels, level, districts, towns, onMap, cities, target) : [];
  $: records = byCountry(report.countries);
  $: topCountry = Math.max(1, ...report.countries.map(row => row.views));
  $: topPoint = Math.max(1, ...groups.map(row => row.views));
</script>

<svelte:window on:keydown={e => { if (expanded && e.key === "Escape") expanded = undefined; }}/>
<div class="map">
  <div class="chart" data-testid="visit-map" on:wheel|nonpassive={wheel}>
    <div class="plot" bind:clientWidth={pixels}>
      <svg bind:this={map} class:pan={view.zoom > 1} class:dragging={drag !== null} role="group" aria-label="접속 지역 지도"
        viewBox={`${view.x} ${view.y} ${WIDTH / view.zoom} ${HEIGHT / view.zoom}`}
        on:pointerdown={begin} on:pointermove={move} on:pointerup={end}
        on:pointercancel={end} on:lostpointercapture={end}>
        {#each countries as shape}
          {@const row = records.get(shape.code)}
          {#if !(hasDistricts && shape.code === "KR") && !surroundings.has(shape.code) && (shape.code !== country?.code || !detail?.outline)}
            {#if row && !lifetime}
              <path role="button" tabindex="0" class="place" aria-label={`${shape.name} · ${row.views}건`}
                use:filter={placeFilter(row)}
                fill={shade(row.views, topCountry)} d={shape.d}
                on:click={() => { if (!moved) selectRegion(row); }} on:keydown={e => activate(e, () => selectRegion(row))}>
                <title>{shape.name} · {row.views.toLocaleString()}건</title>
              </path>
            {:else}
              <path d={shape.d} fill={row ? shade(row.views, topCountry) : "var(--land)"}>
                <title>{shape.name}{row ? " · " + row.views.toLocaleString() + "회" : ""}</title>
              </path>
            {/if}
          {/if}
        {/each}
        {#if detail?.outline}
          <g transform="scale(.1)" data-testid="visit-region" class="detail">
            {#each [...surroundings.values()] as land}
              <path d={land} class="neighbor"/>
            {/each}
            {#if !hasDistricts}
              <path d={detail.outline} class="coast"/>
              <path d={detail.divisions} class="divisions"/>
            {/if}
          </g>
        {/if}
        {#if hasDistricts}
          <g class="korea" class:wide={level === "시·군"} class:maxed={view.zoom >= limit} transform={KR_TRANSFORM} data-testid="kr-districts">
            {#each districts as district (district.code)}
              <path d={district.d} class="district" class:metropolitan={district.metro} data-code={district.code} role="button"
                tabindex="-1" aria-label={district.title + " 지도 확대"}
                on:pointerenter={() => hovered = {view, level, title:district.title}}
                on:pointerleave={() => hovered = undefined}
                on:click={e => { if (!moved) zoomDistrict(district, e); }}
                on:keydown={e => activate(e, () => zoomDistrict(district))}/>
              {#if level === "읍·면·동"}
                {#each towns[district.code] ?? [] as town (town.name)}
                  {@const title = district.title + " " + town.name}
                  <path d={town.d} class="town" role="button" tabindex="-1" aria-label={title}
                    on:pointerenter={() => hovered = {view, level, title}}
                    on:pointerleave={() => hovered = undefined}
                    on:click={e => { if (!moved) zoomDistrict(district, e); }}
                    on:keydown={e => activate(e, () => zoomDistrict(district))}/>
                {/each}
              {/if}
            {/each}
            {#each regions as state}
              <path class="seams" d={state.seams}/>
            {/each}
          </g>
        {/if}
        {#if tracks}
          <path data-testid="visit-paths" class="paths" class:dim={highlighted.length > 0} data-count={routes.length} d={tracks}/>
          {#if highlighted.length}<path class="paths highlight" d={network(highlighted)}/>{/if}
        {/if}
        {#each groups as group}
          {@const label = caption(group, !!query.country)}
          <circle role="button" tabindex={shown.has(group) ? 0 : -1} class="place" aria-label={`${label} · ${group.views}건`}
            use:filter={placeFilter(query.country && group.members.length === 1 ? group.members[0] : group)}
            cx={project(group).x} cy={project(group).y}
            r={(3.1 + 2.5 * Math.sqrt(group.views / topPoint)) * unit}
            on:pointerenter={() => selected = group} on:pointerleave={() => selected = undefined}
            on:focus={() => selected = group} on:blur={() => selected = undefined}
            on:click={() => { if (!moved) choose(group); }} on:keydown={e => activate(e, () => choose(group))}>
            <title>{label} · {group.views.toLocaleString()}건</title>
          </circle>
        {/each}
      </svg>
      {#each names as label}
        <span class="admin-name" class:major={label.major}
          style:left={label.left + "px"} style:top={label.top + "px"}>{label.text}</span>
      {/each}
      {#if routes.length}
        <VisitTrails {view} paths={highlighted.length ? highlighted : routes}/>
      {/if}
      {#each cities as city}
        <span class="city" style:left={`${city.left}px`} style:top={`${city.top}px`}>{city.text}</span>
      {/each}
      {#if target && position}
        <div class="target" data-testid={target.edge ? "visit-direction" : "visit-destination"}
          class:overlap class:direction={target.edge} class:below={position.y < .16}
          class:at-left={position.x < .1} class:at-right={position.x > .9}
          style:left={`${100 * position.x}%`} style:top={`${100 * position.y}%`}>
          {#if target.edge}
            <i style:transform={`rotate(${target.angle}rad)`}><ArrowRight size={14} strokeWidth={2.5}/></i>
          {/if}
          <span>{target.edge ? "서버 방향" : "서버"}</span>
        </div>
      {/if}
    </div>
    {#if list}
      <div class="overlapping" role="group" aria-label="겹친 접속지">
        <button aria-label="접속지 닫기" class="editor-icon" on:click={() => expanded = undefined}><X size={14}/></button>
        {#each list.members as place}
          <button class="member" on:click={() => selectRegion(place)} use:filter={placeFilter(place)}>
            {placeName(place)} · {place.views.toLocaleString()}건
          </button>
        {/each}
      </div>
    {:else if active}
      <div class="tooltip">{caption(active, !!query.country)}{target ? " → 서버" : ""} · {active.views.toLocaleString()}건</div>
    {:else if hoveredPlace}
      <div class="tooltip" data-testid="kr-place">{hoveredPlace}</div>
    {/if}
    <div class="controls">
      <button class="editor-icon" aria-label="지도 확대" title="지도 확대" disabled={view.zoom >= limit} on:click={() => view = scale(view, 2, .5, .5, limit)}><Plus size={15}/></button>
      <button class="editor-icon" aria-label="지도 축소" title="지도 축소" disabled={view.zoom === 1} on:click={() => view = scale(view, .5, .5, .5, limit)}><Minus size={15}/></button>
      <button class="editor-icon" aria-label="지도 원래 크기" title="지도 원래 크기" disabled={view.zoom === 1} on:click={() => view = HOME}><Scan size={14}/></button>
    </div>
    {#if keyKR}<KoreaCredit {level}/>{/if}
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
    container-type:inline-size;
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
  .target.direction { width:19px; height:19px; color:var(--primary-color); display:grid; place-items:center; box-shadow:0 0 0 1.5px var(--ocean); }
  .direction i { display:grid; }
  .city { position:absolute; pointer-events:none; font:11px/18px var(--font-ui); font-weight:500; white-space:nowrap; padding:0 4px; border-radius:3px; background:color-mix(in srgb, var(--primary-color) 82%, transparent); }
  .overlapping { position:absolute; right:8px; top:8px; max-width:75%; max-height:75%; overflow:auto; background:var(--primary-color); border:1px solid var(--border-color); border-radius:4px; padding:5px; z-index:1; }
  .overlapping .editor-icon { display:flex; margin-left:auto; }
  .member { display:block; text-align:left; width:100%; border:none; font:12px var(--font-ui); color:inherit; background:none; padding:6px; }
  .member:hover { background:var(--list-hover); }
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
  .neighbor { fill:var(--land); }
  .coast { fill:color-mix(in srgb, var(--accent-color) 17%, var(--land)); stroke:var(--muted-fg); stroke-width:.7; }
  .divisions { fill:none; stroke:var(--muted-fg); stroke-width:.65; opacity:.56; }
  .district { fill:color-mix(in srgb, var(--accent-color) 13%, var(--land));
    stroke:color-mix(in srgb, var(--muted-fg) 64%, var(--land)); stroke-width:.78; stroke-linejoin:round; }
  .district.metropolitan { fill:color-mix(in srgb, var(--accent-color) 22%, var(--land)); }
  .wide .district { stroke-width:.5; }
  .district:hover, .district:focus-visible {
    fill:color-mix(in srgb, var(--accent-color) 32%, var(--land)); cursor:zoom-in;
  }
  .town { fill:transparent; stroke:var(--muted-fg); stroke-opacity:.3; stroke-width:.57;
    stroke-linejoin:round; cursor:zoom-in; }
  .town:hover { fill:var(--accent-color); fill-opacity:.23; stroke-opacity:1; stroke-width:1; }
  .maxed .district:hover,.maxed .town { cursor:grab; }
  svg.dragging .district,svg.dragging .town { cursor:grabbing; }
  .seams { pointer-events:none; fill:none; stroke:var(--muted-fg); opacity:.87; stroke-width:1.25; }
  .admin-name {
    position:absolute; pointer-events:none; white-space:nowrap; user-select:none; transform:translate(-50%,-50%);
    font:500 11px/16px var(--font-ui); color:color-mix(in srgb, var(--reverse-primary-color) 76%, var(--land));
    text-shadow:0 1px 2px var(--primary-color), 0 0 3px var(--primary-color);
  }
  .admin-name.major { font-size:12px; font-weight:600; }
  .paths { pointer-events:none; fill:none; stroke:var(--arrival); stroke-width:.9; opacity:.72; stroke-linecap:round; }
  .paths.dim { opacity:.34; }
  .paths.highlight { opacity:1; stroke-width:1.1; }
  .detail { pointer-events:none; }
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
