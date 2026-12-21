<script lang="ts">
  // B93. Keep the active document intact while moderating the current server.
  import { onMount } from "svelte";
  import { RefreshCw, Trash2, MessageSquare, BookOpen, Users, Lock } from "lucide-svelte";
  import ConfirmModal from "../component/ConfirmModal.svelte";
  import { session } from "../workspace/session";
  import { describe } from "../workspace/api";
  import type { CommunityAction, CommunityReport, Account } from "./types";

  const { tools } = session();
  const views = [
    { label: "댓글", icon: MessageSquare },
    { label: "방명록", icon: BookOpen },
    { label: "계정", icon: Users },
  ];
  let view = 0;
  let data: CommunityReport | null = null;
  let busy = false;
  let error = "";
  let pending: { action: CommunityAction; title:string; target:string; message:string; confirm:string } | null = null;
  $: comments = data?.messages.filter(m => !m.guestbook) ?? [];
  $: guests = data?.messages.filter(m => m.guestbook) ?? [];
  $: counts = [comments.length, guests.length, data?.accounts.length ?? 0];

  async function run(action: CommunityAction = {kind:"list"}) {
    if (busy) return;
    busy = true;
    error = "";
    try {
      data = await tools.community(action);
    } catch (err) {
      data = null;
      error = describe(err);
    } finally {
      busy = false;
      pending = null;
    }
  }
  function accountAction(account: Account, purge = false) {
    const { provider, subject } = account;
    const confirm = purge ? "전체 삭제" : account.blocked ? "차단 해제" : "차단";
    pending = {
      action: purge ? {kind:"purge", provider, subject, confirm:true}
                    : {kind:account.blocked ? "unblock" : "block", provider, subject},
      title: "계정 " + confirm, target: account.name + " · " + provider + " · " + subject, confirm,
      message: purge ? "보호 댓글을 포함해 이 계정이 작성한 댓글과 방명록 " + account.total + "건을 모두 삭제할까요? 되돌릴 수 없습니다."
        : account.blocked ? "이 계정의 글 작성을 다시 허용할까요?" : "이 계정의 새 글 작성과 수정을 차단할까요? 기존 글은 남습니다.",
    };
  }
  onMount(() => { void run(); });
</script>

<section aria-label="댓글·방명록 관리" aria-busy={busy}>
  <header>
    <h2>댓글·방명록</h2>
    <button title="새로고침" aria-label="댓글·방명록 새로고침" disabled={busy} on:click={() => run()}><RefreshCw size={15}/></button>
  </header>
  <nav aria-label="관리 항목">
    {#each views as tab, i}
      <button class:current={view === i} aria-pressed={view === i} on:click={() => view = i}>
        <svelte:component this={tab.icon} size={15}/> {tab.label}
        {#if data}<span class="count">{counts[i]}</span>{/if}
      </button>
    {/each}
  </nav>
  <div class="list">
    {#if error}
      <p role="alert">{error}</p>
      <button on:click={() => run()}>다시 시도</button>
    {:else if !data}
      <p role="status">불러오는 중…</p>
    {:else if !counts[view]}
      <p class="empty">{view === 2 ? "관리할 로그인 계정이 없습니다." : view === 1 ? "아직 방명록에 남긴 글이 없습니다." : "아직 댓글이 없습니다."}</p>
    {:else if view === 2}
      {#each data.accounts as account}
        <article>
          <div class="line">
            <strong>{account.name}</strong>
            {#if account.blocked}<span class="danger">차단됨</span>{/if}
            <span>{account.provider} · {account.subject} · {account.total}건</span>
            <div class="actions">
              <button disabled={busy} on:click={() => accountAction(account)}>{account.blocked ? "차단 해제" : "차단"}</button>
              <button class="danger" disabled={busy || !account.total} on:click={() => accountAction(account,true)}>전체 삭제</button>
            </div>
          </div>
        </article>
      {/each}
    {:else}
      {#each view === 0 ? comments : guests as row (row.id)}
        <article>
          <div class="line">
            <strong>{row.topic}</strong>
            {#if row.private}<span>비공개</span>{/if}
            <span>#{row.id}</span>
            {#if row.content?.parent_id}<span>#{row.content.parent_id} 답글</span>{/if}
            <div class="actions">
              <button class="danger" title="삭제" aria-label={"#" + row.id + " 삭제"} disabled={busy}
                on:click={() => pending = {action:{kind:"delete", id:row.id}, title:views[view].label + " 삭제",
                  target:row.topic + " · #" + row.id, message:"이 항목을 삭제할까요? 되돌릴 수 없습니다.", confirm:"삭제"}}><Trash2 size={15}/></button>
            </div>
          </div>
          <div class="meta">{row.content ? row.content.name + " · " + (row.content.provider || "익명") + " · " : ""}{row.created} KST</div>
          {#if row.content}<p>{row.content.message}</p>
          {:else}<p class="locked"><Lock size={13}/>보호되었거나 열 수 없는 글의 댓글입니다.</p>{/if}
        </article>
      {/each}
    {/if}
  </div>
</section>
{#if pending}
  <ConfirmModal title={pending.title} target={pending.target} message={pending.message} confirmLabel={pending.confirm}
    danger={pending.action.kind !== "unblock"} {busy} on:cancel={() => pending = null}
    on:confirm={() => pending && run(pending.action)}/>
{/if}

<style>
  section { display:flex; flex-direction:column; flex:1; min-height:0; padding:18px 24px 0; color:var(--text-color); font-size:13px; }
  header, nav, .line, .actions, button, .locked { display:flex; align-items:center; gap:8px; }
  header { justify-content:space-between; margin-bottom:12px; }
  h2 { font-size:18px; font-weight:600; }
  nav { border-bottom:1px solid var(--border-color); }
  button { border:0; background:transparent; color:inherit; padding:5px 7px; border-radius:4px; }
  button:hover { background:var(--list-hover); }
  nav button { padding:8px 5px; border-radius:0; border-bottom:2px solid transparent; color:var(--muted-fg); }
  nav .current { border-bottom-color:var(--accent-color); color:var(--text-color); }
  .count { background:var(--list-hover); padding:0 6px; border-radius:9px; font-size:11px; }
  .list { overflow:auto; min-height:0; flex:1; }
  article { padding:12px 3px; border-bottom:1px solid var(--border-color); overflow-wrap:anywhere; }
  .line { flex-wrap:wrap; }
  .actions { margin-left:auto; }
  .line span,.meta,.locked,.empty { color:var(--muted-fg); font-size:12px; }
  .meta { margin-top:3px; }
  p { white-space:pre-wrap; margin:8px 0 3px; line-height:1.6; }
  .empty { margin:40px auto; text-align:center; }
  .danger,.line .danger,[role=alert] { color:var(--error-color); }
</style>