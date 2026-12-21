<script lang="ts">
  // B154. A single visit, the action it produced and its source stay on one row.
  import { Info } from "lucide-svelte";
  import { clients } from "../activity/filters";
  import { placeName, originName, originFilter } from "./places";
  import type { VisitQuery, VisitRow } from "../types/generated";

  export let rows: VisitRow[];
  export let select: (filter:Partial<VisitQuery>)=>void;
  // B157. The server keeps one fixed signature per match. Older rows lack it.
  let evidence: VisitRow | null = null;
  $: if (evidence && !rows.includes(evidence)) evidence = null;
  function reason(marker:string) {
    if (marker === "bot") return "User-Agent가 “bot”으로 끝납니다.";
    if (marker === "bot ") return "User-Agent에서 “bot” 뒤에 공백이 발견됐습니다.";
    return "User-Agent에 “" + marker + "” 문자열이 있습니다.";
  }
  const names:Record<string,string> = {
    page_view:"페이지 방문", protected_view:"잠금 화면", password_read:"비밀번호 열람",
    shared_read:"공유 권한 열람", password_failed:"비밀번호 실패", public_read:"일반 글 열람",
    private_read:"비공개 글 열람", read:"본문 열람", protected_read:"보호 글 열람",
  };
  export let pages:Record<string,string>;
  const time = new Intl.DateTimeFormat("ko-KR",{hour:"2-digit", minute:"2-digit", second:"2-digit", hourCycle:"h23"});
  const date = new Intl.DateTimeFormat("ko-KR",{year:"numeric", month:"2-digit", day:"2-digit"});
  function path(value?:string) {
    try { return decodeURI(value || ""); } catch { return value || ""; }
  }
  function describeClient(key:string) { return clients[key as keyof typeof clients] || "미확인"; }
</script>

