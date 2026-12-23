<script lang="ts">
  // B74/B75/B146/B147/B170. The report is transient. Its conditions belong to this connection.
  import { onDestroy, onMount, tick } from "svelte";
  import { ChevronLeft, RefreshCw, Search, X } from "lucide-svelte";
  import { changeFilters, describeFilter, excludeValue, filterAction, placeFilter, type MenuTarget } from "./visitFilters";
  import VisitFilterMenu from "./VisitFilterMenu.svelte";
  import { session } from "../workspace/session";
  import { VisitGroup as Group, type VisitQuery, type VisitReport } from "../types/generated";
  import { countryName, placeName, sourceName } from "./places";
  import VisitMap from "./VisitMap.svelte";
  import type { Location } from "./visitGeometry";
  import type { Coordinates } from "./mapGeometry";
  import ActivityControls from "./ActivityControls.svelte";
  import VisitTable from "./VisitTable.svelte";

  const { tools, site } = session();
  // B156. The same section names appear in the editor and activity history.
  const pages: Record<string, string> = { "/": "홈", "/guestbook/": "방명록" };
  for (const section of site.capabilities.content_sections ?? []) pages["/" + section.id + "/"] = section.label;
  const groups = [
    { group: Group.Events, label: "방문 기록" },
    { group: Group.Addresses, label: "IP별" },
    { group: Group.Pages, label: "페이지별" },
    { group: Group.Locations, label: "지역별" },
    { group: Group.Referrers, label: "유입 경로" },
  ];
  const aggregates = [{ group: Group.Posts, label: "글별 누적" }, { group: Group.Regions, label: "지역별 누적" }];
  const fmt = (n: number) => n.toLocaleString("ko-KR");
  const initial: VisitQuery = { group: Group.Events, days: 1, page: 0 };
  let lastDetail = initial;
  let preferenceError = "";
  let savePending = false;
  let query = initial;
  let report: VisitReport | null = null;
  let correction: Coordinates | undefined;
  let search = "";
  let mapOpen = true;
  let emphasis: Location | undefined;
  let busy = false;
  let error = "";
  let revision = 0;
  let pending: VisitQuery | undefined;
  let tableAnchor: HTMLDivElement;
  $: lifetime = query.group === Group.Posts || query.group === Group.Regions;
  $: filtered = !!(query.ip || query.country || query.path || query.referrer || query.client_name || query.exclude?.length);
  // B169. Browsing the map is local to the map. The table, counts, filters and
  // notification builder always read query/report, never the zoomed view.
  let mapRevision = 0;
  let zoom: Location | undefined;
  let detail: Pick<VisitReport, "points" | "places" | "truncated_map"> | undefined;
  let mapBusy = false;
  $: mapQuery = zoom ? {...query, ...placeFilter(zoom)} : query;
  $: mapReport = report && zoom ? focusedReport(report, zoom, detail) : report;
  $: ranks = mapQuery.country ? mapReport?.places ?? []
    : [...(report?.countries ?? [])].sort((a, b) => b.views - a.views);
  $: max = ranks[0]?.views || 1;
  $: country = mapQuery.country ? countryName(mapReport?.countries[0]?.country_code || mapQuery.country) : "";
  $: region = query.country ? placeName(query) : "";

  function focusedReport(data: VisitReport, place: Location, info: typeof detail) {
    const {points, places, truncated_map} = info ?? data;
    const match = (p: Location) => p.country === place.country &&
      (!place.city || (p.city === place.city && (p.region || "") === (place.region || "")));
    return {...data, points:points.filter(match), places:places.filter(match), truncated_map,
      countries:data.countries.filter(c => c.country === place.country)};
  }
  function resetMap() {
    mapRevision++;
    zoom = detail = emphasis = undefined;
    mapBusy = false;
  }
  async function focusMap(place: Location) {
    if (busy || lifetime) return;
    const current = ++mapRevision;
    if (place.country === mapQuery.country) {
      mapBusy = false;
      if (place.city && !query.city) zoom = place;
      return;
    }
    mapBusy = true;
    try {
      // The world report intentionally carries only one coordinate per country.
      const {points, places, truncated_map} = await tools.visitors(query, place.country);
      if (current !== mapRevision) return;
      detail = {points, places, truncated_map};
      zoom = {country:place.country};
    } catch (e) {
      if (current === mapRevision) error = e instanceof Error ? e.message : String(e);
    } finally {
      if (current === mapRevision) mapBusy = false;
    }
  }
  function up() {
    if (zoom?.city && !query.country) zoom = {country:zoom.country};
    else resetMap();
  }
  // B170. Never write incomplete input, a failed query, map navigation or
  // lifetime aggregates. Keep the last detail filters while viewing totals.
  const conditions = (q: VisitQuery) => JSON.stringify({...q, group:undefined, page:undefined, days:undefined});
  async function start() {
    const current = ++revision;
    busy = true;
    try {
      const saved = await tools.visitFilters();
      if (current !== revision) return;
      lastDetail = saved ?? initial;
    } catch {
      preferenceError = "이 기기에 저장한 방문 필터를 읽지 못했습니다.";
    }
    if (current === revision) await load(lastDetail);
  }
  async function remember(next: VisitQuery) {
    try {
      await tools.visitFilters(next);
      savePending = false;
      preferenceError = "";
    } catch {
      savePending = true;
      preferenceError = "현재 필터를 이 기기에 저장하지 못했습니다. 클라이언트 설정 파일을 확인하세요.";
    }
  }
  async function load(next: VisitQuery, scrollToRows = false) {
    const current = ++revision;
    mapRevision++;
    mapBusy = false;
    pending = next;
    busy = true;
    error = "";
    try {
      const data = await tools.visitors(next);
      if (current !== revision) return;
      const totals = next.group === Group.Posts || next.group === Group.Regions;
      if (!totals) {
        if (savePending || conditions(next) !== conditions(lastDetail)) await remember(next);
        if (current !== revision) return;
        lastDetail = next;
      }
      // Keep a map view across paging and grouping, discard stale data on refresh.
      if (next === query || lifetime !== totals || next.days !== query.days
        || conditions(next) !== conditions(query)) resetMap();
      emphasis = undefined;
      query = { ...next, page: data.page };
      report = data;
      search = query.ip ?? "";
      if (scrollToRows) {
        await tick();
        tableAnchor?.scrollIntoView({block: "start"});
      }
    } catch (e) {
      if (current === revision) error = e instanceof Error ? e.message : String(e);
    } finally {
      if (current === revision) {
        pending = undefined;
        busy = false;
      }
    }
  }
  function change(filter: Partial<VisitQuery>, scroll = false) {
    load(changeFilters(pending || query, filter), scroll);
  }
  function select(filter: Partial<VisitQuery>) {
    change({ ...filter, group: Group.Events });
  }
  function period(value: string) {
    if (value === "lifetime") load({ ...initial, group: Group.Posts });
    else if (lifetime) load({...lastDetail, group:Group.Events, page:0, days:Number(value)});
    else change({days: Number(value)});
  }
  // B160. Activity rows, grouping tables and the map's country list share one menu.
  let menu: MenuTarget | undefined;
  const filter = filterAction(target => menu = target);
  function choose(omit: boolean) {
    const target = menu;
    menu = undefined;
    if (!target) return;
    if (omit) change(excludeValue(query, target.item));
    else select(target.filter);
  }
  const origin = site.site_url?.replace(/^https?:\/\//, "").replace(/\/$/, "");
  onMount(() => { void start(); });
  onDestroy(() => { revision++; mapRevision++; });
</script>

<section class="visits" aria-label="방문 분석" aria-busy={busy}>
  <div class="inner">
    <header>
      <h1>방문 통계</h1>
      <span class="host">{origin || "innk"}</span>
      <div class="buttons">
        <button class="map-toggle" aria-expanded={mapOpen} on:click={()=> mapOpen=!mapOpen}>
          {mapOpen ? "지도 접기" : "지도 펼치기"}
        </button>
        <select aria-label="통계 기간" value={lifetime ? "lifetime" : String(query.days)}
          disabled={busy || !report?.available} on:change={e => period(e.currentTarget.value)}>
          <option value="1">최근 24시간</option>
          <option value="7">최근 7일</option>
          <option value="30">최근 30일</option>
          <option value="0">전체 기간</option>
          <option value="lifetime">누적 합계</option>
        </select>
        <button title="통계 새로고침" class="editor-icon" aria-label="통계 새로고침" disabled={busy}
          on:click={() => load(report ? query : lastDetail)}><RefreshCw size={15}/></button>
      </div>
    </header>
    {#if preferenceError}<p class="notice" role="status">{preferenceError}</p>{/if}
    {#if error}
      <p class="notice" role="alert">
        {error}
        {#if !report && lastDetail !== initial}
          <button class="map-toggle" on:click={() => load(initial)}>저장한 필터 초기화</button>
        {/if}
      </p>
    {/if}
    {#if !report}
      {#if busy}<p role="status">통계를 읽고 있습니다…</p>{/if}
    {:else if !report.available}
      <p class="notice">저장된 통계 DB가 없습니다. innk 설정에 <code>database</code> 경로와 <code>[features]</code>의
        <code>visits = true</code>를 지정하고 서버를 실행하세요. IP별 내역은 설정 상단의 <code>visit_details = true</code>로 켤 수 있습니다.</p>
    {:else}
      {#if !report.tracking || !report.details}
        <p class="notice">{report.tracking ? "현재 누적 합계만 기록합니다." : "현재 방문 통계 수집이 꺼져 있습니다."}
          IP와 경로를 기록하려면 설정 상단의 <code>visit_details = true</code>와
          <code>[features]</code>의 <code>visits = true</code>를 지정하고 서버를 재시작하세요.</p>
      {/if}
      {#if !lifetime && !report.has_history && (report.all_views || report.all_reads)}
        <p class="notice">저장된 상세 기록이 없습니다. 기간 메뉴의 <b>누적 합계</b>에서 이전 집계를 볼 수 있습니다.</p>
      {/if}
      <div class:pending={busy}>
        <div class="totals" class:lifetime>
          {#if !lifetime}<div><span>고유 IP</span><strong data-testid="unique-visitors">{fmt(report.visitors)}</strong></div>{/if}
          <div><span>{lifetime ? "누적 페이지 조회" : "페이지 조회"}</span><strong data-testid="page-views">{fmt(lifetime ? report.all_views : report.views)}</strong></div>
          <div><span>{lifetime ? "누적 본문 조회" : "본문 조회"}</span><strong data-testid="article-views">{fmt(lifetime ? report.all_reads : report.reads)}</strong></div>
          {#if !lifetime}
            <button class:has-failures={report.failures>0} disabled={busy} aria-label="비밀번호 실패 기록"
              title="우클릭으로 비밀번호 실패 필터 선택" use:filter={{activity:"password_failed"}}>
              <span>비밀번호 실패</span>
              <strong data-testid="password-failures">{fmt(report.failures)}</strong>
            </button>
          {/if}
        </div>
        {#if mapOpen && mapReport}
        <div class="geography" aria-busy={mapBusy}>
          <VisitMap report={mapReport} {lifetime} query={mapQuery} {emphasis} {filter} bind:correction selectRegion={focusMap}/>
          <div class="locations">
            {#if zoom}
              <button class="back" on:click={up} disabled={busy}>
                <ChevronLeft size={14}/>{zoom.city ? country + " 전체" : "전체 국가"}
              </button>
            {/if}
            <h2>{lifetime ? "국가별 누적 조회" : country ? country + " · 지역별 활동" : "국가별 활동"} <span>{fmt(ranks.length)}</span></h2>
            {#key placeName(mapQuery)}
            <div class="ranks" aria-label={country ? "접속 지역 선택" : "접속 국가 선택"}>
            {#each ranks as place}
              {@const label = "city" in place ? placeName({region:place.region,city:place.city}) : countryName(place.country_code || place.country)}
              <button class="rank" title={label + " · 지도에서 보기"} disabled={lifetime || busy}
                on:click={() => focusMap(place)} use:filter={lifetime ? undefined : placeFilter(place)}
                on:pointerenter={() => emphasis = place} on:pointerleave={() => emphasis = undefined}
                on:focus={() => emphasis = place} on:blur={() => emphasis = undefined}>
                <span>{label}</span><b>{fmt(place.views)}</b>
                <i style:width={`${100 * place.views / max}%`}></i>
              </button>
            {:else}
              <p>조회된 지역이 없습니다.</p>
            {/each}
            </div>
            {/key}
            <p>
              {#if lifetime}누적 통계는 국가·도시 합계만 남아 있어 도시 좌표와 IP를 표시할 수 없습니다.
              {:else if mapBusy}접속 지역을 불러오는 중입니다…
              {:else if !report.geo && !mapReport.points.length}위치 DB가 설정되지 않았습니다. <code>geoip_db</code>를 설정하면 이후 접속 지역을 추정합니다.
              {:else if !mapReport.points.length}선택한 지역이나 기간에 좌표가 있는 방문이 없습니다. 내부망과 위치 미확인 IP는 표에만 표시합니다.
              {:else}{country ? "주황색 점은 IP로 추정한 접속지입니다." : "국가마다 접속이 가장 많았던 위치에 점 하나를 표시합니다."}
                클릭하면 지도를 확대하고 우클릭하면 필터를 선택할 수 있습니다.
                {#if mapReport.truncated_map}활동량 상위 600곳을 표시합니다.{/if}
                {#if report.destination || correction}빛은 선택한 기간의 기록을 재생합니다.{:else}도착 위치를 지정하면 경로가 표시됩니다.{/if}
              {/if}
            </p>
          </div>
        </div>
        {/if}
        <div class="view" bind:this={tableAnchor}>
          <nav aria-label="통계 보기">
            {#each lifetime ? aggregates : groups as mode}
              <button disabled={busy} aria-pressed={mode.group === query.group}
                on:click={() => change({group: mode.group})}>{mode.label}</button>
            {/each}
          </nav>
          {#if !lifetime}
            <form on:submit|preventDefault={() => select({ip: search.trim() || undefined})}>
              <input aria-label="IP 주소 검색" placeholder="IP 주소 검색" bind:value={search} spellcheck="false"/>
              <button class="editor-icon" type="submit" disabled={busy} title="IP 검색" aria-label="IP 검색"><Search size={14}/></button>
            </form>
          {/if}
        </div>
        {#if !lifetime}
          <ActivityControls query={pending || query} {busy} {change} reset={()=>load({...initial,days:query.days})}/>
        {/if}
        {#if filtered}
          <div class="filters">
            {#each query.exclude ?? [] as item, index}
              {@const text = describeFilter(item)}
              <button class="excluded" aria-label={"제외 필터 해제 · " + text} title={text + " 제외 해제"}
                on:click={() => change({exclude:query.exclude?.filter((_, i) => i !== index)})}>
                <span>제외</span>{text}<X size={13}/>
              </button>
            {/each}
            {#if query.client_name}
              <button aria-label={"프로그램 필터 해제 · " + query.client_name} on:click={() => change({client_name:undefined})}>
                프로그램 · {query.client_name}<X size={13}/>
              </button>
            {/if}
            {#if query.ip}<button on:click={() => change({ip:undefined})}>{query.ip}<X size={13}/></button>{/if}
            {#if region}<button on:click={() => change({country:undefined,region:undefined,city:undefined})}>{region}<X size={13}/></button>{/if}
            {#if query.referrer}<button on:click={() => change({referrer:undefined})}>유입 · {sourceName(query.referrer)}<X size={13}/></button>{/if}
            {#if query.path}<button on:click={() => change({path:undefined})}>{query.path}<X size={13}/></button>{/if}
          </div>
        {/if}
        <VisitTable {pages} {query} {report} {filter} turn={page => load({...query, page}, true)}/>
        <details>
          <summary>집계 기준과 유입 경로 안내</summary>
          <ul>
            <li>시각은 이 기기 기준입니다. 기간을 바꿔도 저장된 기록은 유지됩니다.</li>
            <li>페이지 조회에는 잠금 화면이 포함됩니다. 비밀번호 실패는 지도와 기록에만 반영합니다.</li>
            {#if !lifetime}
              <li>고유 IP는 중복을 제외한 주소 수입니다. 여러 사람이 같은 IP를 쓸 수 있습니다.</li>
              <li>INN은 사이트 보기로 연 방문입니다. INN 제외 조건에는 출처가 확인되지 않은 방문도 포함됩니다.</li>
              <li>표, 지도, 지역 목록이나 비밀번호 실패 건수에서 우클릭 또는 Shift+F10으로 필터를 추가하거나 제외할 수 있습니다.</li>
              <li>적용한 필터와 검색어는 이 기기의 연결별 설정에 저장됩니다. 필터 초기화로 지울 수 있습니다. 다시 열면 최근 24시간부터 표시합니다.</li>
              <li>글을 누르면 INN에서 해당 파일을 엽니다. IP를 누르면 기본 브라우저에서 IPinfo로 해당 주소를 조회합니다.</li>
              <li>외부 도메인에 마우스를 올리면 저장된 유입 주소가 보입니다. 유입 경로 표에서는 가장 최근 방문의 주소가 나옵니다. 클릭하면 쿼리를 제외한 도메인과 경로를 Google에서 검색합니다.</li>
              <li>접속 유형이나 프로그램 이름에 마우스를 올리면 저장된 User-Agent를 볼 수 있습니다.</li>
              <li>프로그램과 직접 실행 여부는 추정값입니다.</li>
            {/if}
          </ul>
        </details>
      </div>
    {/if}
  </div>
</section>

{#if menu}
  {#key menu}
    <VisitFilterMenu target={menu} {choose} close={() => menu = undefined}/>
  {/key}
{/if}

<style>
  .visits { container-type:inline-size; flex:1; overflow:auto; min-height:0; background:var(--primary-color); color:var(--reverse-primary-color); font:13px/1.5 var(--font-ui); user-select:text; }
  .inner { max-width:1120px; margin:0 auto; padding:20px clamp(14px,3cqi,38px) 36px; }
  header,.buttons,.view,nav,form,.filters,.filters button { display:flex; align-items:center; }
  header,.view,.filters { gap:10px; flex-wrap:wrap; }
  h1,h2,p { margin:0; }
  h1 { font-weight:600; font-size:18px; }
  .host,.locations p,details { color:var(--muted-fg); font-size:12px; }
  summary { cursor:pointer; padding:6px 0; }
  ul { padding-left:20px; margin:4px 0 10px; line-height:1.75; }
  .host { overflow:hidden; white-space:nowrap; text-overflow:ellipsis; max-width:45%; }
  .buttons { margin-left:auto; gap:8px; }
  select,form { border:1px solid var(--input-border); background:var(--input-bg-color); color:var(--reverse-primary-color); border-radius:3px; font:inherit; }
  select { padding:4px 6px; }
  .notice { font-size:12px; margin-top:12px; background:var(--secondary-color); padding:8px 12px; border-left:2px solid var(--warning-color); }
  .pending { opacity:.7; pointer-events:none; }
  .totals { display:grid; grid-template-columns:repeat(4, minmax(0,1fr)); margin:18px 0; }
  .map-toggle,.totals button { color:inherit; font:inherit; border:0; padding:0; background:none; text-align:left; }
  .map-toggle { padding:4px 8px; font-size:12px; color:var(--muted-fg); }
  .map-toggle:hover { color:var(--accent-strong); }
  .totals button { cursor:context-menu; }
  .totals button.has-failures strong { color:var(--error-color); }
  .totals button:focus-visible,.map-toggle:focus-visible { outline:1px solid var(--accent-strong); }
  .totals.lifetime { grid-template-columns:repeat(2, 1fr); }
  .totals > div,.totals > button { border-left:1px solid var(--border-color); display:flex; flex-direction:column; padding-left:clamp(10px,3cqi,40px); }
  .totals > div:first-child { border-left:0; padding-left:0; }
  .totals span { color:var(--muted-fg); font-size:12px; }
  strong { font-size:clamp(18px,3.3cqi,27px); font-variant-numeric:tabular-nums; line-height:1.3; font-weight:600; }
  .geography { display:grid; grid-template-columns:minmax(0,1fr) minmax(190px,26%); border:1px solid var(--border-color); border-radius:4px; overflow:hidden; }
  .locations { min-width:0; display:flex; flex-direction:column; gap:10px; padding:14px 16px; border-left:1px solid var(--border-color); }
  h2 { font-size:13px; font-weight:600; }
  .locations p { margin-top:auto; font-size:11px; }
  .locations h2 span { font-weight:400; color:var(--muted-fg); padding-left:3px; font-variant-numeric:tabular-nums; }
  .ranks { display:flex; flex-direction:column; gap:9px; overflow:auto; max-height:215px; scrollbar-width:thin; padding-right:5px; }
  .ranks .rank { flex-shrink:0; }
  .back { color:var(--accent-strong); border:none; background:none; padding:0; display:flex; gap:3px; font:inherit; font-size:12px; align-items:center; align-self:flex-start; }
  .back:hover { text-decoration:underline; }
  .rank { background:none; color:inherit; border:0; border-radius:0; display:flex; align-items:center; justify-content:space-between; font:inherit; font-size:12px; padding:0 0 5px; position:relative; }
  .rank::before,.rank i { position:absolute; bottom:0; left:0; height:3px; border-radius:2px; }
  .rank::before { content:""; width:100%; background:var(--tertiary-color); }
  .rank i { background:var(--accent-color); }
  .rank span { min-width:0; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  .rank b { font-weight:500; padding-left:4px; }
  .rank:hover:not(:disabled),nav button:hover:not(:disabled) { color:var(--accent-strong); }
  .rank:disabled { cursor:default; opacity:1; }
  .rank:disabled i { background:var(--muted-fg); }
  .view { justify-content:space-between; margin:18px 0 8px; scroll-margin-top:12px; }
  nav { gap:16px; flex-wrap:wrap; }
  nav button { padding:6px 0; background:none; border:0; border-bottom:2px solid transparent; border-radius:0; font:inherit; color:var(--muted-fg); white-space:nowrap; }
  nav button[aria-pressed="true"] { border-color:var(--accent-color); color:var(--reverse-primary-color); }
  form { padding-right:2px; }
  form:focus-within { border-color:var(--accent-color); }
  form input { width:148px; padding:4px 8px; font:12px var(--font-ui); color:inherit; background:transparent; border:0; outline:none; }
  .filters { gap:5px; padding:3px 0 10px; }
  .filters button.excluded { max-width:100%; background:color-mix(in srgb,var(--warning-color) 12%,transparent);
    color:var(--reverse-primary-color); }
  .filters button.excluded span { color:var(--warning-color); font-weight:600; white-space:nowrap; }
  .filters button :global(svg) { flex:none; }
  .filters button:hover { outline:1px solid currentColor; }
  .filters button { background:var(--accent-tint); color:var(--accent-strong); font:12px var(--font-ui); border:0; gap:6px; padding:5px 8px; border-radius:3px; overflow-wrap:anywhere; }
  @container (max-width:490px) {
    .totals { grid-template-columns:repeat(2,minmax(0,1fr)); gap:10px 0; }
    .totals > div:nth-child(3) { padding-left:0; border-left:0; }
  }
  @container (min-width:1020px) { .ranks { max-height:279px; } }
  @container (max-width:640px) {
    .geography { grid-template-columns:1fr; }
    .locations { border-left:0; border-top:1px solid var(--border-color); display:grid; grid-template-columns:1fr 1fr; }
    .locations h2,.locations p,.back,.ranks { grid-column:1 / -1; }
    .ranks { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); max-height:130px; }
    .ranks .rank { min-width:0; }
    .host { display:none; }
    nav { gap:12px; }
  }
</style>
