<script lang="ts">
  // B150. Keep attribution with the packaged layer, even without a network connection.
  import { Info, X } from "lucide-svelte";
  import { open } from "@tauri-apps/plugin-shell";
  import { KR_VERSION, type Level } from "./korea";
  import notice from "./korea/NOTICE.txt?raw";

  export let level: Level;
  let expanded = false;
  let trigger: HTMLButtonElement;
  const dataset = "https://github.com/vuski/admdongkor";
  const edition = "078ef4ac13b8bfeb215d2eabace49f4fdea71d5e";
  const source = dataset + "/tree/" + edition + "/ver20261001";
  const license = dataset + "/blob/" + edition + "/LICENSE-DATA";
  const sgis = "https://sgis.kostat.go.kr";
  const kogl = "https://www.kogl.or.kr/info/licenseType1.do";
  const cc = "https://creativecommons.org/licenses/by/4.0/";
  function close() {
    expanded = false;
    trigger.focus({preventScroll:true});
  }
</script>

<svelte:window on:keydown={e => { if (expanded && e.key === "Escape") close(); }}/>
<button class="attribution" bind:this={trigger} aria-label="한국 지도 출처와 이용 조건"
  aria-expanded={expanded} on:click={() => expanded = !expanded}>
  <span data-testid="kr-level">{level}</span> · SGIS / vuski <Info size={12}/>
</button>
{#if expanded}
  <div class="kr-credits" role="region" aria-label="한국 지도 출처">
    <div class="top">
      <strong>한국 행정구역 · {KR_VERSION}</strong>
      <button class="editor-icon" type="button" aria-label="지도 출처 닫기" on:click={close}><X size={14}/></button>
    </div>
    <p>{notice.trim()}</p>
    <p>INN은 공유 경계를 단순화하고 구역을 합쳐 지명 위치를 계산했습니다. IP로 추정한 지점과 실제 접속지는 다를 수 있습니다.</p>
    <p>자료의 정확성과 완전성을 보증하지 않으며, 가공 중 생긴 오류에 대해 SGIS는 책임지지 않습니다.</p>
    <div class="sources">
      <a href={sgis} on:click|preventDefault={() => open(sgis)}>SGIS</a>
      <a href={kogl} on:click|preventDefault={() => open(kogl)}>공공누리 제1유형</a>
      <a href={source} on:click|preventDefault={() => open(source)}>원본</a>
      <a href={license} on:click|preventDefault={() => open(license)}>경계 데이터 이용 조건</a>
      <a href={cc} on:click|preventDefault={() => open(cc)}>CC BY 4.0</a>
    </div>
  </div>
{/if}

<style>
  .attribution {
    position:absolute; bottom:2px; left:4px; padding:1px 4px; display:flex; align-items:center;
    gap:4px; font:10px/15px var(--font-ui); color:var(--muted-fg); border:0;
    background:var(--ocean); border-radius:3px;
  }
  .attribution span { color:var(--reverse-primary-color); }
  .attribution:hover, .attribution:focus-visible { color:var(--accent-strong); }
  .kr-credits {
    position:absolute; bottom:24px; left:6px; z-index:2; max-height:calc(100% - 32px);
    width:min(350px, calc(100% - 12px)); overflow:auto; box-sizing:border-box;
    background:var(--primary-color); border:1px solid var(--border-color); border-radius:5px;
    font-size:12px; padding:9px 12px 12px; line-height:1.5; overscroll-behavior:contain;
  }
  .top { display:flex; align-items:center; justify-content:space-between; }
  p { margin:6px 0 0; overflow-wrap:anywhere; }
  .sources { display:flex; flex-wrap:wrap; gap:2px 10px; margin-top:8px; }
  a { color:var(--accent-strong); text-decoration:underline; text-underline-offset:2px; }
  @container (max-width:450px) {
    .attribution { bottom:19px; }
    .kr-credits { bottom:40px; max-height:calc(100% - 48px); }
  }
</style>
