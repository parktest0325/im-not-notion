<script lang="ts">
  // B154. Keep the five portable conditions visually separate from private
  // drill-downs (IP, exact sites, text, location and time).
  import { BellPlus, Search, X } from "lucide-svelte";
  import { session } from "../workspace/session";
  import RuleFields from "../activity/RuleFields.svelte";
  import { fromQuery, hasRule, ruleError, toQuery, type Rule } from "../activity/filters";
  import type { VisitQuery } from "../types/generated";
  export let query: VisitQuery;
  export let change: (filter:Partial<VisitQuery>)=>void;
  export let reset: ()=>void;
  export let busy: boolean;

  const { tabs, visitRule, site } = session();
  let applied = query.search;
  let search = applied ?? "";
  $: if (applied !== query.search) {
    applied = query.search;
    search = applied ?? "";
  }
  $: value = fromQuery(query);
  $: issue = ruleError(value);
  $: partial = !!(query.ip || query.path || query.country || query.referrer || query.search || query.client_name || query.exclude?.length);
  $: filtered = hasRule(query) || partial;
  function clear() {
    search = "";
    reset();
  }
  function update(next:Rule) {
    const filter = toQuery(next);
    if (next.client !== value.client) filter.client_name = undefined;
    change(filter);
  }
  function transfer() {
    $visitRule = {...value};
    tabs.select("notifications");
  }
</script>

<div class="activity-filters">
  <RuleFields label="기록" compact {value} change={update}/>
  {#if issue}<div class="hint">{issue}</div>{/if}
  <div class="actions">
    <form on:submit|preventDefault={()=>change({search:search.trim() || undefined})}>
      <Search size={14}/>
      <input aria-label="글 제목 또는 경로 검색" placeholder="제목, 경로, 글 ID 검색" maxlength="256" bind:value={search}/>
      {#if search}<button type="button" aria-label="글 검색 지우기" on:click={()=>{search="";if(query.search) change({search:undefined});}}><X size={13}/></button>{/if}
      <button type="submit" disabled={busy} aria-label="글 검색">검색</button>
    </form>
    {#if filtered}<button disabled={busy} class="reset" title="이 연결에 저장한 방문 필터도 지웁니다" on:click={clear}>필터 초기화</button>{/if}
    {#if site.capabilities.notifications}
      <button class="alert" disabled={busy || !!issue || partial}
        title={partial ? "제외 조건과 프로그램, IP, 지역, 개별 출처, 페이지, 검색어 필터를 해제한 뒤 사용하세요." : "위의 조건을 알림 설정으로 가져갑니다. 자동 저장하거나 전송하지 않습니다."}
        on:click={transfer}><BellPlus size={14}/>조건으로 알림 만들기</button>
    {/if}
  </div>
</div>

<style>
  .activity-filters { display:grid; grid-template-columns:minmax(0,1fr); gap:10px; margin:2px 0 12px; }
  .hint { color:var(--warning-color); font-size:12px; }
  .actions,form,button { display:flex; align-items:center; }
  .actions { gap:7px; flex-wrap:wrap; }
  form { gap:6px; padding-left:8px; flex:1 1 215px; max-width:390px; min-width:0; height:29px;
    border:1px solid var(--input-border); background:var(--input-bg-color);
    border-radius:3px; color:var(--muted-fg); }
  form:focus-within { border-color:var(--accent-color); }
  input { min-width:0; flex:1; border:none; outline:none; font:12px var(--font-ui); color:var(--reverse-primary-color); background:none; }
  button { font:12px var(--font-ui); color:var(--muted-fg); background:none; border:none; padding:6px 8px;
    border-radius:3px; gap:5px; white-space:nowrap; }
  button:hover:not(:disabled) { color:var(--accent-strong); background:var(--list-hover); }
  button:focus-visible { outline:1px solid var(--accent-color); }
  button:disabled { opacity:.55; }
  button.alert { margin-left:auto; background:var(--accent-tint); color:var(--accent-strong); }
  .reset { padding-inline:4px; }
</style>
