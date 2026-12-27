<script lang="ts">
  // B195. Editing this preference never submits the active document.
  import { Timer } from "lucide-svelte";
  import Popup from "../component/Popup.svelte";
  import { autoSaveSeconds, defaultSeconds, syncAutoSave } from "./autoSave";

  export let manualSave: boolean;
  export let close: () => void;

  let seconds = $autoSaveSeconds;
  let busy = false;
  let error = "";
  $: valid = Number.isInteger(seconds) && seconds >= 1 && seconds <= 3600;

  async function apply() {
    if (busy || !valid) return;
    busy = true;
    error = "";
    try {
      await syncAutoSave(seconds);
      close();
    } catch {
      error = "이 PC의 INN 설정 파일에 저장하지 못했습니다. 기존 간격을 유지합니다.";
    } finally {
      busy = false;
    }
  }
</script>

<Popup title="자동저장 간격" width="360px" closePopup={close} {busy}>
  <Timer slot="leading" size={16} aria-hidden="true"/>
  <form id="autosave-settings" on:submit|preventDefault={apply}>
    <div class="row">
      <label for="autosave-seconds">저장 간격</label>
      <input id="autosave-seconds" data-initial-focus type="number" required min="1" max="3600" step="1"
        bind:value={seconds} disabled={busy} aria-describedby="autosave-hint" aria-invalid={!valid}
        on:focus={e => e.currentTarget.select()} on:input={() => error = ""} />
      <span>초</span>
      <button type="button" disabled={busy || seconds === defaultSeconds}
        on:click={() => { seconds = defaultSeconds; error = ""; }}>기본값 {defaultSeconds}초</button>
    </div>
    <p id="autosave-hint">편집 중인 글이 바뀌었을 때만 저장합니다.<br />이 PC의 모든 연결에 같은 간격을 적용합니다.</p>
    {#if manualSave}<p>현재 폴더 설정 파일은 수동으로만 저장합니다.</p>{/if}
    {#if !valid}<p role="alert">1부터 3600까지의 정수를 입력하세요.</p>
    {:else if error}<p role="alert">{error}</p>{/if}
  </form>
  <svelte:fragment slot="actions">
    <button type="button" disabled={busy} on:click={close}>취소</button>
    <button class="btn-primary" type="submit" form="autosave-settings" disabled={busy || !valid}>적용</button>
  </svelte:fragment>
</Popup>

<style>
  .row { display:flex; align-items:center; gap:8px; flex-wrap:wrap; }
  label { font-weight:550; }
  input { width:78px; padding:4px 6px; font:inherit; font-variant-numeric:tabular-nums; }
  .row button { margin-left:auto; padding:4px 9px; font-size:12px; }
  .row button:disabled { opacity:.55; }
  p { margin:10px 0 0; font-size:12px; color:var(--muted-fg); }
  p[role=alert] { color:var(--error-color); }
</style>
