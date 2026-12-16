<script lang="ts">
  // B79. One lock per article. Only a new individual password needs an input form.
  import { Lock, LockOpen, LockKeyhole, CircleAlert } from "lucide-svelte";
  import { addToast } from "../stores";
  import { session } from "../workspace/session";
  import { describe } from "../workspace/api";
  import { header, protection, setProtection, type ProtectionChange } from "../workspace/frontmatter";
  import type { WorkspaceDocument } from "../types/generated";
  import Popup from "../component/Popup.svelte";
  import ConfirmModal from "../component/ConfirmModal.svelte";

  export let doc: WorkspaceDocument;
  export let saveMetadata: (change: (text: string) => string) => Promise<boolean>;

  const { site, tree, api, current, busy } = session();
  let dialog: "set" | "remove" | null = null;
  let password = "";
  let confirmation = "";
  let error = "";
  let hashing = false;
  $: mode = protection(header(doc.text));
  $: locked = mode === "shared" || mode === "individual";
  $: label = mode === null ? "보호 설정 확인" : locked ? "비밀번호 보호 해제" : "비밀번호 보호";
  $: hint = mode === null ? "원문의 보호 설정을 확인하세요."
    : mode === "individual" ? "개별 비밀번호 사용 중"
    : mode === "shared" ? "공통 비밀번호 사용 중"
    : site.shared_password ? "공통 비밀번호 사용" : "개별 비밀번호 설정";

  function close() {
    dialog = null;
    password = confirmation = error = "";
  }

  export function editIndividual() {
    if (!mode) addToast("원문에서 비밀번호 보호 설정을 확인하세요.");
    else if (tree.canChange()) dialog = "set";
  }

  function toggle() {
    if (!mode || !tree.canChange()) return;
    if (mode === "individual") dialog = "remove";
    else if (mode === "open" && !site.shared_password) dialog = "set";
    else void save(mode === "open" ? "shared" : "open");
  }

  async function save(next: ProtectionChange) {
    try {
      if ($current !== doc || !await saveMetadata(text => setProtection(text, next))) {
        close();
        return;
      }
      close();
      addToast(next === "open" ? "비밀번호 보호를 해제했습니다." : "비밀번호 보호를 설정했습니다.", "success");
    } catch (e) {
      close();
      addToast(describe(e));
    }
  }

  async function submit() {
    if (hashing || $busy || dialog !== "set") return;
    if (!password) { error = "비밀번호를 입력하세요."; return; }
    if (password !== confirmation) { error = "비밀번호가 일치하지 않습니다."; return; }
    const original = doc;
    hashing = true;
    error = "";
    try {
      const request = api.hashPostPassword(password);
      password = confirmation = "";
      const hash = await request;
      if ($current !== original) { close(); return; }
      await save({ hash });
    } catch (e) {
      error = describe(e);
    } finally {
      hashing = false;
    }
  }
</script>

<button class="editor-icon" aria-label={label} data-hint={hint} aria-describedby="post-lock-hint" aria-pressed={locked}
  disabled={$busy || hashing || mode === null} on:click={toggle}>
  {#if mode === null}<CircleAlert size={16}/>
  {:else if mode === "individual"}<LockKeyhole size={16}/>
  {:else if locked}<Lock size={16}/>
  {:else}<LockOpen size={16}/>{/if}
</button>
<span hidden id="post-lock-hint">{hint}</span>

{#if dialog === "set"}
  <Popup title={mode === "individual" ? "개별 비밀번호 변경" : "개별 비밀번호 설정"}
    width="388px" closePopup={close} busy={hashing || $busy}>
    <LockKeyhole slot="leading" size={16} />
    <form id="inn-post-password" on:submit|preventDefault={submit}>
      <p class="path" dir="auto">{doc.path}</p>
      <label>개별 비밀번호
        <input type="password" autocomplete="new-password" bind:value={password}
          data-initial-focus disabled={hashing || $busy} />
      </label>
      <label>비밀번호 확인
        <input type="password" autocomplete="new-password" bind:value={confirmation}
          disabled={hashing || $busy} />
      </label>
      <p>저장하면 이 글은 입력한 비밀번호로만 열립니다. 공개 범위는 유지됩니다.</p>
      {#if error}<p role="alert">{error}</p>{/if}
    </form>
    <svelte:fragment slot="actions">
      <button type="button" disabled={hashing || $busy} on:click={close}>취소</button>
      <button class="btn-primary" type="submit" form="inn-post-password" disabled={hashing || $busy}>
        {hashing || $busy ? "저장 중…" : "저장"}
      </button>
    </svelte:fragment>
  </Popup>
{:else if dialog === "remove"}
  <ConfirmModal title="개별 비밀번호 보호 해제" target={doc.path} busy={$busy} danger
    message="개별 비밀번호를 삭제할까요? 숨긴 글도 주소를 알면 비밀번호 없이 읽을 수 있습니다. 초안은 공개되지 않습니다."
    confirmLabel="보호 해제" on:cancel={close} on:confirm={() => save("open")} />
{/if}

<style>
  form, label { display:flex; flex-direction:column; }
  form { gap:12px; }
  label { gap:4px; }
  input { padding:5px 8px; width:100%; background:var(--input-bg-color); }
  p { font-size:12px; color:var(--muted-fg); }
  .path { font-family:var(--font-mono); }
  [role=alert] { color:var(--error-color); }
</style>