<table aria-label="방문 활동 기록">
  <thead><tr><th>방문 시각</th><th>활동</th><th>글 · 페이지</th><th>IP · 지역</th><th>유입 · 접속 유형</th></tr></thead>
  <tbody>
    {#each rows as row}
      {@const action = row.activity || ""}
      {@const address = path(row.path)}
      {@const stamp = (row.visited_at ?? 0)*1000}
      {@const title = row.title || pages[row.path || ""] || address}
      <tr>
        <td class="time">
          {time.format(stamp)}
          <small>{date.format(stamp)}</small>
        </td>
        <td class="kind">
          <button class="event" data-activity={action} title="이 활동으로 필터링" on:click={()=>select({activity:action})}>
            {names[action] ?? "이전 기록"}
          </button>
          {#if row.is_private===1 && action!=="private_read"}
            <button class="secondary private" on:click={()=>select({scope:"private"})}>비공개</button>
          {/if}
        </td>
        <td class="page">
          <button title={title + "\n" + address} on:click={()=>select({path:row.path})}>
            <span>{title}</span>
            {#if title!==address}<small>{address}</small>{/if}
          </button>
        </td>
        <td class="ip">
          <button title={row.ip} on:click={()=>select({ip:row.ip})}>{row.ip}</button>
          <button class="secondary" title={placeName(row)}
            on:click={()=>select({country:row.country,region:row.region || "",city:row.city})}>{placeName(row)}</button>
        </td>
        <td class="source">
          <button class:owner={row.source_kind==="inn"} aria-label={"유입 경로 필터 · " + originName(row)}
            title={row.referrer?.includes("://") ? row.referrer : originName(row)} on:click={()=>select(originFilter(row))}>{originName(row)}</button>
          {#if row.client && row.client!=="legacy"}
            <div class="client">
              <button class="secondary" class:bot={row.client==="bot"} on:click={()=>select({client:row.client,client_name:undefined})}>
                {describeClient(row.client)}
              </button>
              {#if row.client==="bot" && row.client_match}
                <button class="secondary why" aria-expanded={evidence===row}
                  aria-label={"판단 근거 · " + (row.client_name || "프로그램 미확인")}
                  title={reason(row.client_match)} on:click={()=>evidence=evidence===row ? null : row}>
                  <Info size={12}/>근거
                </button>
              {/if}
            </div>
            {#if row.client==="bot"}
              {#if row.client_name}
                <button class="program" aria-label={"프로그램 필터 · " + row.client_name}
                  title={row.client_name + " 기록만 보기"} on:click={()=>select({client_name:row.client_name})}>
                  {row.client_name}
                </button>
              {:else}
                <small>{row.client_match ? "프로그램 미확인" : "이전 기록 · 근거 없음"}</small>
              {/if}
            {/if}
          {/if}
        </td>
      </tr>
      {#if evidence===row && row.client_match}
        <tr class="evidence">
          <td colspan="5">
            <strong>{row.client_name || "프로그램 미확인"}</strong>
            {reason(row.client_match)}
            <span>요청자가 바꿀 수 있는 값이라 실제 접속 주체와 다를 수 있습니다.</span>
          </td>
        </tr>
      {/if}
    {:else}
      <tr><td colspan="5" class="blank">조건에 맞는 방문 기록이 없습니다.</td></tr>
    {/each}
  </tbody>
</table>

<style>
  table { width:100%; table-layout:fixed; border-collapse:collapse; text-align:left; font-size:12px;
    font-variant-numeric:tabular-nums; }
  th,td { padding:9px 10px; border-bottom:1px solid var(--border-color); vertical-align:middle; min-width:0; }
  th { background:var(--secondary-color); color:var(--muted-fg); font-weight:500; white-space:nowrap;
    position:sticky; top:0; z-index:1; }
  th:nth-child(1) { width:100px; }
  th:nth-child(2) { width:124px; }
  th:nth-child(4) { width:22%; }
  th:nth-child(5) { width:19%; }
  tbody tr:hover { background:var(--list-hover); }
  button,small,span { display:block; max-width:100%; text-overflow:ellipsis; overflow:hidden; white-space:nowrap; }
  button { font:inherit; color:inherit; text-align:left; padding:0; background:none; border:none; line-height:1.55; }
  button:hover { color:var(--accent-strong); text-decoration:underline; }
  button:focus-visible { outline:1px solid var(--accent-color); outline-offset:1px; }
  .time,.ip>button:first-child,.page small { font:12px/1.5 var(--font-mono); }
  .time small { letter-spacing:-.4px; }
  small,.secondary { color:var(--muted-fg); margin-top:2px; font:11px/1.5 var(--font-ui); }
  .page small { font-size:11px; }
  .page span { font-weight:500; }
  .source>button:first-child,.ip>button:first-child { color:var(--accent-strong); }
  .source .owner { font-weight:700; letter-spacing:.4px; }
  .client,.why { display:flex; align-items:center; gap:8px; flex-wrap:wrap; }
  .why { gap:3px; flex-wrap:nowrap; }
  .program { font-weight:500; }
  .why[aria-expanded="true"] { color:var(--accent-strong); }
  .evidence { background:var(--secondary-color); }
  .evidence td { line-height:1.65; overflow-wrap:anywhere; }
  .evidence strong { margin-right:6px; }
  .evidence span { display:inline; color:var(--muted-fg); white-space:normal; }
  .secondary.bot { color:var(--warning-color); }
  .private { color:var(--accent-strong); }
  .event { font-size:11.5px; color:var(--muted-fg); padding:2px 6px; border-radius:3px;
    background:color-mix(in srgb,currentColor 10%,transparent); }
  .event[data-activity="protected_view"] { color:var(--warning-color); }
  .event[data-activity="password_failed"] { color:var(--error-color); font-weight:600; }
  .event[data-activity="password_read"],.event[data-activity="shared_read"],.event[data-activity="protected_read"] {
    color:var(--success-color);
  }
  .event[data-activity="private_read"] { color:var(--accent-strong); }
  .event[data-activity="public_read"] { color:var(--reverse-primary-color); }
  .blank { color:var(--muted-fg); padding:25px 5px; text-align:center; }
  @container (max-width:720px) {
    table,tbody { display:block; }
    thead { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); }
    tr { display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1fr); gap:7px 14px;
      border-bottom:1px solid var(--border-color); padding:12px 4px; }
    td { padding:0; border:0; }
    .page,.blank,.evidence td { grid-column:1/-1; }
    .client { justify-content:flex-end; }
    .client button { margin-left:0; }
    .source small { text-align:right; }
    .time { align-self:center; }
    .time small { display:inline; margin-left:8px; }
    .kind { display:flex; gap:5px; align-items:center; justify-content:flex-end; }
    .source>button { margin-left:auto; text-align:right; }
  }
  @container (max-width:400px) {
    .time small { display:block; margin:0; }
    .kind { flex-direction:column; align-items:end; }
  }
</style>
