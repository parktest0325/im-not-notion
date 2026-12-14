<script lang="ts">
  import { createEventDispatcher } from "svelte";
  import Popup from "../component/Popup.svelte";
  import type { ConflictItem, ConflictPolicy } from "../types/explorer";

  export let conflicts: ConflictItem[];

  const dispatch = createEventDispatcher<{
    resolve: { policy: ConflictPolicy };
    cancel: void;
  }>();

  function pick(policy: ConflictPolicy) {
    dispatch("resolve", { policy });
  }

  function cancel() {
    dispatch("cancel");
  }

  function fmtSize(bytes: number, isDir: boolean): string {
    if (isDir) return "폴더";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }
</script>

<Popup title={`이름이 같은 항목 ${conflicts.length}개`} closePopup={cancel}>
  <p>저장할 위치에 같은 이름의 파일이나 폴더가 있습니다.</p>
  <div class="overflow-auto max-h-60">
      <table class="w-full text-xs">
        <tbody>
          {#each conflicts as c}
            <tr class="border-b modal-divider last:border-0">
              <td class="py-1 truncate">
                {c.name}
              </td>
              <td class="py-1 text-right text-muted-2">{fmtSize(c.size, c.is_dir)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

  <svelte:fragment slot="actions">
    <button class="btn-danger-solid" on:click={() => pick("overwrite")}>모두 덮어쓰기</button>
    <button on:click={() => pick("skip")}>모두 건너뛰기</button>
    <button data-initial-focus on:click={cancel}>취소</button>
    <button class="btn-primary" on:click={() => pick("rename")}>이름 변경</button>
  </svelte:fragment>
</Popup>
