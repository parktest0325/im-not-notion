<script lang="ts">
  // B192. The statistics are a read-only snapshot, independent of the form's revision.
  import { onMount } from "svelte";
  import { Folder, FileText } from "lucide-svelte";
  import { session } from "./session";
  import { describe } from "./api";
  import { appliedCounts } from "./folderProperties";
  import type { Publication } from "./frontmatter";
  import type { FolderStats, PostCounts } from "../types/generated";

  export let directory: string;
  export let effective: Publication | undefined;
  const { api, site } = session();
  const policies = site.capabilities.metadata_visibility;
  const labels = { public: "공개", private: policies ? "비공개" : "숨김", draft: "초안", unknown: "확인 불가" };
  const names = Object.keys(labels) as (keyof PostCounts)[];
  const format = (n: number) => n.toLocaleString("ko-KR");
  let stats: FolderStats | undefined;
  let includeChildren = true;
  let error = "";
  let pending = "";
  $: counts = includeChildren ? stats?.total : stats?.direct;
  $: posts = counts?.posts;
  $: applied = policies && counts && effective ? appliedCounts(counts, effective) : undefined;
  $: columns = names.filter(key => {
    if (key === "unknown") return !!posts?.unknown;
    if (key === "private") return policies || !!site.capabilities.hidden_dir || !!posts?.private;
    return true;
  });
  $: changed = posts && applied && columns.some(key => posts![key] !== applied![key]);
  async function load() {
    const ticket = crypto.randomUUID();
    pending = ticket;
    error = "";
    try {
      const data = await api.folderStats(directory, ticket);
      if (pending === ticket) stats = data;
    } catch (reason) {
      if (pending === ticket) error = describe(reason) || "폴더를 읽지 못했습니다.";
    } finally {
      if (pending === ticket) pending = "";
    }
  }

  onMount(() => {
    void load();
    return () => {
      if (pending) void api.cancelFolderStats(pending).catch(() => {});
      pending = "";
    };
  });
</script>

<section class="folder-summary" aria-label="폴더 내용" aria-live="polite" aria-busy={!!pending}>
  {#if counts && posts}
    <div class="totals">
      <span><Folder size={14}/>폴더 <span class="number"><strong>{format(counts.folders)}</strong>개</span></span>
      <span title="폴더 설정 파일과 첨부 파일을 제외한 Markdown 글">
        <FileText size={14}/>글 파일
        <span class="number"><strong>{format(posts.public + posts.private + posts.draft + posts.unknown)}</strong>개</span>
      </span>
      <label><input type="checkbox" bind:checked={includeChildren} disabled={!stats?.total.folders}/>하위 포함</label>
    </div>
    <table aria-label="글 공개 범위별 개수">
      <thead>
        <tr><th scope="col">구분</th>
          {#each columns as key}
            <th class={key} scope="col">{labels[key]}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        <tr><th scope="row">글 설정</th>
          {#each columns as key}<td>{format(posts[key])}</td>{/each}
        </tr>
        {#if changed && applied}
          <tr class="applied" title="상위 폴더, 현재 선택한 공개 범위와 하위 폴더 설정을 모두 반영한 결과">
            <th scope="row">폴더 적용 후</th>
            {#each columns as key}
              <td class:changed={posts[key] !== applied[key]}>{format(applied[key])}</td>
            {/each}
          </tr>
        {/if}
      </tbody>
    </table>
  {:else if error}
    <div class="message" title={error}>폴더 내용을 집계하지 못했습니다.<button type="button" on:click={load}>다시 시도</button></div>
  {:else}
    <div class="message">폴더와 글 파일을 집계하는 중…</div>
  {/if}
</section>

<style>
  .folder-summary {
    font-size:12px; font-variant-numeric:tabular-nums; padding:8px 11px;
    border:1px solid var(--border-color); background:var(--secondary-color);
  }
  .totals, span, label, .message { display:flex; align-items:center; }
  .totals { gap:7px 16px; flex-wrap:wrap; padding-bottom:7px; border-bottom:1px solid var(--border-color); }
  span, label { gap:5px; white-space:nowrap; }
  span :global(svg), label, th { color:var(--muted-fg); }
  .number { gap:1px; }
  strong { font-size:13px; font-weight:600; }
  label { margin-left:auto; cursor:pointer; }
  input { margin:0; accent-color:var(--accent-color); }
  table { width:100%; border-collapse:collapse; table-layout:fixed; margin-top:4px; }
  th, td { font:inherit; padding:1px 0; text-align:right; }
  th:first-child { text-align:left; width:6.2em; }
  th.private { color:var(--reverse-third-color); }
  th.draft { color:var(--draft-fg); }
  th.unknown { color:var(--warning-color); }
  td { font-weight:550; overflow-wrap:anywhere; }
  td.changed { color:var(--accent-strong); }
  .message { justify-content:space-between; gap:8px; min-height:43px; color:var(--muted-fg); }
  button { padding:3px 7px; color:var(--accent-strong); }
  button:hover { background:var(--list-hover); }
</style>
