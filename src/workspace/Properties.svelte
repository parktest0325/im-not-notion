<script lang="ts">
  import { PostField, type WorkspaceInfo } from "../types/generated";
  import { fields, header, updateField, valueOf, type Field } from "./frontmatter";
  import { coverOptions } from "../content/inlineImages";

  export let site: WorkspaceInfo;
  export let path: string;
  export let keys: PostField[];
  export let text: string;
  export let apply: (updated: string) => void;
  export let disabled: boolean;
  export let editPassword: () => void;
  let error = "";
  $: doc = header(text);
  $: schema = fields(keys);
  // B165. Look only at actual body tokens while the inspector is mounted.
  $: covers = doc && keys.includes(PostField.CoverImage) ? coverOptions(doc.tail.slice(3), path) : new Map<string, string>();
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
            <p>개인 비밀번호로 보호된 글입니다. 상단 자물쇠로 보호를 해제할 수 있습니다.</p>
          {:else}
            <label class="check">
              <input type="checkbox" checked={value === true}
                disabled={field.key === "protected" && !site.shared_password && !value}
                on:change={(e) => change(e.currentTarget, field)} />
              {field.label}
            </label>
            {#if field.hint}<p>{field.hint}</p>{/if}
            {#if field.key === "protected" && !site.shared_password}
              <p>공용 비밀번호를 사용하려면 서버 설정에 post_password_hash를 지정하세요.</p>
            {/if}
          {/if}
          {#if field.key === "protected"}
            <button type="button" class="password" on:click={editPassword}>
              {individual ? "개인 비밀번호 변경" : "개인 비밀번호 설정"}
            </button>
          {/if}
        {:else if field.kind === "image"}
          <label>{field.label}
            <select value={String(value)} on:change={(e) => change(e.currentTarget, field)}>
              <option value="">자동 · 첫 번째 첨부 이미지</option>
              {#if value && !covers.has(String(value))}
                <option value={String(value)}>기존 설정 · {value}</option>
              {/if}
              {#each [...covers] as [name, label], index}
                <option value={name}>{index + 1}. {label}</option>
              {/each}
            </select>
          </label>
          {#if !covers.size}<p>본문에 이미지를 첨부하면 선택할 수 있습니다.</p>{/if}
        {:else if field.kind === "visibility"}
          <label>{field.label}
            <select value={String(value)} on:change={(e) => change(e.currentTarget, field)}>
              <option value="public">공개</option>
              <option value="private">숨김</option>
              <option value="draft">초안</option>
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
    {#if keys.includes(PostField.Id) && doc.map.has("id")}
      <details><summary>글 ID</summary><code>{String(doc.map.get("id"))}</code></details>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
  {:else}
    <p>속성 양식은 YAML 머리말이 있는 글에서 열립니다. 다른 형식은 원문에서 편집하세요.</p>
  {/if}
</aside>

<style>
  /* B50. The inspector shares the sidebar palette and compact field metrics. */
  aside {
    width:100%;
    height:100%;
    overflow:auto;
    border-left:1px solid var(--border-color);
    background:var(--sidebar-bg-color);
    padding:0 14px 12px;
  }
  h2 {
    font-weight:600;
    font-size:12px;
    height:33px;
    display:flex;
    align-items:center;
    color:var(--reverse-primary-color);
    margin:0 -14px 9px;
    padding:0 14px;
    border-bottom:1px solid var(--border-color);
  }
  label { display:block; font-size:12px; margin:9px 0 0; }
  label:first-child { margin-top:0; }
  .password { margin-top:6px; font-size:12px; color:var(--accent-strong); }
  label.check { display:flex; gap:7px; align-items:center; font-size:13px; }
  input:not([type=checkbox]),select {
    width:100%;
    margin-top:3px;
    padding:3px 6px;
    color:var(--reverse-primary-color);
    font:400 13px/19px var(--font-ui);
    background:var(--input-bg-color);
    border:1px solid var(--input-border);
    border-radius:2px;
  }
  select { height:27px; }
  p,details { margin-top:6px; color:var(--muted-fg); font-size:12px; line-height:1.5; overflow-wrap:anywhere; }
  details { margin:14px 0; border-top:1px solid var(--border-color); padding-top:7px; }
  summary { cursor:pointer; }
  [role=alert] { position:sticky; bottom:0; padding:9px; background:var(--primary-color); color:var(--error-color); }
</style>
