// B151. The server supplies sample values. Previewing a draft never calls any API.
import { activities, clients, concrete, matches, rule, ruleError, sources, type Rule } from "../activity/filters";
export const events = { protected_read:"보호 글 열람", private_read:"비공개 글 열람",
  protected_view:activities.protected_view, password_read:activities.password_read, shared_read:activities.shared_read,
  password_failed:activities.password_failed, public_read:activities.public_read, page_view:activities.page_view } as const;
export type ReadEvent = keyof typeof events;
export const fields = {
  event:"이벤트 이름", event_key:"이벤트 코드", access:"열람 방식", site:"사이트 주소",
  activity:"활동 코드", visibility:"공개 범위", source:"유입 분류", client:"접속 유형",
  time:"시각 (UTC)", post_id:"글 ID", title:"글 제목", ip:"접속 IP",
  location:"접속 지역", country:"국가", region:"시·도", city:"도시", message:"작성한 메시지",
} as const;
export type Variable = keyof typeof fields;
export const locationFields = ["location","country","region","city"] as const;
type OptionalField = "ip" | typeof locationFields[number];
export type Sample = Record<Exclude<Variable, "message" | OptionalField>,string> &
  Partial<Record<OptionalField,string>>;
export type ChannelKind = "telegram" | "webhook";
type Destination =
  | {kind:"telegram"; inherited:boolean}
  | {kind:"webhook"; use_bearer:boolean; body:string};
type Config = {
  name:string; enabled:boolean; events:ReadEvent[]; rules?:Rule[]; include_title:boolean; include_ip?:boolean; include_location?:boolean; message:string;
};
export type Channel = Config & {id:string; target:Destination};
export type Report = {
  revision:string;
  channels:Channel[];
  defaults:{body:string; message:string; limit:number; rule_limit?:number; supports_ip?:boolean; supports_location?:boolean;
    location_mode?:"off"|"local"|"aggregate"|"detailed"};
  samples:Record<ReadEvent, Sample>;
};
type Target =
  | {kind:"telegram"; bot_token:string; chat_id:string}
  | {kind:"webhook"; url:string; use_bearer:boolean; bearer:string; body:string};
export type Draft = Config & {id?:string; target:Target};
export type Action =
  | {kind:"list"}
  | {kind:"delete"; revision:string; id:string}
  | {kind:"save"; revision:string; channel:Draft}
  | {kind:"test"; revision:string; channel:Draft; event:ReadEvent};

export function draft(report:Report, source:Channel | ChannelKind):Draft {
  const saved=typeof source==="string" ? undefined : source;
  const kind=typeof source==="string" ? source : source.target.kind;
  const hook=saved?.target.kind==="webhook" ? saved.target : undefined;
  const legacy:ReadEvent[]=saved ? [...saved.events] : ["protected_read"];
  const rules=report.defaults.rule_limit
    ? (saved?.rules?.length ? saved.rules.map(r=>({...r})) : legacy.map(event => rule(event)))
    : undefined;
  return {
    id:saved?.id,
    name:saved?.name ?? (kind==="telegram" ? "Telegram" : "웹훅"),
    enabled:saved?.enabled ?? false,
    events:rules ? [] : legacy, rules,
    include_title:saved?.include_title ?? false,
    // B155. Older servers strictly reject unknown channel fields.
    include_ip:report.defaults.supports_ip ? saved?.include_ip ?? false : undefined,
    include_location:report.defaults.supports_location ? saved?.include_location ?? false : undefined,
    message:saved?.message ?? report.defaults.message,
    target:kind==="telegram" ? {kind,bot_token:"",chat_id:""} :
      {kind,url:"",bearer:"",use_bearer:hook?.use_bearer ?? false,body:hook?.body ?? report.defaults.body},
  };
}

// B152. Test delivery and the local preview both use the first matching rule.
export function examples(input:Draft):ReadEvent[] {
  if (!input.rules) return input.events;
  return concrete.filter(key=>input.rules!.some(r=>matches(r,key)));
}

export function example(input:Draft, report:Report, event:ReadEvent):Sample {
  const value = report.samples[event];
  if (!input.rules || event==="protected_read") return value;
  const match = input.rules.find(r=>matches(r,event));
  if (!match) return value;
  const source = match.source==="not_inn" || match.source==="any" ? "external" : match.source;
  const client = match.client==="no_bots" || match.client==="any" ? "browser" : match.client;
  return {...value, visibility:match.scope==="private" ? "비공개" : value.visibility,
    source:sources[source], client:clients[client]};
}

export function rulesError(list:Rule[]) {
  if (!list.length || list.length>8) return "규칙은 채널당 1~8개로 설정하세요.";
  const seen = new Set<string>();
  for (const [index,r] of list.entries()) {
    const issue = ruleError(r);
    if (issue) return "규칙 " + (index+1) + " · " + issue;
    const key=JSON.stringify([r.when,r.scope,r.source,r.client,r.path]);
    if (seen.has(key)) return "같은 조건이 반복됩니다. 중복 규칙을 삭제하세요.";
    seen.add(key);
  }
  return "";
}

export function preset(kind:string, defaults:Report["defaults"]) {
  if (kind==="discord") return JSON.stringify({content:"{{message}}",allowed_mentions:{parse:[]}},null,2);
  if (kind==="slack") return JSON.stringify({text:"{{message}}"},null,2);
  return defaults.body;
}

