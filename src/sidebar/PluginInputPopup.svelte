<script lang="ts">
  import Popup from "../component/Popup.svelte";
  import { addToast } from "../stores";
  import { session } from "../workspace/session";
  import { dispatchPluginActions } from "../pluginActions";
  import type { PluginManifest, InputField, PluginResult } from "../types/setting";

  const { tree: { refreshList }, tools: { plugins } } = session();
  export let show: boolean;
  export let plugin: PluginManifest | null = null;
  export let inputFields: InputField[] = [];
  export let actionId: string | undefined;
  export let actionLabel: string | undefined;
  export let allowPrepare = false;
  export let source = "";
  let prepareOnPc = false;
  let failure = "";
  export let onClose: () => void;
  export let onShowResult: (title: string, body: string, pages?: any[]) => void = () => {};
  export let onDownloadFiles: (items: any[]) => void = () => {};
  // Called when run_plugin settles (success or error). PluginPanel uses it
  // to clear lingering progress/prompt state so the modal disappears.
  export let onComplete: () => void = () => {};

  let values: Record<string, string | boolean> = {};
  let isExecuting = false;

  // 기본값 초기화는 팝업이 "열릴 때 한 번"만. 조건 없이 반응형으로 돌리면
  // values 변경(=타이핑) 때마다 블록이 다시 돌아 입력값이 지워진다.
  let initKey = "";
  $: if (show) {
    const key = `${plugin?.name ?? ""}|${actionId ?? ""}|${inputFields.map((f) => f.name).join(",")}`;
    if (key !== initKey) {
      initKey = key;
      prepareOnPc = false;
      failure = "";
      const next: Record<string, string | boolean> = {};
      for (const field of inputFields) {
        next[field.name] =
          field.type === "boolean" ? field.default === "true" : (field.default ?? "");
      }
      values = next;
    }
  } else if (initKey) {
    initKey = ""; // 닫히면 다음에 열 때 다시 초기화
  }

  async function executePlugin() {
    if (!plugin || isExecuting) return;
    isExecuting = true;
    failure = "";
    try {
      // values는 각 input의 on:input/on:change 핸들러가 최신으로 유지한다.
      // (getElementById로 DOM을 다시 읽으면 전역 id 충돌 시 엉뚱한 값을 읽는다)
      const formData: Record<string, string | boolean> = { trigger: "manual", ...values };
      const inputJson = JSON.stringify({ ...formData, action_id: actionId,
        prepare_on_pc: allowPrepare && prepareOnPc });
      const result: PluginResult = await plugins.run(plugin.name, inputJson);

      if (result.success) {
        addToast(result.message ?? "플러그인을 실행했습니다.", "success");
      } else {
        if (actionId) {
          failure = result.error ?? "플러그인 실행에 실패했습니다.";
          return;
        }
        addToast(result.error ?? "플러그인 실행에 실패했습니다.");
      }

      dispatchPluginActions(result.actions, {
        refreshList,
        onShowResult,
        onDownloadFiles,
      });

      onClose();
    } catch (error) {
      console.error("Plugin execution failed:", error);
      if (actionId) failure = "플러그인 실행 실패 · " + error;
      else addToast("플러그인 실행 실패 · " + error);
    } finally {
      isExecuting = false;
      onComplete();
    }
  }
</script>

{#if show && plugin}
  <Popup title={actionId ? actionLabel ?? plugin.name : plugin.name} closePopup={onClose} busy={isExecuting}>
    <p class="text-muted-2">{plugin.description}</p>
    <div class="space-y-3">
      {#if allowPrepare}
        <div class="prepare">
          <label class="flex items-center gap-2">
            <input type="checkbox" bind:checked={prepareOnPc} disabled={isExecuting || !source}/>
            이 PC에서 수집
          </label>
          {#if !source}
            <p>PC에서 실행하려면 신뢰하는 플러그인 원본 폴더를 먼저 선택하세요.</p>
          {:else if prepareOnPc}
            <p>이 PC의 원본 플러그인을 실행하고 수집 결과를 서버로 보냅니다.</p>
            <code>{source}/{plugin.name}</code>
          {:else}
            <p>서버에서 실행합니다. 서버의 외부 접속이 제한되면 이 PC를 선택하세요.</p>
          {/if}
        </div>
      {/if}
      {#each inputFields as field}
        <div>
          {#if field.type === "boolean"}
            <label class="flex items-center gap-2 cursor-pointer" for={field.name}>
              <input
                id={field.name} data-initial-focus disabled={isExecuting}
                type="checkbox"
                checked={values[field.name] === true}
                on:change={(event) => (values[field.name] = event.currentTarget.checked)}
              />
              {field.label}
            </label>
          {:else}
            <label class="block mb-1" for={field.name}>{field.label}</label>
            <input
              id={field.name} data-initial-focus disabled={isExecuting}
              type={field.type === "password" ? "password" : "text"}
              class="w-full px-2 py-1"
              value={values[field.name]}
              on:input={(e) => { values[field.name] = e.currentTarget.value; }}
              placeholder={field.default ?? ""}
            />
          {/if}
        </div>
      {/each}
      {#if failure}<p role="alert" class="failure">{failure}</p>{/if}
    </div>

    <svelte:fragment slot="actions">
      <button on:click={onClose} disabled={isExecuting}>취소</button>
      <button class="btn-primary" on:click={executePlugin} disabled={isExecuting}>
        {isExecuting ? "실행 중…" : "실행"}
      </button>
    </svelte:fragment>
  </Popup>
{/if}

<style>
  .prepare { padding:8px 10px; background:var(--accent-tint); margin-top:10px; }
  .prepare p, .prepare code { font-size:12px; overflow-wrap:anywhere; }
  .failure { color:var(--error-color); white-space:pre-wrap; overflow-wrap:anywhere; }
</style>
