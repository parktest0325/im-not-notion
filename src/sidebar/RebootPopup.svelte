<script lang="ts">
  import Popup from "../component/Popup.svelte";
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
      if (!disposed) addToast("Server is running.", "success");
    } catch (error) {
      if (disposed) return;
      errorBody = String(error);
      showError = true;
      addToast("Server failed to start.");
    } finally {
      restarting = false;
    }
  }

  async function handleReboot() {
    if (restarting) return;
    restarting = true;
    try {
      await tools.restart();
      if (disposed) return;
      addToast("Server starting...", "success");
      closeReboot();
      timer = window.setTimeout(checkServer, 3000);
    } catch (error) {
      if (disposed) return;
      restarting = false;
      console.error("Failed to reboot the server:", error);
      addToast("Failed to reboot server.");
      closeReboot();
    }
  }
</script>

<Popup {show} closePopup={closeReboot}>
  <h2 class="font-bold text-lg mb-4">Reboot Server</h2>
  <p>Are you sure you want to reboot the server?</p>
  <div class="flex justify-end space-x-2 mt-4">
    <button
      class="btn-danger font-bold py-2 px-4 rounded"
      disabled={restarting}
      on:click={handleReboot}>Yes</button>
    <button
      class="btn-cancel font-bold py-2 px-4 rounded"
      on:click={closeReboot}>No</button>
  </div>
</Popup>

<PluginResultPopup
  show={showError}
  title="Server Boot Failed"
  body={errorBody}
  pages={[]}
  onClose={() => { showError = false; }}
/>

<style>
  .btn-danger { background-color: var(--btn-danger-bg); color: var(--btn-danger-text); }
  .btn-danger:hover { background-color: var(--btn-danger-hover-bg); }
  .btn-cancel { background-color: var(--btn-cancel-bg); color: var(--btn-cancel-text); }
  .btn-cancel:hover { background-color: var(--btn-cancel-hover-bg); }
</style>
