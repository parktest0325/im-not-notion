<script lang="ts">
  import { placeName, sourceName } from "./places";
  import { ChevronLeft, ChevronRight } from "lucide-svelte";
  import { VisitGroup as Group, type VisitQuery, type VisitReport } from "../types/generated";
  export let query: VisitQuery;
  export let report: VisitReport;
  export let select: (filter: Partial<VisitQuery>) => void;
  export let turn: (page: number) => void;
  const kinds: Record<string, string> = { page: "페이지", post: "본문", locked: "잠금 화면", unlock: "보호글 열람" };
  const clock = new Intl.DateTimeFormat("ko-KR", {
    year:"numeric", month:"2-digit", day:"2-digit",
    hour:"2-digit", minute:"2-digit", second:"2-digit", hourCycle:"h23"
  });
  const format = (value?: number) => value?.toLocaleString("ko-KR") ?? "—";
  const localDate = (stamp?: number) => stamp ? clock.format(stamp * 1000) : "—";
  const pages: Record<string, string> = { "/": "홈", "/blog/": "블로그", "/guestbook/": "방명록", "/projects/": "프로젝트" };
  function address(value?: string) {
    if (!value) return "";
    try { return decodeURI(value); } catch { return value; }
  }
  $: group = query.group;
  $: sources = group === Group.Events || group === Group.Referrers;
  $: ip = group === Group.Events || group === Group.Addresses;
  $: area = ip || group === Group.Locations || group === Group.Regions;
  $: path = ip || group === Group.Pages || group === Group.Posts;
  $: total = group === Group.Regions || group === Group.Posts;
  $: last = Math.max(1, Math.ceil(report.total / report.page_size));
  let table: HTMLDivElement;
  function change(page: number) {
    turn(page);
    table.scrollIntoView({block: "nearest"});
  }
</script>

<div class="visit-list" bind:this={table}>
  <table>
    <thead>
      <tr>
        {#if group === Group.Events}<th>방문 시각</th>{/if}
        {#if ip}<th>IP 주소</th>{/if}
        {#if area}<th>{group === Group.Addresses ? "최근 지역" : "접속 지역"}</th>{/if}
        {#if path}<th>{group === Group.Addresses ? "최근 페이지" : group === Group.Posts ? "글" : "페이지"}</th>{/if}
        {#if sources}<th>유입 경로</th>{/if}
        {#if group === Group.Events}
          <th>활동</th>
        {:else if total}
          <th class="numeric">{group === Group.Posts ? "본문 조회" : "페이지 조회"}</th>
        {:else}
          {#if !ip}<th class="numeric">고유 IP</th>{/if}
          <th class="numeric">페이지 조회</th><th class="numeric">본문 조회</th><th>마지막 방문</th>
        {/if}
      </tr>
    </thead>
    <tbody>
      {#each report.rows as row}
        <tr>
          {#if group === Group.Events}<td class="date">{localDate(row.visited_at)}</td>{/if}
          {#if ip}
            <td class="ip"><button title={row.ip} on:click={() => select({ip:row.ip})}>{row.ip}</button></td>
          {/if}
          {#if area}
            <td class="area">
              {#if total}{placeName(row)}
              {:else}
                <button on:click={() => select({country:row.country, region:row.region || "", city:row.city})}>{placeName(row)}</button>
              {/if}
            </td>
          {/if}
          {#if path}
            <td class="page">
              {#if total}
                <strong>{row.title || row.post_id}</strong>
                <small>{row.path ? address(row.path) : "현재 글을 찾을 수 없음"}</small>
              {:else}
                <button title={row.path} on:click={() => select({path:row.path})}>
                  {row.title || pages[row.path || ""] || address(row.path)}
                  <small>{address(row.path)}</small>
                </button>
              {/if}
            </td>
          {/if}
          {#if sources}
            <td class="source">
              <button aria-label={"유입 경로 필터 · " + sourceName(row.referrer)}
                title={row.referrer?.includes("://") ? row.referrer : sourceName(row.referrer)}
                on:click={() => select({referrer:row.referrer})}>{sourceName(row.referrer)}</button>
            </td>
          {/if}
          {#if group === Group.Events}
            <td class:locked={row.kind === "locked"} class="kind">{kinds[row.kind || ""] || row.kind}</td>
          {:else if total}
            <td class="numeric">{format(row.views)}</td>
          {:else}
            {#if !ip}<td class="numeric">{format(row.visitors)}</td>{/if}
            <td class="numeric">{format(row.views)}</td><td class="numeric">{format(row.reads)}</td>
            <td class="date">{localDate(row.visited_at)}</td>
          {/if}
        </tr>
      {:else}
        <tr><td class="blank" colspan="8">표시할 방문 기록이 없습니다.</td></tr>
      {/each}
    </tbody>
  </table>
</div>
<footer>
  <span>총 {format(report.total)}건</span>
  {#if last > 1}
    <button class="editor-icon" aria-label="이전 기록" disabled={!report.page} on:click={() => change(report.page - 1)}><ChevronLeft size={15}/></button>
    <span>{report.page + 1} / {last}</span>
    <button class="editor-icon" aria-label="다음 기록" disabled={report.page + 1 >= last} on:click={() => change(report.page + 1)}><ChevronRight size={15}/></button>
  {/if}
</footer>

<style>
  .visit-list { display:block; overflow-x:auto; width:100%; }
  table { width:100%; border-collapse:collapse; text-align:left; font-size:12px; font-variant-numeric:tabular-nums; }
  th, td { padding:9px 12px; border-bottom:1px solid var(--border-color); vertical-align:middle; }
  th { color:var(--muted-fg); background:var(--secondary-color); font-weight:500; white-space:nowrap; }
  tbody tr:hover { background:var(--list-hover); }
  td button { font:inherit; padding:0; color:inherit; border:none; background:none; text-align:left; text-overflow:ellipsis; max-width:100%; }
  td button:hover { color:var(--accent-strong); text-decoration:underline; }
  .source { min-width:100px; max-width:235px; overflow-wrap:anywhere; }
  .source button { color:var(--accent-strong); }
  .area { min-width:104px; max-width:240px; overflow-wrap:anywhere; }
  .page { min-width:146px; max-width:370px; overflow-wrap:anywhere; }
  strong { font-weight:500; }
  small { font-family:var(--font-mono); font-size:11px; display:block; color:var(--muted-fg); margin-top:2px; }
  .ip { color:var(--accent-strong); font-family:var(--font-mono); min-width:104px; overflow-wrap:anywhere; }
  .numeric { text-align:right; }
  .date, .kind { width:1%; white-space:nowrap; }
  .date { color:var(--muted-fg); }
  .locked { color:var(--warning-color); }
  .blank { text-align:center; padding:24px 6px; color:var(--muted-fg); }
  footer { padding:10px 0; color:var(--muted-fg); display:flex; gap:8px; align-items:center; justify-content:end; min-height:28px; font-size:12px; }
  footer span:first-child { margin-right:auto; }
</style>
