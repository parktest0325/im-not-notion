<script lang="ts">
  // B151. All drafts and request state live inside one opened innk workspace tab.
  import { onMount, onDestroy } from "svelte";
  import { Plus, RefreshCw, Save, Send, Trash2, Webhook, Check } from "lucide-svelte";
  import ConfirmModal from "../component/ConfirmModal.svelte";
  import { describeRule } from "../activity/filters";
  import RuleEditor from "./RuleEditor.svelte";
  import TemplateInput from "./TemplateInput.svelte";
  import { session } from "../workspace/session";
  import { describe } from "../workspace/api";
  import { draft, events, example, examples, rulesError, preset, preview, validate, type Action, type Channel, type ChannelKind,
    type Draft, type ReadEvent, type Report } from "./model";

  const { site, tools, tabs, visitRule } = session();
  const { active } = tabs;
  const host = site.site_url?.replace(/^https?:\/\//, "").replace(/\/$/, "") || "innk";
  const options:ReadEvent[] = ["protected_read", "private_read"];
  type Prompt = {title:string; message:string; label:string; action:()=>void; danger?:boolean};
  let pending: Prompt | null = null;
  let data: Report | undefined;
  let current: Draft | undefined;
  let initial = "";
  let event: ReadEvent = "protected_read";
  let busy = false;
  let error = "";
  let notice = "";
  let closed = false;
  let scroll: HTMLDivElement;

  $: if ($active === "notifications" && $visitRule && scroll) scroll.scrollTop = 0;
  $: saved = data?.channels.find(c => c.id === current?.id);
  $: dirty = !!current && JSON.stringify(current) !== initial;
  // B151. Test delivery ignores the switch. Only a saved change affects visits.
  $: live = saved?.enabled === true;
  $: deliveryHint = live
    ? (!current?.enabled ? "저장할 때까지 방문 알림이 계속됩니다."
      : dirty ? "저장 전에는 기존 설정으로 발송합니다." : "조건에 맞는 새 방문을 알립니다.")
    : current?.enabled ? "아직 꺼져 있습니다. 저장하면 새 방문부터 알립니다."
      : "테스트만 가능합니다. 방문 알림을 받으려면 켜고 저장하세요.";
  $: available = current ? examples(current) : [];
  $: if (available.length && !available.includes(event)) event = available[0];
  $: issue = current?.rules && rulesError(current.rules);
  $: sample = data && current && available.includes(event) && data.samples[event]
    ? preview(current, example(current, data, event)) : undefined;
  $: limited = data && data.channels.length >= data.defaults.limit;
  $: editing = !saved && !!data?.channels.length;
  function importRule(append:boolean) {
    if (!current?.rules || !$visitRule) return;
    current.rules = append ? [...current.rules, $visitRule] : [$visitRule];
    event = examples(current)[0] ?? event;
    $visitRule = null;
    error = notice = "";
  }

  function display(report:Report, source:Channel | ChannelKind) {
    data = report;
    current = draft(report, source);
    initial = JSON.stringify(current);
    event = examples(current)[0] ?? "protected_read";
    error = notice = "";
    if (scroll) scroll.scrollTop = 0;
  }
  function navigate(change:()=>void) {
    if (busy) return;
    if (!dirty) return change();
    pending = {title:"알림 설정 변경", label:"변경 취소", danger:true,
      message:"저장하지 않은 변경을 버리고 이동할까요?", action:change};
  }
  function select(next:Channel | ChannelKind) {
    if (!data) return;
    const report = data;
    navigate(() => display(report,next));
  }
  function applyPreset(select:HTMLSelectElement) {
    if (!data || current?.target.kind !== "webhook") return;
    const value = select.value;
    select.value = "";
    if (value) current.target.body = preset(value, data.defaults);
  }
  function confirm() {
    const action = pending?.action;
    pending = null;
    action?.();
  }
  async function run(action:Action) {
    if (busy || closed) return;
    busy = true;
    error = notice = "";
    try {
      const result = await tools.notifications(action);
      if (closed) return;
      if ("sent" in result) {
        notice = live ? "테스트 전송 성공. 저장된 방문 알림은 그대로입니다."
          : "테스트 전송 성공. 실제 방문 알림은 꺼져 있습니다.";
        return;
      }
      const id = action.kind === "save" && !current?.id ? result.channels.at(-1)?.id : current?.id;
      display(result,result.channels.find(c => c.id === id) ?? result.channels[0] ?? "telegram");
      if (action.kind === "save") notice = current?.enabled ? "저장하고 서버에 적용했습니다." : "알림을 끈 상태로 저장했습니다.";
      if (action.kind === "delete") notice = "채널을 삭제했습니다.";
    } catch (reason) {
      if (!closed) error = describe(reason);
    } finally {
      busy = false;
    }
  }
  function submit(test = false) {
    if (!current || !data || busy || pending) return;
    notice = "";
    error = validate(current,saved) || sample?.error || "";
    if (error) return;
    const channel = current;
    const revision = data.revision;
    if (!test) return void run({kind:"save", channel, revision});
    pending = {title:"테스트 전송",label:"예시 전송",
      message:"현재 입력한 수신처로 미리보기 예시를 한 번 보냅니다. 꺼진 채널도 전송되며 연결된 자동화가 실행될 수 있습니다. 설정은 저장하지 않습니다.",
      action:() => void run({kind:"test", channel, revision, event})};
  }
  function remove() {
    if (!saved || !data) return;
    const id = saved.id, revision = data.revision;
    pending = {title:"알림 채널 삭제",label:"채널 삭제",danger:true,
      message:saved.target.kind === "telegram" && saved.target.inherited
        ? "이 채널을 삭제하면 발송을 중단합니다. config.toml과 기존 인증 파일은 유지됩니다."
        : "서버에 저장된 이 채널과 인증 정보를 삭제하고 발송을 중단합니다.",
      action:() => void run({kind:"delete", id, revision})};
  }
  function shortcut(e: KeyboardEvent) {
    if ($active === "notifications" && !pending && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      if (dirty) submit();
    }
  }
  onMount(() => void run({kind:"list"}));
  onDestroy(() => {closed = true; current = data = undefined; pending = null;});
</script>

<svelte:window on:keydown={shortcut}/>
<section class="notifications" aria-label="서버 알림 설정" aria-busy={busy}>
  <div class="inner">
    <header>
      <h1>알림 설정</h1>
      <span class="host">{host}</span>
      <button class="icon" title="서버 설정 다시 읽기" aria-label="알림 새로고침" disabled={busy}
        on:click={() => navigate(() => void run({kind:"list"}))}><RefreshCw size={15}/></button>
    </header>
    {#if !data || !current}
      {#if error}
        <p class="notice" role="alert">{error}</p>
        <button class="action" on:click={() => void run({kind:"list"})}>다시 시도</button>
      {:else}
        <p role="status">서버의 알림 설정을 읽고 있습니다…</p>
      {/if}
    {:else}
      <div class="scroll" bind:this={scroll}>
        <nav aria-label="알림 채널">
          {#each data.channels as channel (channel.id)}
            <button class="channel" disabled={busy} aria-pressed={channel.id === current.id}
              title={channel.name} on:click={() => select(channel)}>
              <i class:on={channel.enabled}></i><span>{channel.name}</span>
              <small>{channel.enabled ? "켬" : "끔"}</small>
            </button>
          {/each}
          {#if !limited}
            <button class="channel add" disabled={busy}
              aria-label="Telegram 채널 추가" aria-pressed={!current.id && current.target.kind === "telegram"}
              on:click={() => select("telegram")}><Plus size={14}/>Telegram</button>
            <button class="channel add" disabled={busy}
              aria-label="웹훅 채널 추가" aria-pressed={!current.id && current.target.kind === "webhook"}
              on:click={() => select("webhook")}><Plus size={14}/>웹훅</button>
          {:else}<small>최대 {data.defaults.limit}개</small>{/if}
        </nav>
        {#if $visitRule}
          <div class="suggested">
            <strong>방문 기록에서 가져온 조건</strong>
            <p>{describeRule($visitRule)}</p>
            <div class="actions">
              {#if current.rules}
                <button class="action" disabled={busy} on:click={()=>importRule(false)}>이 조건만 사용</button>
                <button class="action" disabled={busy || current.rules.length >= (data.defaults.rule_limit ?? 8)}
                  on:click={()=>importRule(true)}>기존 규칙에 추가</button>
              {:else}
                <p>규칙을 사용하려면 innk 서버를 업데이트하세요.</p>
              {/if}
              <button class="link" on:click={()=> $visitRule = null}>닫기</button>
            </div>
          </div>
        {/if}
        <fieldset disabled={busy} on:input={() => { notice = error = ""; }}>
          <div class="title">
            {#if current.target.kind === "telegram"}<Send size={16}/>{:else}<Webhook size={17}/>{/if}
            <h2>{editing ? "새 " : ""}{current.target.kind === "telegram" ? "Telegram" : "HTTPS 웹훅"}</h2>
            {#if dirty}<span class="unsaved">수정됨</span>{/if}
          </div>
          <div class="columns">
            <div class="stack">
              <label class="field">채널 이름
                <input aria-label="채널 이름" type="text" maxlength="60" autocomplete="off" bind:value={current.name}/>
              </label>
              {#if current.target.kind === "telegram"}
                <label class="field">봇 토큰
                  <input type="password" aria-label="봇 토큰" autocomplete="new-password" spellcheck="false"
                    placeholder={saved ? "등록됨 · 변경할 때만 입력" : "BotFather가 발급한 토큰"} bind:value={current.target.bot_token}/>
                </label>
                <label class="field">대화 ID
                  <input type="password" aria-label="대화 ID" autocomplete="new-password" spellcheck="false"
                    placeholder={saved ? "등록됨 · 변경할 때만 입력" : "숫자 ID"} bind:value={current.target.chat_id}/>
                </label>
                {#if saved?.target.kind === "telegram" && saved.target.inherited}
                  <p>기존 서버 인증 정보를 사용합니다. 교체할 때는 봇 토큰과 대화 ID를 함께 입력하세요.</p>
                {:else}
                  <p>BotFather에서 봇을 만들고 대화창에서 <code>/start</code>를 보낸 뒤 대화 ID를 입력하세요.</p>
                {/if}
              {:else}
                <label class="field">웹훅 주소
                  <input type="password" aria-label="웹훅 주소" autocomplete="new-password" spellcheck="false"
                    placeholder={saved ? "등록됨 · 변경할 때만 입력" : "https://…"} bind:value={current.target.url}/>
                </label>
                <label class="check"><input type="checkbox" bind:checked={current.target.use_bearer}/>Bearer 인증 사용</label>
                {#if current.target.use_bearer}
                  <label class="field">Bearer 토큰
                    <input type="password" aria-label="Bearer 토큰" autocomplete="new-password" spellcheck="false"
                      placeholder={saved?.target.kind === "webhook" && saved.target.use_bearer && !current.target.url
                        ? "등록됨 · 변경할 때만 입력" : "Bearer를 제외한 토큰"} bind:value={current.target.bearer}/>
                  </label>
                {/if}
                <p>공개 HTTPS 주소로 JSON을 POST합니다. 주소를 변경하면 인증 토큰도 다시 입력하세요.</p>
              {/if}
              <div class="rule">
                {#if current.rules}
                  <RuleEditor bind:rules={current.rules} limit={data.defaults.rule_limit ?? 8}/>
                  {#if issue}<p role="alert">{issue}</p>{/if}
                {:else}
                  <h3>알림을 받을 때</h3>
                  {#each options as kind}
                    <label class="check"><input type="checkbox" value={kind} bind:group={current.events}/>{events[kind]}</label>
                  {/each}
                  <p>이 서버는 본문 열람 알림을 지원합니다. 추가 규칙은 innk 업데이트 후 사용할 수 있습니다.</p>
                {/if}
              </div>
              <p class="security">인증 정보는 서버에 저장합니다. 메시지와 본문 양식에는 비밀값을 넣지 마세요.</p>
            </div>
            <div class="stack">
              <!-- B155. Keep disclosure controls next to both template editors. -->
              <div class="disclosure">
                <div class="fields" role="group" aria-label="채널에 보낼 정보">
                  <label class="check"><input type="checkbox" bind:checked={current.include_title}/>글 제목 포함</label>
                  {#if current.include_ip !== undefined}
                    <label class="check"><input type="checkbox" bind:checked={current.include_ip}/>접속 IP 포함</label>
                  {/if}
                  {#if current.include_location !== undefined}
                    <label class="check"><input type="checkbox" bind:checked={current.include_location}/>접속 지역 포함</label>
                  {/if}
                </div>
                {#if current.include_title}<p>비공개 글 제목도 선택한 수신처로 보냅니다.</p>{/if}
                {#if current.include_ip || current.include_location}
                  <p>선택한 접속 정보를 이 수신처에 보냅니다. 변수를 생략하면 메시지 끝에 표시합니다.</p>
                  {#if current.include_location}
                    <p>추정 지역은 <code>{'{{location}}'}</code> 전체 또는 <code>{'{{country}}'}</code> 국가, <code>{'{{region}}'}</code> 시·도, <code>{'{{city}}'}</code> 도시 중에서 고르세요.</p>
                    {#if data.defaults.location_mode === "off"}
                      <p class="geo-note">방문 통계가 꺼져 있어 실제 알림의 지역은 ‘미확인’으로 표시됩니다.</p>
                    {:else if data.defaults.location_mode === "local"}
                      <p class="geo-note">서버에 지역 DB가 설정되지 않아 외부 접속 지역은 ‘미확인’으로 표시됩니다.</p>
                    {:else if data.defaults.location_mode === "aggregate"}
                      <p class="geo-note">상세 기록이 꺼져 있어 비밀번호 제출 시 지역은 ‘미확인’으로 표시됩니다.</p>
                    {/if}
                  {/if}
                {:else if current.include_ip !== undefined || current.include_location !== undefined}
                  <p>선택하지 않은 정보의 변수는 빈 값으로 전송됩니다.</p>
                {:else if !current.include_title}
                  <p>제목 변수는 빈 값으로 전송됩니다.</p>
                {/if}
              </div>
              <TemplateInput bind:value={current.message} includeTitle={current.include_title} includeIp={current.include_ip} includeLocation={current.include_location} rules={!!current.rules}>
                <button class="link" on:click={() => {if (current && data) current.message = data.defaults.message;}}>기본 양식</button>
              </TemplateInput>
              {#if current.target.kind === "webhook"}
                <TemplateInput json bind:value={current.target.body} includeTitle={current.include_title} includeIp={current.include_ip} includeLocation={current.include_location} rules={!!current.rules}>
                  <select aria-label="JSON 양식 선택" on:change={e => applyPreset(e.currentTarget)}>
                    <option value="">양식 선택</option>
                    <option value="default">기본 JSON</option>
                    <option value="discord">Discord</option>
                    <option value="slack">Slack</option>
                  </select>
                </TemplateInput>
              {/if}
              <div class="example">
                <div class="line">
                  <h3>미리보기</h3>
                  <select aria-label="미리보기 이벤트" bind:value={event}>
                    {#each available as kind}
                      <option value={kind}>{events[kind]}</option>
                    {/each}
                  </select>
                </div>
                {#if sample?.error}<p role="alert">{sample.error}</p>
                {:else if sample}<pre data-testid="notification-preview">{sample.json ?? sample.text}</pre>{/if}
                <p>테스트는 예시 한 건만 보냅니다. 저장된 방문 알림 설정은 바뀌지 않습니다.</p>
              </div>
            </div>
          </div>
        </fieldset>
      </div>
      <footer>
        {#if error}<span class="response" role="alert">{error}</span>
        {:else if notice}<span class="response success" role="status"><Check size={14}/>{notice}</span>
        {:else if busy}<span class="response" role="status">처리 중…</span>{/if}
        <div class="delivery" class:paused={!live || !current.enabled}>
          <label class="toggle">
            <input type="checkbox" role="switch" aria-label="알림 사용" aria-describedby="delivery-hint"
              disabled={busy} bind:checked={current.enabled} on:change={() => {notice = error = "";}}/>
            {#if live !== current.enabled}
              {current.enabled ? "방문 알림 켜기" : "방문 알림 끄기"} · 저장 필요
            {:else}
              방문 알림 {live ? "켬" : "끔"}
            {/if}
          </label>
          <p id="delivery-hint" aria-live="polite">{deliveryHint}</p>
        </div>
        {#if saved}
          <button class="icon danger" aria-label="알림 채널 삭제" title="채널 삭제" disabled={busy} on:click={remove}><Trash2 size={15}/></button>
        {/if}
        <div class="actions">
          <button disabled={busy || !!issue || !sample || !!sample.error} class="action" on:click={() => submit(true)}><Send size={14}/>테스트 전송</button>
          <button disabled={busy || !dirty || !!issue || !sample || !!sample.error} class="action btn-primary" on:click={() => submit()}><Save size={14}/>저장</button>
        </div>
      </footer>
    {/if}
  </div>
</section>
{#if pending}
  <ConfirmModal title={pending.title} message={pending.message} target={current?.name ?? ""}
    confirmLabel={pending.label} danger={!!pending.danger} {busy} on:cancel={() => pending = null} on:confirm={confirm}/>
{/if}

<style>
  .notifications { container-type:inline-size; flex:1; min-height:0; min-width:0; overflow:hidden;
    font:13px/1.5 var(--font-ui); background:var(--primary-color); color:var(--reverse-primary-color); }
  .inner { max-width:1110px; margin:auto; height:100%; display:flex; flex-direction:column; padding:0 clamp(14px,3cqi,34px); }
  header,nav,footer,.line,.title,.toggle,.check,.actions,button,.success { display:flex; align-items:center; gap:8px; }
  header { flex:none; gap:12px; padding:17px 0 13px; }
  .host { color:var(--muted-fg); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  h1,h2,h3,p,pre,fieldset { margin:0; }
  h1,h2,h3 { font-weight:600; white-space:nowrap; }
  h1 { font-size:18px; }
  h2 { font-size:14px; }
  h3 { font-size:13px; }
  .scroll { overflow-y:auto; min-width:0; flex:1; scrollbar-gutter:stable; }
  .scroll,fieldset { min-height:0; }
  fieldset { border:0; padding:0 4px 20px 0; min-width:0; }
  nav { gap:3px; border-bottom:1px solid var(--border-color); flex-wrap:wrap; }
  button { border:0; padding:5px 7px; background:none; color:inherit; font:inherit; white-space:nowrap; border-radius:3px; }
  button:hover:not(:disabled):not(.btn-primary) { background:var(--list-hover); }
  .channel { padding:7px 10px; gap:7px; border-radius:0; border-bottom:2px solid transparent; color:var(--muted-fg); max-width:100%; }
  .channel[aria-pressed=true] { color:var(--reverse-primary-color); border-color:var(--accent-color); background:var(--accent-tint); }
  .channel span { text-overflow:ellipsis; white-space:nowrap; overflow:hidden; max-width:185px; }
  .channel.add { color:var(--accent-strong); }
  .channel i { width:7px; height:7px; border:1px solid var(--muted-fg); border-radius:100%; }
  .channel i.on { background:var(--success-color); border-color:var(--success-color); }
  header .icon,.actions { margin-left:auto; }
  .title { flex-wrap:wrap; padding:17px 0 15px; }
  .toggle,.check { cursor:pointer; width:fit-content; }
  .delivery { display:grid; gap:3px; flex:1 1 240px; min-width:0; }
  .toggle { font-weight:600; gap:7px; }
  .delivery.paused .toggle { color:var(--warning-color); }
  .delivery p { line-height:1.4; word-break:keep-all; }
  .toggle input { appearance:none; margin:0; border-radius:12px; width:29px; height:16px; position:relative;
    border:1px solid var(--muted-fg); background:transparent; cursor:pointer; }
  .toggle input::before { content:""; position:absolute; width:10px; height:10px; background:var(--muted-fg); border-radius:50%; left:2px; top:2px; }
  .toggle input:checked { background:var(--accent-color); border-color:var(--accent-color); }
  .toggle input:checked::before { background:white; left:15px; }
  .unsaved { color:var(--muted-fg); font-size:11px; }
  .columns { display:grid; grid-template-columns:minmax(240px, .85fr) minmax(0,1.3fr); gap:clamp(20px,4cqi,44px); }
  .stack,.field,.rule,.example { display:flex; flex-direction:column; min-width:0; }
  .stack { gap:13px; }
  .disclosure { display:grid; gap:5px; padding-bottom:12px; border-bottom:1px solid var(--border-color); }
  .fields { display:flex; align-items:center; flex-wrap:wrap; gap:6px 18px; padding:2px 0; }
  .fields label { white-space:nowrap; }
  .geo-note { border-left:2px solid var(--accent-color); padding-left:8px; color:var(--reverse-primary-color); }
  .disclosure code { color:var(--reverse-primary-color); font-size:11px; }
  .field { font-weight:500; gap:5px; }
  .check input { width:14px; height:14px; flex:none; margin:0; accent-color:var(--accent-color); }
  .field input,select { border:1px solid var(--input-border); background:var(--input-bg-color); color:inherit;
    border-radius:3px; padding:6px 8px; min-width:0; font:13px/1.5 var(--font-ui); }
  input:focus-visible,select:focus-visible,button:focus-visible { outline:1px solid var(--accent-color); outline-offset:1px; }
  select { font-size:12px; padding:3px 5px; }
  code,pre { font-family:var(--font-mono); }
  .rule { gap:10px; border-top:1px solid var(--border-color); padding-top:15px; }
  .example { gap:8px; }
  .line { justify-content:space-between; flex-wrap:wrap; }
  .link { color:var(--accent-strong); font-size:12px; padding:3px 5px; }
  p { font-size:12px; color:var(--muted-fg); overflow-wrap:anywhere; line-height:1.6; }
  .suggested { padding:10px 12px; margin-top:10px; border-left:2px solid var(--accent-color);
    background:var(--accent-tint); display:grid; gap:6px; }
  .suggested .actions { margin-left:0; }
  .security { border-left:2px solid var(--border-color); padding-left:10px; }
  pre { padding:11px 13px; border-left:2px solid var(--accent-color); border-radius:2px;
    background:var(--code-block-bg); white-space:pre-wrap; overflow-wrap:anywhere; max-height:240px;
    overflow:auto; font-size:12px; line-height:1.65; user-select:text; }
  .notice { padding:10px 0; }
  footer { padding:12px 0; flex-wrap:wrap; flex:none; border-top:1px solid var(--border-color); }
  .response { flex-basis:100%; min-width:0; font-size:12px; overflow-wrap:anywhere; }
  .actions { flex-wrap:wrap; }
  .action { gap:6px; padding:5px 12px; width:fit-content; border:1px solid var(--input-border); }
  .btn-primary { background:var(--btn-confirm-bg); color:var(--btn-confirm-text); border-color:transparent; }
  .btn-primary:hover:not(:disabled) { background:var(--btn-confirm-hover-bg); }
  [role=alert],.danger { color:var(--error-color); }
  .success { color:var(--success-color); }
  button:disabled { opacity:.55; }
  @container (max-width:670px) {
    .columns { grid-template-columns:minmax(0,1fr); }
    .stack { gap:11px; }
    .delivery { flex-basis:100%; }
    header { padding:12px 0 10px; }
    .channel { padding:6px; }
  }
  @container (max-width:360px) {
    .actions { gap:4px; }
    .action { font-size:12px; padding:5px 7px; }
  }
</style>
