<script lang="ts">
  // B74/B75. All state, including IP filters, belongs to this one workspace tab.
  import { onDestroy, onMount, tick } from "svelte";
  import { RefreshCw, Search, X } from "lucide-svelte";
  import { session } from "../workspace/session";
  import { VisitGroup as Group, type VisitQuery, type VisitReport } from "../types/generated";
  import { countryName, placeName } from "./places";
  import VisitMap from "./VisitMap.svelte";
  import type { Coordinates } from "./mapGeometry";
  import VisitTable from "./VisitTable.svelte";

  const { tools, site } = session();
  const groups = [
    { group: Group.Events, label: "방문 기록" },
    { group: Group.Addresses, label: "IP별" },
    { group: Group.Pages, label: "페이지별" },
    { group: Group.Locations, label: "지역별" },
  ];
  const aggregates = [{ group: Group.Posts, label: "글별 누적" }, { group: Group.Regions, label: "지역별 누적" }];
  const fmt = (n: number) => n.toLocaleString("ko-KR");
  const initial: VisitQuery = { group: Group.Events, days: 7, page: 0 };
  let query = initial;
  let report: VisitReport | null = null;
  let correction: Coordinates | undefined;
  let search = "";
  let busy = false;
  let error = "";
  let revision = 0;
  let tableAnchor: HTMLDivElement;
  $: lifetime = query.group === Group.Posts || query.group === Group.Regions;
  $: filtered = !!(query.ip || query.country || query.path);
  $: countryList = [...(report?.countries ?? [])].sort((a, b) => b.views - a.views).slice(0, 6);
  $: max = countryList[0]?.views || 1;
  $: region = query.country ? placeName(query) : "";

  async function load(next: VisitQuery, scrollToRows = false) {
    const current = ++revision;
    busy = true;
    error = "";
    try {
      const data = await tools.visitors(next);
      if (current !== revision) return;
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
      if (current === revision) busy = false;
    }
  }
  function change(filter: Partial<VisitQuery>, scroll = false) {
    load({ ...query, ...filter, page: 0 }, scroll);
  }
  function select(filter: Partial<VisitQuery>) {
    change({ ...filter, group: Group.Events });
  }
  function period(value: string) {
    if (value === "lifetime") load({ ...initial, group: Group.Posts });
    else change({days: Number(value), group: lifetime ? Group.Events : query.group});
  }
  function filterCountry(place: { country: string; region?: string; city?: string }) {
    select({ country: place.country, region: place.city ? place.region || "" : undefined, city: place.city });
  }
  const origin = site.site_url?.replace(/^https?:\/\//, "").replace(/\/$/, "");
  onMount(() => { load(initial); });
  onDestroy(() => { revision++; });
</script>

<section class="visits" aria-label="방문 분석" aria-busy={busy}>
  <div class="inner">
    <header>
      <h1>방문 통계</h1>
      <span class="host">{origin || "innk"}</span>
      <div class="buttons">
        <select aria-label="통계 기간" value={lifetime ? "lifetime" : String(query.days)}
          disabled={busy || !report?.available} on:change={e => period(e.currentTarget.value)}>
          <option value="1">최근 24시간</option>
          <option value="7">최근 7일</option>
          <option value="30">최근 30일</option>
          <option value="0">전체 기간</option>
          <option value="lifetime">누적 합계</option>
        </select>
        <button title="통계 새로고침" class="editor-icon" aria-label="통계 새로고침" disabled={busy}
          on:click={() => load(query)}><RefreshCw size={15}/></button>
      </div>
    </header>
    {#if error}<p class="notice" role="alert">{error}</p>{/if}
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
        </div>
        <div class="geography">
          <VisitMap {report} {lifetime} bind:correction focus={query.ip || region ? JSON.stringify([query.ip, region]) : ""} selectRegion={filterCountry}/>
          <div class="locations">
            <h2>{lifetime ? "국가별 누적 조회" : "국가별 활동"}</h2>
            {#each countryList as place}
              <button class="rank" disabled={lifetime || busy} on:click={() => filterCountry(place)}>
                <span>{countryName(place.country)}</span><b>{fmt(place.views)}</b>
                <i style:width={`${100 * place.views / max}%`}></i>
              </button>
            {:else}
              <p>조회된 지역이 없습니다.</p>
            {/each}
            <p>
              {#if lifetime}누적 통계는 국가·도시 합계만 남아 있어 도시 좌표와 IP를 표시할 수 없습니다.
              {:else if !report.geo && !report.points.length}위치 DB가 설정되지 않았습니다. <code>geoip_db</code>를 설정하면 이후 접속 지역을 추정합니다.
              {:else if !report.points.length}선택한 기간에 좌표가 있는 방문이 없습니다. 내부망과 위치 미확인 IP는 표에만 표시합니다.
              {:else}주황색 점은 IP로 추정한 접속지입니다. {report.truncated_map ? "활동량 상위 600곳을 표시합니다." : "점이나 국가를 눌러 기록을 좁힐 수 있습니다."}
                {#if report.destination || correction}빛의 궤적은 선택한 기간의 기록을 재생합니다.{/if}
              {/if}
            </p>
          </div>
        </div>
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
        {#if filtered}
          <div class="filters">
            {#if query.ip}<button on:click={() => change({ip:undefined})}>{query.ip}<X size={13}/></button>{/if}
            {#if region}<button on:click={() => change({country:undefined,region:undefined,city:undefined})}>{region}<X size={13}/></button>{/if}
            {#if query.path}<button on:click={() => change({path:undefined})}>{query.path}<X size={13}/></button>{/if}
            <button class="reset" on:click={() => load({...initial,days:query.days})}>필터 초기화</button>
          </div>
        {/if}
        <VisitTable {query} {report} {select} turn={page => load({...query, page}, true)}/>
        <aside>
          {#if !lifetime}
            고유 IP는 같은 IP를 한 번만 셉니다. 여러 명이 한 IP를 공유할 수 있습니다.
            조회 기간을 바꿔도 기록은 삭제되지 않습니다.
            시간은 이 기기 기준입니다.
          {/if}
          페이지 조회에는 잠금 화면이 포함됩니다. 본문 조회는 글을 열었을 때만 셉니다.
        </aside>
      </div>
    {/if}
  </div>
</section>

<style>
  .visits { container-type:inline-size; flex:1; overflow:auto; min-height:0; background:var(--primary-color); color:var(--reverse-primary-color); font:13px/1.5 var(--font-ui); user-select:text; }
  .inner { max-width:1120px; margin:0 auto; padding:20px clamp(14px,3cqi,38px) 36px; }
  header,.buttons,.view,nav,form,.filters,.filters button { display:flex; align-items:center; }
  header,.view,.filters { gap:10px; flex-wrap:wrap; }
  h1,h2,p { margin:0; }
  h1 { font-weight:600; font-size:18px; }
  .host,.locations p,aside { color:var(--muted-fg); font-size:12px; }
  .host { overflow:hidden; white-space:nowrap; text-overflow:ellipsis; max-width:45%; }
  .buttons { margin-left:auto; gap:8px; }
  select,form { border:1px solid var(--input-border); background:var(--input-bg-color); color:var(--reverse-primary-color); border-radius:3px; font:inherit; }
  select { padding:4px 6px; }
  .notice { font-size:12px; margin-top:12px; background:var(--secondary-color); padding:8px 12px; border-left:2px solid var(--warning-color); }
  .pending { opacity:.7; pointer-events:none; }
  .totals { display:grid; grid-template-columns:repeat(3, 1fr); margin:20px 0; }
  .totals.lifetime { grid-template-columns:repeat(2, 1fr); }
  .totals > div { border-left:1px solid var(--border-color); display:flex; flex-direction:column; padding-left:clamp(10px,3cqi,40px); }
  .totals > div:first-child { border-left:0; padding-left:0; }
  .totals span { color:var(--muted-fg); font-size:12px; }
  strong { font-size:clamp(18px,3.3cqi,27px); font-variant-numeric:tabular-nums; line-height:1.3; font-weight:600; }
  .geography { display:grid; grid-template-columns:minmax(0,1fr) minmax(190px,26%); border:1px solid var(--border-color); border-radius:4px; overflow:hidden; }
  .locations { display:flex; flex-direction:column; gap:10px; padding:14px 16px; border-left:1px solid var(--border-color); }
  h2 { font-size:13px; font-weight:600; }
  .locations p { margin-top:auto; font-size:11px; }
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
  nav { gap:16px; }
  nav button { padding:6px 0; background:none; border:0; border-bottom:2px solid transparent; border-radius:0; font:inherit; color:var(--muted-fg); white-space:nowrap; }
  nav button[aria-pressed="true"] { border-color:var(--accent-color); color:var(--reverse-primary-color); }
  form { padding-right:2px; }
  form:focus-within { border-color:var(--accent-color); }
  form input { width:148px; padding:4px 8px; font:12px var(--font-ui); color:inherit; background:transparent; border:0; outline:none; }
  .filters { gap:5px; padding:3px 0 10px; }
  .filters button { background:var(--accent-tint); color:var(--accent-strong); font:12px var(--font-ui); border:0; gap:6px; padding:5px 8px; border-radius:3px; overflow-wrap:anywhere; }
  .filters .reset { background:transparent; color:var(--muted-fg); }
  @container (max-width:640px) {
    .geography { grid-template-columns:1fr; }
    .locations { border-left:0; border-top:1px solid var(--border-color); display:grid; grid-template-columns:1fr 1fr; }
    .locations h2,.locations p { grid-column:1 / -1; }
    .host { display:none; }
    nav { gap:12px; }
  }
</style>