function render(text:string,values:Sample,message?:string) {
  let result="";
  for (;;) {
    const index=text.indexOf("{{");
    if (text.slice(0,index<0 ? text.length : index).includes("}}")) throw Error("메시지 변수의 중괄호를 확인하세요.");
    if (index<0) return result+text;
    const end=text.indexOf("}}",index+2);
    if (end<0) throw Error("닫히지 않은 메시지 변수가 있습니다.");
    const key=text.slice(index+2,end).trim();
    const value=key==="message" ? message :
      Object.hasOwn(values,key) ? values[key as keyof Sample] : undefined;
    if (value===undefined) throw Error("지원하지 않는 변수입니다. message는 웹훅 본문에만 쓸 수 있습니다.");
    result+=text.slice(0,index)+value;
    if (result.length>65536) throw Error("메시지 변수의 반복 횟수를 줄여 주세요.");
    text=text.slice(end+2);
  }
}

// B155. Match only placeholders in the original text and decoded JSON values.
const ipToken = /\{\{\s*ip\s*\}\}/;
const locationToken = /\{\{\s*(?:location|country|region|city)\s*\}\}/;
const messageToken = /\{\{\s*message\s*\}\}/;
function contains(value:unknown, token:RegExp, depth=0):boolean {
  if (depth>16) throw Error("웹훅 JSON은 16단계까지만 지원합니다.");
  if (typeof value==="string") return token.test(value);
  return !!value && typeof value==="object" &&
    Object.values(value).some(v => contains(v, token, depth+1));
}

export function preview(input:Draft,sample:Sample):{text:string; json?:string; error?:string} {
  let text="";
  try {
    const values={...sample, title:input.include_title ? sample.title : ""};
    if (!input.include_ip && Object.hasOwn(values,"ip")) values.ip="";
    if (!input.include_location) {
      for (const key of locationFields) if (Object.hasOwn(values,key)) values[key]="";
    }
    text=render(input.message,values).trim();
    const bytes=(value:string)=>new TextEncoder().encode(value).length;
    let body:unknown;
    if (input.target.kind==="webhook") {
      if (bytes(input.target.body)>16384) throw Error("웹훅 양식은 16 KiB 이하여야 합니다.");
      body=JSON.parse(input.target.body);
      if (!body || typeof body!=="object" || Array.isArray(body) || !Object.keys(body).length)
        throw Error("비어 있지 않은 JSON 객체를 입력하세요.");
    }
    for (const [value,token,label,name] of [
      [values.ip,ipToken,"IP","ip"], [values.location,locationToken,"지역","location"],
    ] as const) {
      if (!value || contains(body,token)) continue;
      if (body && !contains(body,messageToken))
        throw Error("접속 "+label+" 전송을 위해 웹훅 JSON 값에 {{"+name+"}} 또는 {{message}}를 넣으세요.");
      if (!token.test(input.message)) text+=(text ? "\n" : "")+label+" "+value;
    }
    if (!input.message.trim() || !text || Array.from(text).length>4096 || Array.from(input.message).length>4096)
      throw Error("메시지는 변수 치환 전후 모두 1~4,096자여야 합니다.");
    if (input.target.kind==="telegram") return {text};
    let budget=65536;
    function replace(value:unknown,depth=0):unknown {
      if (depth>16) throw Error("웹훅 JSON은 16단계까지만 지원합니다.");
      if (typeof value==="string") {
        const output=render(value,values,text);
        budget-=bytes(output);
        if (budget<0) throw Error("전송 본문이 64 KiB를 초과합니다.");
        return output;
      }
      if (Array.isArray(value)) return value.map(item=>replace(item,depth+1));
      if (!value || typeof value!=="object") return value;
      return Object.fromEntries(Object.entries(value).map(([key,val])=>{
        if (key.includes("{{")||key.includes("}}")) throw Error("변수는 JSON 값에만 쓸 수 있습니다.");
        return [key,replace(val,depth+1)];
      }));
    }
    const payload=replace(body);
    if (bytes(JSON.stringify(payload))>65536) throw Error("전송 본문이 64 KiB를 초과합니다.");
    return {text,json:JSON.stringify(payload,null,2)};
  } catch (e) {
    const error=e instanceof Error && !(e instanceof SyntaxError) ? e.message : "JSON 문법을 확인하세요.";
    return {text,error};
  }
}

export function validate(input:Draft,saved?:Channel) {
  if (!input.name.trim() || Array.from(input.name).length>60) return "채널 이름은 1~60자로 입력하세요.";
  if (input.rules) {
    const issue=rulesError(input.rules);
    if (issue) return issue;
  } else if (!input.events.length) return "알림을 받을 이벤트를 하나 이상 선택하세요.";
  const dest=input.target;
  if (dest.kind==="telegram") {
    const pair=saved?.target.kind==="telegram" && saved.target.inherited && !!(dest.bot_token || dest.chat_id);
    if ((!saved || pair || dest.bot_token) && !/^\d+:[a-zA-Z0-9_-]{20,128}$/.test(dest.bot_token))
      return "텔레그램 봇 토큰을 확인하세요.";
    if ((!saved || pair || dest.chat_id) && !/^-?[1-9]\d*$/.test(dest.chat_id))
      return "숫자로 된 대화 ID를 입력하세요.";
  } else {
    if (dest.url || !saved) {
      try {
        const url=new URL(dest.url);
        if (url.protocol!=="https:" || url.username || url.password || url.hash || /[\s\\]/.test(dest.url)) throw Error();
      } catch {
        return "공개 HTTPS 웹훅 주소를 입력하세요.";
      }
    }
    if (dest.use_bearer && !dest.bearer && (dest.url || saved?.target.kind!=="webhook" || !saved.target.use_bearer))
      return "새 수신처에는 Bearer 토큰을 입력하세요.";
  }
  return "";
}
