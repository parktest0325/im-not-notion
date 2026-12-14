<script lang="ts">
  // B65. Name the target separately so a long path never hides the decision.
  import { createEventDispatcher } from "svelte";
  import { Save, TriangleAlert } from "lucide-svelte";
  import Popup from "./Popup.svelte";

  export let title: string;
  export let message: string;
  export let target = "";
  export let confirmLabel: string;
  export let discardLabel = "";
  export let danger = false;
  export let busy = false;
  export let allowConfirm = true;

  const descriptionId = crypto.randomUUID();
  const dispatch = createEventDispatcher<{ confirm: void; discard: void; cancel: void }>();
  function cancel() { if (!busy) dispatch("cancel"); }
</script>

<Popup {title} {busy} describedBy={descriptionId} closePopup={cancel} width="424px">
  <span slot="leading" class:danger>
    <svelte:component this={danger ? TriangleAlert : Save} size={16}/>
  </span>
  <p id={descriptionId}>{message}</p>
  {#if target}<div class="target" dir="auto">{target}</div>{/if}
  <svelte:fragment slot="actions">
    {#if discardLabel}
      <button type="button" disabled={busy} on:click={() => dispatch("discard")}>{discardLabel}</button>
    {/if}
    <button type="button" data-initial-focus={danger || !allowConfirm || undefined}
      disabled={busy} on:click={cancel}>취소</button>
    <button type="button" class:btn-danger-solid={danger} class:btn-primary={!danger}
      data-initial-focus={!danger || undefined} disabled={busy || !allowConfirm}
      on:click={() => dispatch("confirm")}>{busy ? "처리 중…" : confirmLabel}</button>
  </svelte:fragment>
</Popup>

<style>
  span { color:var(--accent-strong); }
  span.danger { color:var(--error-color); }
  p { white-space:pre-line; }
  .target {
    max-height:30dvh; overflow:auto; white-space:pre-wrap; overflow-wrap:anywhere;
    background:var(--code-block-bg); border:1px solid var(--border-color); border-radius:3px; padding:7px 10px;
    color:var(--reverse-secondary-color); font:13px/1.5 var(--font-mono); user-select:text;
  }
</style>
