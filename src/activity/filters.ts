// B152/B154. These stable codes are shared by the report and innk's channel rules.
import type { VisitQuery } from "../types/generated";

export const activities = {
  any: "모든 활동", article: "글 관련 전체", read: "본문 열람 전체",
  protected_view: "보호 글 접근", protected_read: "보호 글 열람 전체",
  password_read: "비밀번호로 열람", shared_read: "공유 권한으로 열람",
  password_failed: "비밀번호 실패", private_read: "비공개 글 열람",
  public_read: "일반 글 열람", page_view: "홈·목록 등 페이지",
} as const;
export const scopes = {
  any: "모든 글·페이지", public: "공개 글", private: "비공개 글",
  protected: "보호 설정 글", unprotected: "보호 없는 글",
} as const;
export const sources = {
  any: "모든 유입", not_inn: "INN 제외", inn: "INN", internal: "사이트 내부",
  external: "외부 사이트", withheld: "외부 이동 · 주소 미전달",
  direct: "직접 실행 추정", missing: "출처 미상", invalid: "유효하지 않은 출처",
} as const;
export const clients = {
  any: "모든 접속", no_bots: "자동화 추정 제외", browser: "브라우저",
  bot: "자동화 추정", other: "기타", unknown: "미확인",
} as const;
export const concrete = ["protected_view", "password_read", "shared_read", "password_failed",
  "private_read", "public_read", "page_view"] as const;
export type Activity = typeof concrete[number];
export type Rule = {
  when: keyof typeof activities;
  scope: keyof typeof scopes;
  source: keyof typeof sources;
  client: keyof typeof clients;
  path: string;
};

export function rule(when: Rule["when"] = "any"): Rule {
  return {when, scope:"any", source:"any", client:"any", path:""};
}

export function matches(r: Rule, action: Activity) {
  const protectedPost = ["protected_view", "password_read", "shared_read", "password_failed"].includes(action);
  if (r.scope !== "any") {
    if (action === "page_view") return false;
    if (r.scope === "public" && action === "private_read") return false;
    if (r.scope === "private" && (action === "public_read" || action === "shared_read")) return false;
    if (r.scope === "protected" && !protectedPost) return false;
    if (r.scope === "unprotected" && protectedPost) return false;
  }
  switch (r.when) {
    case "any": return true;
    case "article": return action !== "page_view";
    case "read": return action.endsWith("_read");
    case "protected_read": return action === "password_read" || action === "shared_read";
    default: return r.when === action;
  }
}

export function ruleError(value: Rule) {
  if (!concrete.some(event => matches(value,event))) return "활동과 공개 범위를 동시에 만족하는 글이 없습니다.";
  if (value.path && (!/^\/(?!\/)/.test(value.path) || /[?#\\\x00-\x1f\x7f]/.test(value.path)
    || new TextEncoder().encode(value.path).length > 1024)) return "경로는 /로 시작하고 쿼리와 #을 제외해 주세요.";
  return "";
}

export function describeRule(value: Rule) {
  return [activities[value.when], value.scope !== "any" && scopes[value.scope],
    value.source !== "any" && sources[value.source], value.client !== "any" && clients[value.client],
    value.path && value.path + "…"].filter(Boolean).join(" · ");
}

export function toQuery(r: Rule): Partial<VisitQuery> {
  const active = (v: string) => v === "any" ? undefined : v;
  return {activity:active(r.when), scope:active(r.scope), source:active(r.source),
    client:active(r.client), prefix:r.path || undefined};
}

export function fromQuery(q: VisitQuery): Rule {
  return {
    when: (q.activity ?? "any") as Rule["when"],
    scope: (q.scope ?? "any") as Rule["scope"],
    source: (q.source ?? "any") as Rule["source"],
    client: (q.client ?? "any") as Rule["client"],
    path: q.prefix ?? "",
  };
}

export function hasRule(q: VisitQuery) {
  return !!(q.activity || q.scope || q.source || q.client || q.prefix);
}
