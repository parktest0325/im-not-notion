<script lang="ts">
  // B173/B174. Changes are local to this dialog until Apply succeeds.
  import { Check, Keyboard, RotateCcw, Search, X } from "lucide-svelte";
  import Popup from "../component/Popup.svelte";
  import { eventToString, resolvedMap } from "../shortcut";
  import {
    applyVimSettings, defaultOwner, keyChoices, keyLabel, validChord, vimApplying,
    vimDialog, vimSettings, type KeyOwner,
  } from "./vimSettings";

  const mac = /Mac/.test(navigator.platform);
  let enabled = $vimSettings.enabled;
  let keys = { ...$vimSettings.keys };
  $: busy = $vimApplying;
  let error = "";
  let query = "";
  let recorded = "";
  let field: HTMLInputElement;
  $: rows = keyChoices($resolvedMap, keys, recorded, mac);
  $: visible = rows.filter(row => recorded ? row.id === recorded :
    [row.label, row.inn, row.vim].some(text => text && text.toLowerCase().includes(query.trim().toLowerCase())));

  function record(event: KeyboardEvent) {
    if (event.isComposing || event.getModifierState("AltGraph")) return;
    const id = eventToString(event);
    if (!validChord(id)) return;
    event.preventDefault();
    event.stopPropagation();
    recorded = id;
    query = keyLabel(id);
  }

  function choose(id: string, owner: KeyOwner) {
    if (owner === defaultOwner(id, $resolvedMap)) delete keys[id];
    else keys[id] = owner;
    keys = { ...keys };
  }

  function close() {
    vimDialog.set(false);
  }

  async function apply() {
    if (busy) return;
    error = "";
    try {
      if (await applyVimSettings({ enabled, keys })) close();
    } catch {
      error = "Vim 설정을 적용할 수 없습니다. 이전 설정을 유지합니다.";
    }
  }
</script>

