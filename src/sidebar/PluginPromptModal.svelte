<script lang="ts">
  import Popup from "../component/Popup.svelte";
  import { createEventDispatcher } from "svelte";
  import { PromptKind, type PluginPrompt } from "../types/generated";

  export let prompt: PluginPrompt | null;

  const dispatch = createEventDispatcher<{
    respond: { id: string; value: any };
    cancel: { id: string };
  }>();

  let selectedValues: Set<string> = new Set();
  let inputValue: string = "";

  // B183. A Svelte update during typing must not restore the prompt default.
  let initialized = "";
  $: if (prompt && initialized !== prompt.id) {
    initialized = prompt.id;
    selectedValues = new Set();
    inputValue = prompt.default_value ?? "";
  } else if (!prompt) {
    initialized = "";
  }

  function toggleSelect(value: string) {
    if (prompt?.multiple) {
      const next = new Set(selectedValues);
      if (next.has(value)) next.delete(value);
      else next.add(value);
      selectedValues = next;
    } else {
      selectedValues = new Set([value]);
    }
  }

  function submit() {
    if (!prompt) return;
    let value: any;
    if (prompt.kind === PromptKind.Confirm) {
      value = true;
    } else if (prompt.kind === PromptKind.Select) {
      if (prompt.multiple) {
        value = Array.from(selectedValues);
      } else {
        value = Array.from(selectedValues)[0] ?? null;
      }
    } else {
      value = inputValue;
    }
    dispatch("respond", { id: prompt.id, value });
  }

  function cancel() {
    if (!prompt) return;
    if (prompt.kind === PromptKind.Confirm) {
      dispatch("respond", { id: prompt.id, value: false });
    } else {
      dispatch("cancel", { id: prompt.id });
    }
  }
</script>

{#if prompt}
  <Popup title={prompt.title || prompt.plugin} closePopup={cancel}>
    <p class="text-xs text-muted-2 mb-1">{prompt.plugin}</p>
    {#if prompt.message}
      <p class="text-xs mb-3 whitespace-pre-line break-words">{prompt.message}</p>
    {/if}

    <div class="overflow-auto">
      {#if prompt.kind === PromptKind.Confirm}
        <!-- nothing extra; confirm = ok/cancel buttons -->
      {:else if prompt.kind === PromptKind.Select}
        <div class="space-y-1">
          {#each prompt.items ?? [] as item}
            <label class="flex items-start gap-2 px-2 py-1.5 rounded hover-surface cursor-pointer text-xs">
              <input
                type={prompt.multiple ? "checkbox" : "radio"}
                name={prompt.id}
                checked={selectedValues.has(item.value)}
                on:change={() => toggleSelect(item.value)}
                class="mt-0.5"
              />
              <div class="flex-1 min-w-0">
                <div class="truncate">{item.label}</div>
                {#if item.description}
                  <div class="text-[11px] text-muted-2 whitespace-pre-line break-words">{item.description}</div>
                {/if}
              </div>
            </label>
          {/each}
        </div>
      {:else if prompt.kind === PromptKind.Input}
        <input
          type="text" data-initial-focus aria-label={prompt.title}
          class="w-full rounded px-2 py-1 text-xs"
          bind:value={inputValue}
          on:keydown={(e) => !e.isComposing && e.key === "Enter" && submit()}
        />
      {/if}
    </div>

    <svelte:fragment slot="actions">
      <button on:click={cancel} data-initial-focus={prompt.kind === PromptKind.Confirm || undefined}>취소</button>
      <button class="btn-primary" on:click={submit} disabled={prompt.kind === PromptKind.Select && selectedValues.size === 0}>
        {prompt.kind === PromptKind.Confirm ? "확인" : "제출"}
      </button>
    </svelte:fragment>
  </Popup>
{/if}
