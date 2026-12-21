<script lang="ts">
  // B152. All selectors in a row must match. Each row is an alternative.
  import { ChevronDown, Trash2 } from "lucide-svelte";
  import { activities, describeRule, rule, type Rule } from "../activity/filters";
  import RuleFields from "../activity/RuleFields.svelte";
  export let rules: Rule[];
  export let limit: number;
  let expanded = 0;
  $: if (expanded >= rules.length) expanded = rules.length-1;

  function update(index: number, next: Rule) {
    rules = rules.map((item,i)=>i === index ? next : item);
  }
  function add(select: HTMLSelectElement) {
    if (!select.value || rules.length>=limit) return;
    rules = [...rules, rule(select.value as Rule["when"])];
    expanded = rules.length-1;
    select.value = "";
  }
  function remove(index: number) {
    if (rules.length===1) return;
    rules = rules.filter((_,i)=>i!==index);
    expanded = Math.min(index, rules.length-1);
  }
</script>

<div class="rules">
  <div class="line">
    <h3>알림 규칙</h3>
    <select aria-label="또는 규칙 추가" disabled={rules.length>=limit} on:change={e=>add(e.currentTarget)}>
      <option value="">{rules.length>=limit ? "최대 " + limit + "개" : "＋ 규칙 추가"}</option>
      {#each Object.entries(activities) as [key,label]}<option value={key}>{label}</option>{/each}
    </select>
  </div>
  {#each rules as item, i}
    {#if i > 0}<div class="or">또는</div>{/if}
    <div class="unit" class:expanded={i===expanded}>
      <div class="line">
        <button class="summary" aria-label={"규칙 " + (i+1) + " 편집"} aria-expanded={i===expanded}
          title={describeRule(item)} on:click={()=>expanded=expanded===i ? -1 : i}>
          <ChevronDown size={14}/><span>{describeRule(item)}</span>
        </button>
        {#if rules.length>1}
          <button class="remove" title="규칙 삭제" aria-label={"규칙 " + (i+1) + " 삭제"} on:click={()=>remove(i)}>
            <Trash2 size={13}/>
          </button>
        {/if}
      </div>
      {#if i===expanded}
        <div class="body">
          <RuleFields label={"규칙 " + (i+1)} value={item} change={value=>update(i,value)}/>
        </div>
      {/if}
    </div>
  {/each}
  <p>{rules.length === 1 ? "한 규칙 안의 모든 조건이 맞으면 보냅니다." : "규칙 중 하나라도 맞으면 한 번만 보냅니다."}</p>
</div>

<style>
  .rules { display:grid; min-width:0; grid-template-columns:minmax(0,1fr); gap:8px; }
  h3 { font:600 13px var(--font-ui); margin:0; }
  .line,button { display:flex; align-items:center; gap:6px; }
  .line { justify-content:space-between; min-width:0; }
  select { min-width:0; max-width:48%; font:12px var(--font-ui); padding:3px;
    color:var(--accent-strong); background:var(--input-bg-color); border:1px solid var(--input-border); border-radius:3px; }
  .unit { border:1px solid var(--border-color); border-radius:3px; overflow:hidden; }
  .unit .line { background:var(--secondary-color); }
  button { color:inherit; background:transparent; border:0; padding:8px; font:12px/1.45 var(--font-ui); }
  button:hover { color:var(--accent-strong); background:var(--list-hover); }
  button.remove:hover { color:var(--error-color); }
  .summary { flex:1; text-align:left; min-width:0; }
  .summary :global(svg) { flex:none; }
  .summary[aria-expanded="false"] :global(svg) { transform:rotate(-90deg); }
  .summary span { overflow-wrap:anywhere; }
  .expanded .summary span { font-weight:600; }
  .body { padding:10px; }
  .or,p { font:12px/1.5 var(--font-ui); color:var(--muted-fg); margin:0; }
  .or { text-align:center; font-size:11px; }
  select:focus-visible,button:focus-visible { outline:1px solid var(--accent-color); outline-offset:-1px; }
</style>