<Popup title="Vim 모드 설정" width="556px" closePopup={close} {busy}>
  <Keyboard slot="leading" size={17}/>
  <label class="enable">
    <span>글 읽기와 편집에서 Vim 사용<small>이 기기의 모든 연결에 적용됩니다.</small></span>
    <!-- B179. The dialog previews its own choice until Apply. -->
    <span class="choice-mode" class:enabled>
      {enabled ? "VIM" : "일반 모드"}
      <input type="checkbox" role="switch" aria-label="Vim 모드 사용" bind:checked={enabled} disabled={busy} data-initial-focus/>
    </span>
  </label>
  {#if enabled}
    <div class="tips">
      <span><kbd>h j k l</kbd> 이동</span>
      <span><kbd>i</kbd> 앞에 입력</span><span><kbd>a</kbd> 뒤에 입력</span>
      <span><kbd>Esc</kbd> 일반 모드</span>
      <span><kbd>v</kbd> 글자 선택</span><span><kbd>Shift+V</kbd> 줄 선택</span>
      <span><kbd>Ctrl+V</kbd> {rows.find(row => row.id === "Ctrl+v")?.owner === "vim" ? "블록 선택" : "붙여넣기"}</span>
      <span><kbd>y</kbd> 복사</span><span><kbd>p</kbd> 붙여넣기</span>
      <span><kbd>:42</kbd> 42행 이동</span>
      <span><kbd>:w</kbd> 저장 후 읽기</span><span><kbd>:wq</kbd> 저장 후 탭 닫기</span>
    </div>
    <div class="heading">
      <h3>단축키 우선순위</h3>
      <button class="restore" disabled={!Object.keys(keys).length || busy} on:click={() => keys = {}}>
        <RotateCcw size={13}/>기본값 복원
      </button>
    </div>
    <div class="filter">
      <Search size={15}/>
      <input type="text" bind:this={field} bind:value={query} on:input={() => recorded = ""}
        on:keydown={record} aria-label="단축키 검색" placeholder="기능을 검색하거나 키 조합을 누르세요" spellcheck="false" />
      {#if query}
        <button class="editor-icon" aria-label="검색어 지우기"
          on:click={() => { recorded = query = ""; field.focus(); }}><X size={14}/></button>
      {/if}
    </div>
    <section aria-label="키별 우선순위">
      <div class="row header"><span>단축키</span><span>INN</span><span>Vim</span></div>
      {#each visible as row (row.id)}
        <div class="row" role="group" aria-label={row.label}>
          <span class="key" class:changed={!!keys[row.id]} title={row.label}>{row.label}</span>
          {#each ["inn", "vim"] as owner}
            {@const isInn = owner === "inn"}
            {@const target = isInn ? "INN" : "Vim"}
            {@const description = (isInn ? row.inn : row.vim) || (isInn ? "기본 단축키" : "Vim에 위임")}
            <button type="button" class="choice" aria-pressed={row.owner === owner}
              aria-label={row.label + " · " + target} title={target + " · " + description}
              disabled={busy} on:click={() => choose(row.id, isInn ? "inn" : "vim")}>
              {#if row.owner === owner}<Check size={14}/>{/if}
              <span>{description}</span>
            </button>
          {/each}
        </div>
      {:else}
        <p>일치하는 항목이 없습니다. 검색칸에서 키 조합을 직접 눌러 보세요.</p>
      {/each}
    </section>
    {#if visible.length === 1 && visible[0].id === "Ctrl+v"}
      <small>기본 설정에서는 읽기·일반 모드에서 블록을 선택하고, 입력 모드에서 붙여넣습니다.</small>
    {:else}
      <small>본문에 포커스가 있을 때만 적용됩니다. Vim이 처리하지 않는 키는 INN에 전달됩니다.</small>
    {/if}
  {:else}
    <p>켜면 본문 편집을 일반 모드로 시작합니다. 입력과 이동, 선택, 명령줄을 사용할 수 있고 단축키마다 INN과 Vim 중 어디에서 먼저 처리할지 고를 수 있습니다.</p>
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
  <svelte:fragment slot="actions">
    <button disabled={busy} on:click={close}>취소</button>
    <button class="btn-primary" disabled={busy} on:click={apply}>적용</button>
  </svelte:fragment>
</Popup>

<style>
  .enable, .heading, .restore, .filter, .tips, .tips span, .choice {
    display:flex; align-items:center; gap:6px;
  }
  .enable, .heading { justify-content:space-between; }
  .enable, h3 { font-size:13px; font-weight:600; }
  .enable { cursor:pointer; }
  .choice-mode { display:flex; align-items:center; gap:8px; white-space:nowrap; color:var(--muted-fg); }
  .choice-mode.enabled { color:var(--accent-strong); font:700 13px var(--font-mono); }
  .enable input {
    appearance:none; margin:0; padding:2px; width:30px; height:16px;
    border:1px solid var(--muted-fg); border-radius:10px; background:transparent; cursor:pointer;
  }
  .enable input::before {
    content:""; display:block; border-radius:50%; width:10px; height:10px; background:var(--muted-fg);
  }
  .enable input:checked { background:var(--btn-confirm-bg); border-color:var(--btn-confirm-bg); }
  .enable input:checked::before { background:var(--btn-confirm-text); transform:translateX(14px); }
  .enable input:focus-visible { outline:2px solid var(--accent-color); outline-offset:3px; }
  @media (prefers-reduced-motion:no-preference) { .enable input::before { transition:transform 120ms; } }
  small, p { display:block; font-size:12px; font-weight:400; color:var(--muted-fg); }
  .tips {
    flex-wrap:wrap; gap:5px 14px; padding:9px 10px;
    background:var(--secondary-color); color:var(--reverse-secondary-color); font-size:12px;
  }
  kbd, .key { font:12px var(--font-mono); }
  kbd { padding:0 4px; color:var(--reverse-primary-color); background:var(--input-bg-color); border:1px solid var(--border-color); }
  .restore { font-size:12px; border:0; color:var(--accent-strong); background:none; padding:2px 0; }
  .filter {
    padding:0 7px; min-height:29px; margin-top:-6px;
    border:1px solid var(--input-border); color:var(--muted-fg); background:var(--input-bg-color);
  }
  .filter:focus-within { border-color:var(--accent-color); }
  .filter input { font:inherit; flex:1; min-width:0; outline:0; padding:0; border:0; }
  .filter :global(svg), .choice :global(svg) { flex:none; }
  section {
    margin-top:-5px; height:min(313px,40dvh); overflow:auto;
    border:1px solid var(--border-color); overscroll-behavior:contain; scrollbar-gutter:stable;
  }
  .row {
    display:grid; align-items:stretch;
    grid-template-columns:minmax(72px, 0.74fr) repeat(2, minmax(0, 1fr));
    padding:3px; gap:4px; border-bottom:1px solid var(--border-color);
  }
  .row:last-child { border:0; }
  .key, .header span { padding:4px 6px; align-self:center; }
  .key { overflow-wrap:anywhere; }
  .key.changed { color:var(--accent-strong); box-shadow:inset 2px 0 var(--accent-color); }
  .header { position:sticky; top:0; font-size:12px; font-weight:600; background:var(--secondary-color); }
  .header span:not(:first-child) { text-align:center; }
  .choice {
    justify-content:center; color:var(--reverse-secondary-color); background:none;
    font-size:12px; border:1px solid transparent; border-radius:2px; padding:3px 6px;
  }
  .choice:hover { background:var(--list-hover); }
  .choice[aria-pressed=true] { color:var(--accent-strong); background:var(--accent-tint); }
  .choice span { min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  section p { padding:12px; }
  [role=alert] { color:var(--error-color); }
  @media(max-width:475px) {
    .choice { gap:2px; padding:4px 2px; }
    .choice span { white-space:normal; word-break:keep-all; }
  }
</style>
