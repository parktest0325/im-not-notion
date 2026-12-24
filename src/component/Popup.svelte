<script lang="ts">
  // B65. Native modality keeps focus and pointer events in the foremost workbench dialog.
  import { X } from "lucide-svelte";
  import { present } from "./dialogs";
  export let show = true;
  export let title: string;
  export let isLoading = false;
  export let busy = false;
  export let closePopup: (() => void) | undefined = undefined;
  export let escape = true;
  export let lightDismiss = false;
  export let width = "512px";
  export let describedBy: string | undefined = undefined;

  function cancel(event: Event) {
    event.preventDefault();
    if (escape && !busy) closePopup?.();
  }

  function outside(event: PointerEvent) {
    if (!lightDismiss || busy || event.target !== event.currentTarget) return;
    const r = (event.currentTarget as HTMLDialogElement).getBoundingClientRect();
    if (event.clientX < r.left || event.clientX > r.right ||
        event.clientY < r.top || event.clientY > r.bottom) {
      event.preventDefault();
      closePopup?.();
    }
  }
</script>

{#if show}
  <dialog class="popup-content modal-surface" style:width aria-label={title}
    aria-describedby={describedBy} aria-busy={busy || isLoading}
    use:present on:cancel={cancel} on:pointerdown={outside}>
    <header>
      <slot name="leading" />
      <h2 title={title}>{title}</h2>
      <slot name="tools" />
      {#if closePopup}
        <button type="button" class="popup-close editor-icon" title="닫기" aria-label="닫기"
          disabled={busy} on:click={closePopup}><X size={16}/></button>
      {/if}
    </header>
    <div class="popup-body">
      {#if isLoading}<p role="status">불러오는 중…</p>{:else}<slot />{/if}
    </div>
    {#if $$slots.actions && !isLoading}
      <footer class="popup-actions"><slot name="actions" /></footer>
    {/if}
  </dialog>
{/if}

<style>
  dialog {
    position:fixed; inset:0; margin:auto; padding:0; border-radius:4px;
    max-width:calc(100vw - 24px); max-height:calc(100dvh - 24px);
    color:var(--reverse-primary-color); font:13px/1.55 var(--font-ui);
    overflow:visible;
  }
  dialog[open] { display:flex; flex-direction:column; }
  dialog::backdrop { background:var(--overlay-bg-color); }
  header, footer { display:flex; align-items:center; gap:8px; flex:none; }
  header { min-height:40px; padding:6px 10px 6px 16px; border-bottom:1px solid var(--border-color); }
  h2 { min-width:0; flex:1; font-size:13px; font-weight:600; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .popup-body {
    display:flex; flex-direction:column; min-height:0; gap:12px; padding:16px;
    overflow:auto; overflow-wrap:anywhere; overscroll-behavior:contain;
  }
  .popup-body > :global(*) { flex-shrink:0; }
  footer:empty { display:none; }
  footer {
    border-top:1px solid var(--border-color); background:var(--secondary-color);
    border-radius:0 0 4px 4px; padding:10px 14px; flex-wrap:wrap; justify-content:flex-end;
  }
  footer :global(button) { font:inherit; padding:3px 14px; min-width:68px; min-height:28px; border-radius:3px; }
  /* B173. Clicking a dialog control must not replace the selection in the editor underneath. */
  dialog :global(button), dialog :global(label) { user-select:none; }
  dialog :global(button:disabled) { opacity:.52; }
  dialog :global(button:focus-visible) { outline-offset:2px; }
  @media (max-height:360px) {
    header { min-height:32px; padding-block:3px; }
    footer { padding-block:6px; }
    .popup-body { padding-block:10px; }
  }
</style>
