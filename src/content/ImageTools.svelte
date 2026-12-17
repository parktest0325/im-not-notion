<script lang="ts">
  // B59. No upload or document change until the user confirms the selected occurrence.
  import { onMount, tick } from "svelte";
  import { AlignLeft, AlignCenter, AlignRight, ImagePlus, Trash2, X } from "lucide-svelte";
  import { imageLength, type ImageFields, type InlineImage } from "./inlineImages";
  export let token: InlineImage;
  export let anchor: DOMRect;
  export let busy: boolean;
  export let managed: boolean;
  export let close: (focus?: boolean) => void;
  export let apply: (fields: ImageFields | null, file?: File) => Promise<void>;

  let panel: HTMLDialogElement;
  let upload: HTMLInputElement;
  let file: File | undefined;
  let alt = token.alt, title = token.title, align = token.align;
  let error = "";
  const choices = [
    ["left", "왼쪽", AlignLeft], ["center", "가운데", AlignCenter], ["right", "오른쪽", AlignRight],
  ] as const;
  let dims = [
    { label: "너비", value: token.width },
    { label: "최대 너비", value: token.maxWidth },
  ].map(({ label, value }) => ({
    label, amount: value?.replace(/px|%/g, "") ?? "", unit: value?.endsWith("%") ? "%" : "px",
  }));
  $: sizes = dims.map(d => d.amount ? imageLength(d.amount + d.unit) : undefined);
  $: invalid = dims.findIndex((d, i) => !!d.amount && !sizes[i]);

  function place() {
    if (!panel) return;
    const { width, height } = panel.getBoundingClientRect();
    const below = anchor.bottom + 6;
    const above = anchor.top - height - 6;
    const left = Math.min(innerWidth - width - 8, anchor.left);
    const top = below + height <= innerHeight - 8 ? below : above >= 8 ? above : innerHeight - height - 8;
    panel.style.left = Math.max(8, left) + "px";
    panel.style.top = Math.max(8, top) + "px";
  }

  onMount(() => {
    panel.addEventListener("keydown", onKey);
    panel.show();
    panel.querySelector("input")?.focus({ preventScroll: true });
    place();
    const observer = new ResizeObserver(place);
    observer.observe(panel);
    return () => { panel.removeEventListener("keydown", onKey); observer.disconnect(); };
  });

  function onKey(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.key === "Escape" && !event.isComposing) {
      event.preventDefault();
      if (!busy) close();
    }
  }

  async function submit(remove = false) {
    if (busy || (!remove && invalid >= 0)) return;
    error = "";
    try {
      await apply(remove ? null : { alt, title, width: sizes[0], maxWidth: sizes[1], align }, remove ? undefined : file);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
      await tick();
      place();
    }
  }
</script>

<svelte:window on:resize={place} on:pointerdown|capture={(e) => {
  if (!busy && panel && e.target instanceof Node && !panel.contains(e.target)) close(false);
}} />

