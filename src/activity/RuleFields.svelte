<script lang="ts">
  // B152/B154. Identical selectors in the rule editor and the live visitor report.
  import { activities, scopes, sources, clients, type Rule } from "./filters";
  export let value: Rule;
  export let label: string;
  export let compact = false;
  export let change: (next: Rule) => void;
  const controls = [
    { key:"when", label:"활동", values:activities },
    { key:"scope", label:"글 범위", values:scopes },
    { key:"source", label:"유입", values:sources },
    { key:"client", label:"접속 유형", values:clients },
  ] as const;
  let draft = value.path;
  $: if (value.path !== draft && !editing) draft = value.path;
  let editing = false;
  function apply() {
    const path = draft.trim();
    if (path !== value.path) change({...value, path});
    editing = false;
  }
</script>

<div class="fields" class:compact>
  {#each controls as field}
    <label>
      <span>{field.label}</span>
      <select aria-label={label + " " + field.label} value={value[field.key]}
        on:change={event => change({...value, [field.key]:event.currentTarget.value})}>
        {#each Object.entries(field.values) as [key, text]}
          <option value={key}>{text}</option>
        {/each}
      </select>
    </label>
  {/each}
  <label class="path">
    <span>경로 시작</span>
    <input type="text" aria-label={label + " 경로 시작"} autocomplete="off" spellcheck="false"
      placeholder={compact ? "/blog/…" : "선택 · 예) /blog/os/"} maxlength="1024"
      value={compact ? draft : value.path}
      on:input={e => {
        if (compact) { editing=true; draft=e.currentTarget.value; }
        else change({...value, path:e.currentTarget.value});
      }}
      on:blur={() => { if (compact && editing) apply(); }}
      on:keydown={e => {
        if (!compact || e.isComposing) return;
        if (e.key === "Enter") { e.preventDefault(); apply(); }
        if (e.key === "Escape") { editing=false; draft=value.path; }
      }}/>
  </label>
</div>
{#if value.when === "private_read"}
  <p>잠긴 비공개 글까지 보려면 활동에서 ‘본문 열람 전체’, 글 범위에서 ‘비공개 글’을 선택하세요.</p>
{:else if !compact && value.when === "any" && value.scope === "any" && !value.path}
  <p>홈과 목록 방문도 포함됩니다. 방문자가 많으면 활동이나 경로를 좁혀 보세요.</p>
{/if}

<style>
  p { margin:6px 0 0; font:12px/1.5 var(--font-ui); color:var(--muted-fg); }
  .fields { display:grid; gap:9px 10px; grid-template-columns:repeat(2,minmax(0,1fr)); min-width:0; }
  .fields.compact { grid-template-columns:repeat(auto-fit,minmax(min(132px,100%),1fr)); }
  label { display:grid; gap:4px; min-width:0; align-content:start; }
  span { color:var(--muted-fg); font:12px/1.4 var(--font-ui); }
  .path { grid-column:1/-1; }
  .compact .path { grid-column:auto; }
  select,input { box-sizing:border-box; width:100%; min-width:0; border:1px solid var(--input-border);
    background:var(--input-bg-color); color:var(--reverse-primary-color); padding:5px 6px;
    font:12px/1.5 var(--font-ui); border-radius:3px; text-overflow:ellipsis; height:30px; }
  input { font-family:var(--font-mono); padding-inline:8px; }
  select:focus-visible,input:focus-visible { outline:1px solid var(--accent-color); outline-offset:1px; }
  .compact select:has(option:not([value="any"]):checked),.compact input:not(:placeholder-shown) {
    border-color:var(--accent-color); color:var(--accent-strong);
  }
  @container (max-width:325px) { .fields { grid-template-columns:minmax(0,1fr); } }
</style>
