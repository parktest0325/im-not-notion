<script lang="ts">
  // B69/B80/B83. A normal click advances one step. Direct choices save just the final state.
  import { Eye, EyeOff, FilePenLine, CircleAlert } from "lucide-svelte";
  import { addToast } from "../stores";
  import { session } from "../workspace/session";
  import { describe } from "../workspace/api";
  import { publication, togglePublication, type Publication } from "../workspace/frontmatter";
  import type { WorkspaceDocument } from "../types/generated";
  import PostAction from "./PostAction.svelte";

  export let doc: WorkspaceDocument;
  export let saveMetadata: (change: (text: string) => string) => Promise<boolean>;
  const { tree, busy, current } = session();
  const choices = [
    { key: "public", label: "공개", icon: Eye, hint: "목록·검색·RSS에 표시" },
    { key: "private", label: "숨김", icon: EyeOff, hint: "주소를 아는 사람만 접근" },
    { key: "draft", label: "초안", icon: FilePenLine, hint: "주소로도 접근 불가" },
  ] as const;
  $: state = publication(doc.text);
  $: index = choices.findIndex(item => item.key === state);
  $: selected = choices[index];
  $: next = choices[(index + 1) % choices.length];

  async function choose(target: Publication) {
    if (!state || state === target || $current !== doc || !tree.canChange()) return;
    try {
      if (await saveMetadata(text => togglePublication(text, target))) {
        const label = choices.find(item => item.key === target)?.label;
        addToast(`공개 범위를 ‘${label}’ 상태로 변경했습니다.`, "success");
      }
    } catch (error) { addToast(describe(error)); }
  }
</script>

<PostAction id="visibility-options" menuLabel="공개 범위 선택" {choices} selected={state}
  label={selected ? "공개 범위 · " + selected.label : "공개 범위 확인"}
  hint={selected ? `클릭하면 ${next.label} · 우클릭으로 선택` : "원문의 공개 범위를 확인하세요."}
  disabled={$busy || !selected} limited={state === "private" || state === "draft"}
  primary={() => choose(next.key)} {choose}>
  <svelte:component this={selected?.icon ?? CircleAlert} size={16}/>
</PostAction>
