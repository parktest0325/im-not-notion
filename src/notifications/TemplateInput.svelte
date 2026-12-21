<script lang="ts">
  // B151. Keep the selection when the user clicks an insertion button.
  import { fields, locationFields, type Variable } from "./model";
  export let value: string;
  export let json = false;
  export let rules = false;
  export let includeTitle: boolean;
  export let includeIp: boolean | undefined = undefined;
  export let includeLocation: boolean | undefined = undefined;
  const locationKeys = new Set<Variable>(locationFields);
  let editor: HTMLTextAreaElement;
  $: keys = (Object.keys(fields) as Variable[]).filter(k => (json || k !== "message") &&
    (includeIp !== undefined || k !== "ip") &&
    (includeLocation !== undefined || !locationKeys.has(k)) &&
    (rules || !["activity","visibility","source","client"].includes(k)));
  $: groups = [
    keys.filter(key => key !== "ip" && !locationKeys.has(key)),
    keys.filter(key => key === "ip" || locationKeys.has(key)),
  ].filter(group => group.length);
  $: label = json ? "웹훅 JSON 본문" : "메시지 양식";
  function insert(key: Variable) {
    const token = "{{" + key + "}}";
    editor.setRangeText(token, editor.selectionStart, editor.selectionEnd, "end");
    value = editor.value;
    editor.focus({preventScroll:true});
  }
</script>

<div class="template">
  <div class="head"><strong>{label}</strong><slot/></div>
  <textarea bind:this={editor} bind:value aria-label={label} rows={json ? 7 : 5}
    autocomplete="off" spellcheck="false" maxlength={json ? 16384 : 8192}></textarea>
  <div class="vars" role="group" aria-label={label + " 변수"}>
    {#each groups as group}
      <div class="row">
        {#each group as key}
          <button type="button" title={fields[key]} class:message={key === "message"}
            disabled={(key === "title" && !includeTitle) || (key === "ip" && !includeIp) || (locationKeys.has(key) && !includeLocation)}
            aria-label={label + "에 " + fields[key] + " 삽입"}
            on:click={() => insert(key)}>{'{{' + key + '}}'}</button>
        {/each}
      </div>
    {/each}
  </div>
</div>

<style>
  .template { min-width:0; display:grid; gap:7px; }
  .vars { display:grid; gap:5px; }
  .head,.row { display:flex; align-items:center; gap:5px; flex-wrap:wrap; }
  .head { justify-content:space-between; }
  strong { font-weight:600; }
  textarea { padding:8px 10px; resize:vertical; width:100%; min-width:0; min-height:84px; box-sizing:border-box;
    background:var(--input-bg-color); border:1px solid var(--input-border); color:inherit;
    border-radius:3px; font:12px/1.55 var(--font-mono); white-space:pre-wrap; overflow-wrap:anywhere; }
  textarea:focus { outline:1px solid var(--accent-color); outline-offset:-1px; }
  button { line-height:1.5; font:11px/1.5 var(--font-mono); color:var(--muted-fg); padding:1px 5px;
    border-radius:3px; border:1px solid var(--border-color); background:var(--secondary-color); }
  button.message,button:hover:not(:disabled) { color:var(--accent-strong); border-color:var(--accent-color); }
  button:disabled { opacity:.55; }
</style>
