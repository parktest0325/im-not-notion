<script lang="ts">
  import { WorkspaceProfile as Profile, type WorkspaceInfo } from "../types/generated";
  import { fields, header, updateField, valueOf, type Field } from "./frontmatter";

  export let site: WorkspaceInfo;
  export let path: string;
  export let text: string;
  export let apply: (updated: string) => void;
  export let disabled: boolean;
  let error = "";
  $: doc = header(text);
  $: schema = fields(site.profile, path);
  $: individual = doc?.map.has("password_hash") ?? false;

  function change(node: HTMLInputElement | HTMLSelectElement, field: Field) {
    if (!doc) return;
    try {
      const value = node instanceof HTMLInputElement && node.type === "checkbox" ? node.checked : node.value;
      apply(updateField(doc, field, value));
      error = "";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      if (node instanceof HTMLInputElement && node.type === "checkbox") node.checked = !!valueOf(doc, field);
      else node.value = String(valueOf(doc, field));
    }
  }
</script>

<aside aria-label="글 속성">
  <h2>글 속성</h2>
  {#if doc}
    <fieldset {disabled}>
      {#each schema as field (field.key)}
        {@const value = valueOf(doc, field)}
        {#if field.kind === "boolean"}
          {#if field.key === "protected" && individual}
            <p>개별 비밀번호가 설정된 글입니다. 원문의 password_hash가 우선합니다.</p>
          {:else}
            <label class="check">
              <input type="checkbox" checked={value === true}
                disabled={field.key === "protected" && !site.shared_password && !value}
                on:change={(e) => change(e.currentTarget, field)} />
              {field.label}
            </label>
            {#if field.key === "protected" && !site.shared_password}
              <p>공통 비밀번호를 사용하려면 서버 설정에 post_password_hash를 지정하세요.</p>
            {/if}
          {/if}
        {:else if field.kind === "visibility"}
          <label>{field.label}
            <select value={String(value)} on:change={(e) => change(e.currentTarget, field)}>
              <option value="draft">초안</option>
              <option value="private">비공개</option>
              <option value="public">공개</option>
            </select>
          </label>
          {#if value === "private"}<p>목록과 검색에서 숨깁니다. 주소를 알면 열 수 있습니다.</p>{/if}
        {:else}
          <label>{field.label}
            <input type={field.kind === "tags" ? "text" : field.kind}
              min={field.kind === "number" ? 1 : undefined} value={String(value)}
              placeholder={field.hint ?? ""}
              on:keydown={(e) => { if (e.key === "Enter" && !e.isComposing) e.currentTarget.blur(); }}
              on:change={(e) => change(e.currentTarget, field)} />
          </label>
        {/if}
      {/each}
    </fieldset>
    {#if site.profile === Profile.Innk && doc.map.has("id")}
      <details><summary>글 ID</summary><code>{String(doc.map.get("id"))}</code></details>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
  {:else}
    <p>속성 양식은 YAML 머리말이 있는 글에서 열립니다. 다른 형식은 원문에서 편집하세요.</p>
  {/if}
</aside>

<style>
  aside { padding:20px 17px; width:100%; overflow:auto; height:100%; border-left:1px solid var(--border-color); background:var(--input-bg-color); }
  h2 { font-weight:700; font-size:15px; margin-bottom:15px; color:var(--reverse-primary-color); }
  label { display:block; font-weight:550; font-size:12px; margin:12px 0 0; }
  label:first-child { margin-top:0; }
  label.check { display:flex; gap:7px; align-items:center; font-size:13px; }
  input:not([type=checkbox]),select { width:100%; margin-top:5px; padding:7px 9px; color:var(--reverse-primary-color); font:400 13px/1.5 var(--font-ui); background:var(--primary-color); border:1px solid var(--border-color); border-radius:6px; }
  input[type=checkbox] { accent-color:var(--accent-color); }
  p,details { margin-top:7px; font-size:12px; line-height:1.6; overflow-wrap:anywhere; }
  details { margin:18px 0; } summary { cursor:pointer; }
  [role=alert] { position:sticky; bottom:0; padding:9px; background:var(--primary-color); color:var(--error-color); }
</style>
