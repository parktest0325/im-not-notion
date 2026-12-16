<script lang="ts">
  // B75. A display correction belongs only to this INN connection and device.
  import { ChevronDown, LocateFixed, X } from "lucide-svelte";
  import type { VisitReport } from "../types/generated";
  import { session } from "../workspace/session";
  import { validCoordinates, type Coordinates } from "./mapGeometry";

  export let report: VisitReport;
  export let correction: Coordinates | undefined;
  const { site } = session();
  const key = "inn-map-destination:" + (site.server_id || site.id);
  let editing = false;
  let latitude: number | undefined;
  let longitude: number | undefined;
  let error = "";
  try {
    const saved = JSON.parse(localStorage.getItem(key) || "null");
    if (validCoordinates(saved)) correction = saved;
  } catch { /* A corrupt or unavailable preference must not prevent automatic mode. */ }

  $: automatic = report.destination;
  $: source = correction ? "직접 지정" : automatic ? "서버 IP" + (automatic.city && automatic.city !== "미확인" ? " · " + automatic.city : "") : "서버 위치 미확인";

  function toggle() {
    const point = correction ?? automatic;
    latitude = point?.latitude;
    longitude = point?.longitude;
    error = "";
    editing = !editing;
  }
  function dismiss(e: KeyboardEvent) {
    if (e.key === "Escape") editing = false;
  }
  function save(reset: boolean) {
    const point = latitude == null || longitude == null ? undefined : { latitude, longitude };
    if (!reset && !validCoordinates(point)) {
      error = "위도는 −90~90, 경도는 −180~180 사이의 숫자로 입력하세요.";
      return;
    }
    try {
      if (reset) localStorage.removeItem(key);
      else localStorage.setItem(key, JSON.stringify(point));
      correction = reset ? undefined : point;
      editing = false;
    } catch {
      error = "이 기기에 도착 위치를 저장하지 못했습니다.";
    }
  }
</script>

<div class="bar">
  <button class="destination" aria-label="도착 위치 설정" aria-expanded={editing} on:click={toggle}>
    <LocateFixed size={14} />도착 위치 <strong>{source}</strong><ChevronDown size={13}/>
  </button>
  <slot/>
</div>
{#if editing}
  <form aria-label="서버 위치 보정" novalidate on:submit|preventDefault={() => save(false)}>
    <div class="heading">
      <b>서버 위치 직접 지정</b>
      <button type="button" class="editor-icon" aria-label="위치 설정 닫기" on:click={toggle}><X size={14}/></button>
    </div>
    <p>
      {#if automatic}서버 외부 IP로 추정한 위치가 실제 위치와 다르면 좌표를 보정하세요.
      {:else if !report.geo || !report.map_auto || !report.details || !report.tracking}
        서버 IP로 추정하려면 innk에서 방문 상세 수집과 <code>geoip_db</code>, <code>visit_map_auto = true</code>를 켜세요.
      {:else}서버 외부 IP의 위치를 확인할 수 없습니다. 통계를 새로고침하거나 좌표를 지정하세요.{/if}
      입력한 좌표는 이 기기의 현재 연결에만 저장됩니다.
    </p>
    <div class="fields">
      <label>위도<input type="number" on:keydown={dismiss} step="any" min="-90" max="90" placeholder="−90 ~ 90" bind:value={latitude} required/></label>
      <label>경도<input type="number" on:keydown={dismiss} step="any" min="-180" max="180" placeholder="−180 ~ 180" bind:value={longitude} required/></label>
      <div class="actions">
        {#if correction}<button type="button" on:click={() => save(true)}>서버 IP로 복원</button>{/if}
        <button type="submit">적용</button>
      </div>
    </div>
    {#if error}<p role="alert">{error}</p>{/if}
  </form>
{/if}

<style>
  .bar,.heading,.fields,.actions,.destination { display:flex; align-items:center; gap:6px; }
  .bar,.heading { justify-content:space-between; }
  .bar { padding:4px 8px; font-size:11px; color:var(--muted-fg); border-top:1px solid var(--border-color); flex-wrap:wrap; }
  .destination { padding:4px; color:inherit; font:inherit; border:0; border-radius:3px; background:none; flex-wrap:wrap; }
  strong { font-weight:500; color:var(--reverse-primary-color); overflow-wrap:anywhere; }
  .destination:hover,.actions button:hover { background:var(--button-hover-bg-color); }
  .destination :global(svg:first-child) { color:var(--arrival); }
  .destination[aria-expanded=true] :global(svg:last-child) { transform:rotate(180deg); }
  form { padding:8px 12px 12px; font-size:12px; border-top:1px solid var(--border-color); background:var(--secondary-color); }
  p { color:var(--muted-fg); margin:4px 0 10px; font-size:11px; }
  [role=alert] { color:var(--error-color); margin:8px 0 0; }
  .fields { flex-wrap:wrap; align-items:end; }
  label { flex:1 1 100px; color:var(--muted-fg); min-width:0; }
  input,.actions button { background:var(--input-bg-color); color:var(--reverse-primary-color); border:1px solid var(--input-border); font:inherit; padding:4px 7px; border-radius:3px; }
  input { display:block; width:100%; box-sizing:border-box; margin-top:3px; }
  .actions { margin-left:auto; flex-wrap:wrap; }
  .actions button[type=submit] { padding-inline:16px; background:#006ab1; color:white; border-color:transparent; }
  .actions button[type=submit]:hover { background:#007acc; }
</style>
