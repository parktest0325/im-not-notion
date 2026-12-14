<script lang="ts">
  import ConfirmModal from "../component/ConfirmModal.svelte";
  import PluginResultPopup from "./PluginResultPopup.svelte";
  import { session } from "../workspace/session";
  import { addToast } from "../stores";
  import { onDestroy } from "svelte";

  const { tools } = session();
  import { describe } from "../workspace/api";
  export let engine: string;
  export let show: boolean;
  export let closeReboot: () => void;

  let showError = false;
  let errorBody = "";

  // B54, B70. A delayed status check belongs to its original site.
  let disposed = false;
  let timer: number | undefined;
  let restarting = false;
  onDestroy(() => {
    disposed = true;
    window.clearTimeout(timer);
  });

  async function checkServer() {
    try {
      await tools.checkServer();
      if (!disposed) addToast(engine + " 서버가 실행 중입니다.", "success");
    } catch (error) {
      if (disposed) return;
      errorBody = describe(error);
      showError = true;
      addToast(engine + " 서버 상태를 확인하지 못했습니다.");
    } finally {
      timer = undefined;
      restarting = false;
    }
  }

  $: if (show && restarting && timer !== undefined) closeReboot();

  async function handleReboot() {
    if (restarting) return;
    restarting = true;
    try {
      await tools.restart();
      if (disposed) return;
      addToast(engine + " 시작을 확인하고 있습니다.", "info");
      closeReboot();
      timer = window.setTimeout(checkServer, 3000);
    } catch (error) {
      if (disposed) return;
      restarting = false;
      errorBody = describe(error);
      showError = true;
      closeReboot();
    }
  }
</script>

{#if show}
  <ConfirmModal title={engine + " 재시작"} message={engine + " 서버를 다시 시작할까요? 사이트 접속이 잠시 끊길 수 있습니다."}
    danger confirmLabel="재시작" busy={restarting} on:confirm={handleReboot} on:cancel={closeReboot} />
{/if}

<PluginResultPopup
  show={showError}
  title={engine + " 재시작 실패"}
  body={errorBody}
  pages={[]}
  onClose={() => { showError = false; }}
/>
