<script lang="ts">
  import ConfirmModal from "../component/ConfirmModal.svelte";
  import PluginResultPopup from "./PluginResultPopup.svelte";
  import { session } from "../workspace/session";
  import { addToast } from "../stores";
  import { onDestroy } from "svelte";

  const { tools } = session();
  export let show: boolean;
  export let closeReboot: () => void;

  let showError = false;
  let errorBody = "";

  // B54. A delayed status check belongs to the workspace that restarted Hugo.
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
      if (!disposed) addToast("Hugo가 실행 중입니다.", "success");
    } catch (error) {
      if (disposed) return;
      errorBody = String(error);
      showError = true;
      addToast("Hugo를 시작하지 못했습니다.");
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
      addToast("Hugo를 시작하는 중입니다.", "success");
      closeReboot();
      timer = window.setTimeout(checkServer, 3000);
    } catch (error) {
      if (disposed) return;
      restarting = false;
      console.error("Failed to reboot the server:", error);
      addToast("Hugo를 다시 시작하지 못했습니다.");
      closeReboot();
    }
  }
</script>

{#if show}
  <ConfirmModal title="Hugo 재시작" message="Hugo 서버를 다시 시작할까요? 사이트 접속이 잠시 끊길 수 있습니다."
    danger confirmLabel="재시작" busy={restarting} on:confirm={handleReboot} on:cancel={closeReboot} />
{/if}

<PluginResultPopup
  show={showError}
  title="Hugo 시작 실패"
  body={errorBody}
  pages={[]}
  onClose={() => { showError = false; }}
/>
