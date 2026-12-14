<script lang="ts">
  import { frontDialog } from "./dialogs";
  import { onDestroy } from "svelte";
  import { CircleCheck, CircleAlert, Info, X } from "lucide-svelte";
  import { fly } from "svelte/transition";
  import { toasts } from "../stores";

  const DURATION = 3000;
  const timers = new Map<number, ReturnType<typeof setTimeout>>();

  // B65. A modal makes controls outside its subtree inert, including toast buttons.
  function host(node: HTMLElement, dialog?: HTMLDialogElement) {
    const root = node.parentElement!;
    function update(next?: HTMLDialogElement) { (next ?? root).appendChild(node); }
    update(dialog);
    return { update };
  }

  onDestroy(() => timers.forEach(t => clearTimeout(t)));

  function dismiss(id: number) {
    const t = timers.get(id);
    if (t) clearTimeout(t);
    timers.delete(id);
    toasts.update(t => t.filter(item => item.id !== id));
  }

  function startTimer(id: number) {
    const t = timers.get(id);
    if (t) clearTimeout(t);
    timers.set(id, setTimeout(() => dismiss(id), DURATION));
  }

  function pauseTimer(id: number) {
    const t = timers.get(id);
    if (t) clearTimeout(t);
  }

  $: $toasts.forEach(toast => {
    if (!timers.has(toast.id)) {
      startTimer(toast.id);
    }
  });
</script>

<div class="toast-container" use:host={$frontDialog}>
  {#each $toasts as toast (toast.id)}
    <div
      role="alert"
      class="toast toast-{toast.type}"
      transition:fly={{ y: 6, duration: 120 }}
      on:mouseenter={() => pauseTimer(toast.id)}
      on:mouseleave={() => startTimer(toast.id)}
    >
      <span class="symbol"><svelte:component this={toast.type === "error" ? CircleAlert : toast.type === "success" ? CircleCheck : Info} size={16}/></span>
      <span class="toast-message">{toast.message}</span>
      <button class="toast-close" aria-label="알림 닫기" on:click={() => dismiss(toast.id)}><X size={15}/></button>
    </div>
  {/each}
</div>

<style>
  .toast-container {
    position: fixed;
    bottom: 34px;
    right: 12px;
    z-index: 9999;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    max-width: min(24rem, calc(100vw - 24px));
    pointer-events:none;
  }

  .toast {
    display: flex;
    align-items: flex-start;
    gap: 0.5rem;
    padding: 10px 12px;
    pointer-events:auto;
    border-radius: 3px;
    font-size: 13px;
    background: var(--popup-bg-color);
    color: var(--reverse-primary-color);
    border: 1px solid var(--border-color);
    --tone:var(--info-color);
    text-align: left;
    box-shadow: var(--shadow-toast);
    width: 100%;
    user-select: text;
  }

  .toast-message {
    flex: 1;
    overflow-wrap:anywhere;
  }

  .symbol { color:var(--tone); margin-top:2px; }
  .toast-close {
    margin-top:2px;
    flex-shrink: 0;
    background: none;
    border: none;
    color: inherit;
    font-size: 1.1rem;
    cursor: pointer;
    padding: 0;
    line-height: 1;
    opacity: 0.7;
    box-shadow: none;
  }

  .toast-close:hover {
    opacity: 1;
    background: none;
  }

  .toast-error { --tone:var(--error-color); }
  .toast-success { --tone:var(--success-color); }
</style>