<dialog aria-label="이미지 편집" bind:this={panel}>
  <form on:submit|preventDefault={() => submit()}>
    <header>
      <strong>이미지 편집</strong>
      <button type="button" aria-label="닫기" disabled={busy} on:click={() => close()}><X size={16}/></button>
    </header>
    <fieldset disabled={busy}>
      <label><span>대체 문구</span><input type="text" bind:value={alt} placeholder="이미지의 내용" /></label>
      <label><span>설명</span><input type="text" bind:value={title} placeholder="이미지 아래 표시할 설명" /></label>
      {#if token.layout}
        <div class="row">
          <span>정렬</span>
          <div class="choices">
            <button type="button" aria-pressed={!align} on:click={() => align = undefined}>기본</button>
            {#each choices as [id, label, Icon]}
              <button type="button" aria-label={label + " 정렬"} title={label + " 정렬"} aria-pressed={align === id}
                on:click={() => align = id}><svelte:component this={Icon} size={15}/></button>
            {/each}
            {#if token.align?.startsWith("float-")}
              <button type="button" aria-pressed={align === token.align} on:click={() => align = token.align}>기존 배치</button>
            {/if}
          </div>
        </div>
        {#each dims as d, i}
          <div class="row">
            <label for={"img-dim-" + i}>{d.label}</label>
            <input id={"img-dim-" + i} type="text" inputmode="numeric" placeholder="자동" bind:value={d.amount} aria-invalid={invalid === i} />
            <select aria-label={d.label + " 단위"} bind:value={d.unit}>
              <option>px</option><option>%</option>
            </select>
          </div>
        {/each}
        <div class="row preset">
          <span></span>
          <div class="choices">
            {#each [25, 50, 75, 100] as n}
              <button type="button" title={"최대 너비 " + n + "%"} aria-pressed={sizes[1] === n + "%"}
                on:click={() => dims[1] = { ...dims[1], amount:String(n), unit:"%" }}>{n}%</button>
            {/each}
          </div>
        </div>
      {/if}
      {#if invalid >= 0}
        <p role="alert">{dims[invalid].unit === "%" ? "비율은 1~100 사이의 정수로 입력하세요." : "픽셀은 양의 정수로 입력하세요."}</p>
      {:else if error}
        <p role="alert">{error}</p>
      {/if}
      {#if file}
        <div class="file">
          <span title={file.name}>{file.name}</span>
          <button type="button" aria-label="교체 취소" on:click={() => file = undefined}><X size={14}/></button>
        </div>
      {/if}
      <footer>
        <input type="file" hidden accept="image/png,image/jpeg,image/webp,image/gif" bind:this={upload}
          on:change={() => { file = upload.files?.[0] ?? file; upload.value = ""; error = ""; }} />
        <button type="button" on:click={() => upload.click()}><ImagePlus size={15}/>교체</button>
        <button type="button" class="remove" title={managed ? "마지막 참조를 제거하면 저장할 때 글 전용 폴더의 파일도 삭제합니다." : "첨부 파일은 유지됩니다"} on:click={() => submit(true)}>
          <Trash2 size={14}/>본문에서 제거
        </button>
        <button class="primary btn-primary" type="submit" disabled={invalid >= 0}>적용</button>
      </footer>
    </fieldset>
  </form>
</dialog>

<style>
  dialog {
    position:fixed; inset:auto; margin:0; z-index:100;
    width:min(324px, calc(100vw - 16px)); max-height:calc(100vh - 16px); overflow:auto;
    background:var(--popup-bg-color); border:1px solid var(--border-color); border-radius:5px;
    color:var(--reverse-primary-color); box-shadow:var(--shadow-popup);
    font:13px/1.5 var(--font-ui); padding:8px 12px 10px;
  }
  header, footer, .choices, .file { display:flex; align-items:center; gap:4px; }
  header { justify-content:space-between; margin-bottom:8px; }
  fieldset { display:grid; gap:7px; min-width:0; }
  fieldset > label, .row { display:grid; grid-template-columns:66px minmax(0,1fr) auto; gap:5px; align-items:center; }
  fieldset > label input { grid-column:2 / -1; }
  .choices { grid-column:2 / -1; gap:2px; }
  button:not(.primary) { background:transparent; }
  button { border:0; display:inline-flex; align-items:center; justify-content:center; gap:5px; min-height:26px; padding:0 6px; border-radius:3px; }
  button:not(.primary):hover { background:var(--button-hover-bg-color); }
  button[aria-pressed=true] { color:var(--accent-strong); background:var(--accent-tint); outline:1px solid var(--accent-color); }
  .choices button { min-width:34px; }
  .preset button { font-size:12px; flex:1; background:var(--input-bg-color); }
  input,select { min-width:0; height:27px; padding:2px 6px; border:1px solid var(--input-border); background:var(--input-bg-color); border-radius:2px; }
  select { width:58px; }
  input:focus,select:focus,button:focus-visible { outline:1px solid var(--accent-color); }
  input[aria-invalid=true] { outline:1px solid var(--error-color); }
  .file span { flex:1; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .remove, [role=alert] { color:var(--error-color); }
  footer { border-top:1px solid var(--border-color); padding-top:8px; margin-top:3px; }
  .primary { margin-left:auto; padding:0 14px; }
  button:disabled { opacity:.55; cursor:default; }
</style>
