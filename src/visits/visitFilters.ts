// B160. The context menu and the normal click use the same value as the report.
import { activities, clients, scopes, sources } from "../activity/filters";
import { VisitField as Field, type VisitExclusion, type VisitQuery } from "../types/generated";
import { placeName, sourceName } from "./places";

type Filter = Partial<VisitQuery>;
export type MenuTarget = {
  button: HTMLButtonElement;
  filter: Filter;
  item: VisitExclusion;
  x: number;
  y: number;
};

export function describeFilter({field, value, region, city}: VisitExclusion) {
  switch (field) {
    case Field.Ip: return "IP · " + value;
    case Field.Path:
      try { return "페이지 · " + decodeURI(value); } catch { return "페이지 · " + value; }
    case Field.Country: return "지역 · " + placeName({country:value, region, city});
    case Field.Referrer: return "유입 · " + sourceName(value);
    case Field.Source: return "유입 · " + (sources[value as keyof typeof sources] || value);
    case Field.Client: return "접속 유형 · " + (clients[value as keyof typeof clients] || value);
    case Field.ClientName: return "프로그램 · " + value;
    case Field.Activity: return "활동 · " + (activities[value as keyof typeof activities] || value);
    case Field.Scope: return "글 범위 · " + (scopes[value as keyof typeof scopes] || value);
  }
}

export function filterItem(filter: Filter): VisitExclusion | undefined {
  for (const field of Object.values(Field)) {
    const value = filter[field];
    if (value == null) continue;
    if (field === Field.Country) return {field, value, region:filter.region, city:filter.city};
    return {field, value};
  }
}

// Manual searches can spell the same address differently from the stored row.
// Compare IPv4 as mapped IPv6 here. Rust validates the original input.
function addressKey(value: string) {
  const literal = value.includes(":") ? value : "::ffff:" + value;
  try { return new URL("http://[" + literal + "]/").hostname; } catch { return value; }
}

function sameValue(filter: Filter, {field, value, region, city}: VisitExclusion) {
  const active = filter[field];
  if (active == null) return false;
  if (field === Field.Ip) return addressKey(active) === addressKey(value);
  if (field === Field.Country) {
    return active === value && filter.city === city && (filter.region || "") === (region || "");
  }
  if (field === Field.Referrer && value.includes("://") && active.includes("://")) {
    return sourceName(active) === sourceName(value);
  }
  return active === value;
}

// Excluding a selected value switches its direction. Retain the other conditions.
export function excludeValue(query: VisitQuery, item: VisitExclusion): Filter {
  const patch: Filter = {};
  if (sameValue(query, item)) {
    patch[item.field] = undefined;
    if (item.field === Field.Country) patch.region = patch.city = undefined;
  }
  if (item.field === Field.Client && item.value === "bot") patch.client_name = undefined;
  if (item.field === Field.Referrer && query.source === item.value) patch.source = undefined;
  const excluded = query.exclude || [];
  const candidate = {[item.field]:item.value, region:item.region, city:item.city};
  if (!excluded.some(other => sameValue(candidate, other))) {
    patch.exclude = [...excluded, item];
  }
  return patch;
}

// Changing unrelated controls must not clear the user's exclusions.
export function changeFilters(current: VisitQuery, patch: Filter): VisitQuery {
  const next = { ...current, ...patch, page: 0 };
  if (next.exclude?.length) {
    next.exclude = next.exclude.filter(item => !sameValue(patch, item) &&
      !(item.field === Field.Referrer && item.value === patch.source));
  }
  if (!next.exclude?.length) delete next.exclude;
  return next;
}

export function filterAction(select: (value: Filter) => void, open: (target: MenuTarget) => void) {
  return (button: HTMLButtonElement, filter: Filter) => {
    function show(event: MouseEvent | KeyboardEvent) {
      const item = filterItem(filter);
      if (button.disabled || !item) return;
      event.preventDefault();
      event.stopPropagation();
      const rect = button.getBoundingClientRect();
      const point = event instanceof MouseEvent && (event.clientX || event.clientY)
        ? {x:event.clientX, y:event.clientY} : {x:rect.left, y:rect.bottom};
      open({button, filter, item, ...point});
    }
    function key(event: KeyboardEvent) {
      if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) show(event);
    }
    function click() { select(filter); }
    button.setAttribute("aria-haspopup", "menu");
    button.setAttribute("aria-keyshortcuts", "Shift+F10");
    button.addEventListener("click", click);
    button.addEventListener("contextmenu", show);
    button.addEventListener("keydown", key);
    return {
      update(next: Filter) { filter = next; },
      destroy() {
        button.removeEventListener("click", click);
        button.removeEventListener("contextmenu", show);
        button.removeEventListener("keydown", key);
      },
    };
  };
}
