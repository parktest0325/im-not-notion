# Plugin System

> INN이 현재 사이트에 설치된 스크립트를 실행하고 NDJSON으로 통신한다.

## B55 · 사이트와 실행 위치

SSH로 연결한 Hugo와 innk가 같은 [플러그인 명령](../../src-tauri/src/commands/plugin_command.rs)과 [화면](../../src/sidebar/PluginPanel.svelte)을 사용한다. 로컬 작업은 서버 플러그인을 호출하지 않는다. 사이트에서 설치한 스크립트는 서버 계정의 권한으로 실행된다. 신뢰할 수 있는 소스만 설치한다.

1. [open_remote](../../src-tauri/src/services/workspace_service.rs)가 작업을 열 때 `plugins`와 `cron`을 분리한다. `cron_available`은 `crontab`, `flock`과 Python 3.8 이상의 `fcntl`을 검사한다. 서비스의 기동 여부는 서버 관리자가 확인한다.
2. `with_plugins`가 잠금 안에서 현재 작업 ID와 도구 사용 여부를 확인한다. [PluginSite::opened](../../src-tauri/src/services/plugin_service/site.rs)는 활성 연결과 엔진이 일치해야 `PluginContext`를 만든다. `site_id`는 엔진, 루트 경로와 innk의 설정 상대 경로로 만든 SHA-256이다. PC의 연결 이름이나 임시 작업 ID를 바꿔도 유지한다.
3. [list_all_plugins](../../src-tauri/src/services/plugin_service.rs)가 PC의 개발 폴더와 설치본을 이름으로 합친다. `parse_manifest`는 폴더 이름, 진입점, 지원 엔진과 예약 ID를 확인한다. 서버에 설치했다면 설치본에서 동작과 버전을 가져온다. 단축키와 훅을 확인할 때는 파일 해시를 계산하지 않는다.
4. [serverTools](../../src/workspace/serverTools.ts)는 작업 ID를 유지한다. `execute_plugin`은 설치본과 활성 상태를 다시 확인하고 수동 실행만 허용한다. 호출자가 보낸 `context`를 서버에서 확정한 값으로 덮어쓴다. Python은 `python3 -B -u`로, 다른 실행 파일은 지정한 진입점으로 실행한다.

| 위치 | 내용 |
| --- | --- |
| `<plugin_local_path>/<name>/` | 로컬 개발 폴더에 둔 `plugin.json`과 스크립트 |
| `~/.inn_plugins/<name>/` | 기존 Hugo 설치 위치 |
| `~/.inn_plugins/sites.d/<site_id>/<name>/` | innk 사이트별 설치 위치 |
| `~/.inn_plugins/jobs.d/<site_id>/` | 예약 실행기, 작업별 JSON과 실행 잠금 |
| `~/.inn_plugins/.cron.lock` | 같은 계정의 예약 목록 변경을 직렬화하는 잠금 |

`engines`를 생략한 매니페스트는 Hugo 전용이다. 두 엔진에서 공통으로 실행하려면 `["hugo", "innk"]`를 지정한다. 알 수 없는 엔진과 빈 목록은 거부한다. 입력란의 선택 필드 `engines`로 표시할 엔진을 한정할 수 있다. 예를 들어 백업의 `include_git`는 Hugo에서만 표시한다.

## CMS-23 · B57 로컬 즉시 실행

1. [Layout::capabilities](../../src-tauri/src/workspace/profile.rs)는 로컬 TOML 연결에 `plugins`를 허용한다. `cron`은 꺼져 있다. `after_event`는 로컬의 파일 변경을 처리하지 않는다.
2. [PluginSite::from_local](../../src-tauri/src/services/plugin_service/site.rs)은 열린 저장소의 실제 경로와 설정 상대 경로, 엔진으로 `site_id`를 계산한다. `content_dir`와 Hugo의 `image_path`는 TOML을 열 때 확정한 값을 사용한다. `local_manual: true`와 수동 트리거, 현재 엔진, Python 진입점이 모두 필요하다.
3. [LocalPlugins](../../src-tauri/src/services/plugin_service/local.rs)는 클라이언트 설정 파일 옆 `INN.plugins/<엔진>-<사이트 ID>/`를 쓴다. `installed/` 아래에서 실행본을 관리하고 `data/<이름>/`에 결과를 둔다. `replace_folder`가 설치·업데이트·가져오기 시 임시 디렉터리를 검증하고 기존 숨김 파일을 보존한다.
4. `LocalPlugins::run`은 실행 잠금을 얻고 Python에 `INN_PLUGIN_DATA`를 지정한다. [exchange](../../src-tauri/src/services/plugin_service.rs)가 SSH와 같은 표준 입력과 출력 메시지를 처리한다. 입력의 `context`와 `trigger`는 INN이 다시 지정한다. 10분을 넘기거나 결과 없이 종료하면 실패를 알린다. `copy_result`는 현재 사이트의 결과 파일만 복사하고 같은 이름의 파일을 보존한다.
5. `cargo test --locked --manifest-path src-tauri/Cargo.toml b57`은 엔진·설정 경로별 격리, 교체, 비활성화와 복사를 검증한다. Windows 빌드 후 `python tests/windows_local_plugins.py --plugins ../im-not-notion-plugins`로 [실제 설치·실행·백업 복원](../../tests/windows_local_plugins.py)을 확인한다. Playwright와 Paramiko가 필요하다.

## B183 수동 작업 식별과 PC 수집

- [parse_manifest](../../src-tauri/src/services/plugin_service/site.rs)가 `manual.content.id`를 검사합니다. 영문·숫자·하이픈·밑줄로 만든 1~128자 고유 ID를 씁니다. `label`은 버튼과 기존 단축키에 사용합니다. 입력란과 이름이 같을 수 있는 `action_id`, `prepare_on_pc`, `phase`, `prepared`, `context`, `trigger`, `type`은 예약되어 있습니다.
- `PluginPanel.openManualInput`과 `PluginInputPopup.executePlugin`이 입력란 유무와 관계없이 선택한 `action_id`를 전달합니다. 이전 플러그인은 ID를 생략할 수 있습니다. `PluginPromptModal`은 질문 ID가 바뀔 때 기본값을 적용합니다.
- `local_manual: true`인 Python 플러그인에서 특정 `manual.content`에 `id`와 `prepare_on_pc: true`를 두면 SSH의 해당 작업에서만 체크박스가 나타납니다. [execute_plugin](../../src-tauri/src/services/plugin_service.rs)은 UI에서 받은 `phase`와 `prepared`를 무시합니다. [local::prepare](../../src-tauri/src/services/plugin_service/local.rs)는 직접 지정한 원본의 허용 항목을 읽고 활성화된 서버 설치본과 해시가 일치하는지 확인합니다.
- PC에는 `phase=prepare`, 엔진과 PC용 사이트 ID, 작업 입력을 보냅니다. PC 프로그램은 전송할 내용만 `{"type":"result","success":true,"prepared":"..."}`의 문자열로 반환합니다. 준비한 값은 최대 18 MiB입니다. 서버는 `phase=publish`, `action_id`, `prepared`와 실제 열린 사이트 문맥을 받습니다. [B181 웹 보관](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b181.md)은 제목·URL·분류·태그·Base64 HTML을 보내고 서버에서 경로·접근 범위를 결정합니다. 일반 입력값은 자동으로 서버에 전달되지 않습니다.
- [B182 Git 처리](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b182.md)는 사이트에서 직접 실행합니다. `archive-git`에는 기존 예약 규약과 수동 실행 잠금이 적용됩니다. [테스트](../../tests/windows_archives.py)는 설치, 저장, 재접속, 입력 초기화와 수동 구분을 검증합니다. [windows_git_archive.py](../../tests/windows_git_archive.py)는 Git for Windows에서 임시 HOME과 루프백 SSH 키로 실제 보관과 갱신을 검사합니다.

## plugin.json 스펙

```jsonc
{
  "engines": ["hugo"],
  "name": "sample",                                  // 유일한 식별자
  "description": "Archive external URLs ...",
  "version": "2.0.0",
  "entry": "main.py",                                 // 실행 가능한 진입점
  "triggers": [
    {
      "type": "manual",
      "content": {
        "label": "Archive URL",
        "input": [
          { "name": "url",    "type": "text",    "label": "URL",     "default": "" },
          { "name": "title",  "type": "text",    "label": "Title",   "default": "" },
          { "name": "tags",   "type": "text",    "label": "Tags",    "default": "" }
        ],
        "shortcut": "Ctrl+Shift+A"                    // (선택) 단축키
      }
    },
    { "type": "manual", "content": { "label": "Manage Archives", "input": [] } },

    { "type": "cron", "content": {
        "schedule": "0 19 * * 0",                     // 표준 cron 표현식
        "id": "weekly-backup",
        "label": "Weekly backup"
    }},

    { "type": "hook", "content": {
        "event": "AfterFileSave",                     // HookEvent enum 값
        "priority": 99                                // (선택, 기본 50) 낮을수록 먼저
    }}
  ]
}
```

### Trigger 타입

| 타입 | 사용 시점 | 우선순위 적용 |
|---|---|---|
| `manual` | 사용자가 PluginPanel에서 클릭 | — |
| `cron` | 서버 crontab이 정해진 시각에 호출 (앱 불필요) | OS에서 독립 실행 |
| `hook` | 백엔드 이벤트(파일 저장/이동/삭제/생성)에 자동 실행 | 동일 event 내 |

### Hook 이벤트

`types/plugin.rs::HookEvent`:
- `AfterFileSave` — 수동 저장(Ctrl+S) 시 이미지 동기화 직후
- `AfterFileMove` — 파일/폴더 이동·이름변경 commit 직후
- `AfterFileDelete` — 파일 삭제 직후
- `AfterFileCreate` — 새 콘텐츠 생성 직후

### InputField 타입 (현재 지원)

- `text` — 일반 텍스트 입력 (PluginInputPopup에서 `<input type="text">`)
- `password` — 화면에서 가려지는 일회용 입력. `parse_manifest`는 기본값을 지웁니다.
- `boolean` — 체크박스

### B184 선택 그룹과 여러 줄 입력

[InputField](../../src-tauri/src/types/plugin.rs)의 `group`에 같은 이름을 지정한 연속 필드는 [PluginInputPopup.groupFields](../../src/sidebar/PluginInputPopup.svelte)가 한 묶음으로 표시합니다. `hint`는 필드 아래의 설명입니다. `multiline: true`인 텍스트·비밀번호는 줄바꿈이 유지됩니다. 그룹을 접으면 입력값을 지우고 요청에서 제외합니다. 실행을 시작하면 비밀번호 필드의 값을 지우며, 실패한 경우 값이 있던 필드명만 기억해 재입력 없이 익명으로 재실행하는 것을 막습니다.

[Wayback 4.1](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b184.md)은 `document_cookie`와 `cookie_domain`을 수동 실행에만 사용합니다. PC 수집 결과에는 로그인 사용 여부를 나타내는 `authenticated`만 더합니다. SSH 기본 실행은 플러그인이 원문에 접근해야 하므로 해당 입력을 서버에 보냅니다. 플러그인은 비밀 입력값을 설정, 진행 메시지, 오류나 결과에 복사하지 않아야 합니다. [Windows 검증](../../tests/windows_wayback.py)은 두 엔진의 실제 수집과 공개 확인을 검사합니다.

---

## NDJSON 프로토콜

각 메시지는 **한 줄의 JSON + `\n`**. 플러그인은 stdin에서 메시지를 읽고 stdout으로 메시지를 보냄. stderr는 호스트가 읽지 않음 (debug용으로만 사용).

### 흐름 (Manual 트리거 + 동적 prompt 케이스)

```
Host                              Plugin
 │                                  │
 │  {"type":"input", ...}\n  ────▶  │  stdin.readline()
 │                                  │  ... 처리 ...
 │  ◀────  {"type":"progress",...}\n   stdout.write+flush
 │  → emit Tauri event              │  ... 더 처리 ...
 │  ◀────  {"type":"prompt",...}\n     stdout.write+flush
 │  → emit + recv_timeout(600s)     │  stdin.readline() (블록)
 │                                  │
 │ (user responds via IPC)          │
 │  {"type":"prompt_response",...}\n ─▶│
 │                                  │  ... 응답 처리 ...
 │  ◀────  {"type":"result",...}\n     stdout.write+flush, exit
 │  → 최종 PluginResult로 반환     │
```

### Host → Plugin 메시지

```json
// 초기 입력 (항상 첫 줄, 1회)
{
  "type": "input",
  "trigger": "manual",                    // "manual" | "cron" | "hook"
  "url": "...", "title": "...", "tags": "...",   // manual: 입력 폼 필드 그대로 펼침
  "trigger_id": "weekly-backup",            // cron에만 포함
  "event": "AfterFileSave",               // hook: 이벤트 이름
  "data": { ... },                        // hook: 이벤트별 데이터 (예: {src, dst})
  "context": {                            // 항상 포함
    "engine": "hugo",
    "site_id": "<64자 SHA-256>",
    "base_path": "/home/user/blog",
    "config_path": null,
    "content_dir": "content",
    "content_paths": ["posts"],
    "image_path": "static/images",
    "hidden_path": ".hidden"
  }
}

// 사용자 응답 (prompt 이후, 필요한 만큼)
{
  "type": "prompt_response",
  "id": "<uuid>",                         // 보냈던 prompt의 id
  "value": "..."                          // confirm: bool, select: string|string[], input: string
}
```

### Plugin → Host 메시지

```json
// 진행률 (선택, 횟수 무제한)
{
  "type": "progress",
  "phase": "downloading",                 // 선택
  "current": 3, "total": 10,              // 선택 (수치 진행률)
  "message": "Fetching ..."               // 선택
}

// 사용자에게 묻기 (선택, 응답 받을 때까지 stdin readline에서 블록)
{
  "type": "prompt",
  "id": "<uuid>",                         // 응답 매칭용
  "kind": "confirm" | "select" | "input",
  "title": "...",
  "message": "...",                       // 선택
  "items": [                              // select 전용
    { "value": "v1", "label": "Display", "description": "..." }
  ],
  "multiple": true,                       // select 전용 (체크박스 vs 라디오)
  "default": "..."                        // input 전용 기본값
}

// 최종 결과 (반드시 1회, plugin 종료 직전)
{
  "type": "result",
  "success": true,
  "message": "Done",                      // 선택, toast로 표시
  "error": "...",                         // success=false 시 toast로 표시
  "actions": [ ... ]                      // 선택, 아래 PluginAction 참조
}
```

### PluginAction 타입

`result.actions[]`에 들어가는 후속 동작. 모두 호스트가 처리.

| Action | content | 효과 |
|---|---|---|
| `refresh_tree` | 없음 | 파일 트리 다시 로드 |
| `toast` | `{ message, toast_type: "success"\|"error"\|"info" }` | 알림 토스트 |
| `open_file` | `{ path }` | 에디터에서 파일 열기 |
| `show_result` | `{ title, body, pages? }` | 결과 팝업 (탭 + copy 블록 지원) |
| `download_files` | `{ items: [{path, filename, size}] }` | 현재 사이트의 결과를 선택한 폴더로 복사 |

`show_result.body`는 일반 텍스트. `{{copy:Title}}...{{/copy}}` 블록을 포함하면 접을 수 있는 복사 영역이 됨. `pages`로 여러 탭 구성 가능.

---

## Python 도우미 (참고용 스니펫)

호스트가 강제하는 라이브러리는 없음. 각 플러그인이 필요한 만큼 inline으로 작성. 표준 패턴:

```python
import json, sys, uuid

# (권장) 응답 전에 stdout이 flush되도록 line-buffered 모드
try: sys.stdout.reconfigure(line_buffering=True)
except (AttributeError, OSError): pass

def _send(msg):
    sys.stdout.write(json.dumps(msg) + "\n")
    sys.stdout.flush()

def send_progress(phase=None, current=None, total=None, message=None):
    msg = {"type": "progress"}
    if phase   is not None: msg["phase"]   = phase
    if current is not None: msg["current"] = float(current)
    if total   is not None: msg["total"]   = float(total)
    if message is not None: msg["message"] = message
    _send(msg)

def prompt_select(title, items, multiple=False, message=None):
    pid = str(uuid.uuid4())
    req = {"type": "prompt", "id": pid, "kind": "select",
           "title": title, "items": items, "multiple": multiple}
    if message: req["message"] = message
    _send(req)
    resp = json.loads(sys.stdin.readline() or "{}")
    if resp.get("type") != "prompt_response" or resp.get("id") != pid:
        return None
    return resp.get("value")

def send_result(success, message=None, error=None, actions=None):
    msg = {"type": "result", "success": success}
    if message: msg["message"] = message
    if error:   msg["error"]   = error
    if actions: msg["actions"] = actions
    _send(msg)

def main():
    data = json.loads(sys.stdin.readline())   # 첫 줄 = 초기 입력
    # ...
    send_result(True, message="OK", actions=[{"type": "refresh_tree"}])
```

**주의**:
- 첫 줄을 `sys.stdin.read()`로 읽으면 안 됨 — 호스트가 stdin을 계속 열어두기 때문에 EOF가 안 와서 영원히 블록됨.
- result는 반드시 한 번만, 마지막에 emit하고 종료.

---

## 호스트 아키텍처

### Rust

```
src-tauri/src/
├── types/plugin.rs           PluginManifest, Trigger, HookEvent, PluginResult,
│                             PluginAction, PluginProgress, PluginPrompt, PromptKind
├── services/plugin_service.rs
│   ├── discover_server_plugins()   서버의 plugin.json + .disabled + 해시
│   ├── compute_local_hash()        로컬 디렉토리 해시 (서버와 비교용)
│   ├── list_all_plugins()          로컬+서버 병합 → PluginInfo[]
│   ├── install_plugin()            로컬 → tar.gz → SFTP 업로드 → 서버에서 압축 해제
│   ├── pull_plugin()               역방향: 서버 → tar.gz → 로컬 해제
│   ├── enable/disable_plugin()     .disabled 마커 토글
│   ├── execute_plugin()            Manual 실행 — NDJSON 세션
│   ├── run_hooks()                 priority 정렬 후 hook 플러그인 순차 실행
│   ├── scheduler.rs               CronScheduler가 예약 요청을 조립
│   ├── respond_to_prompt()         프론트 응답 → 대기 중 plugin의 stdin으로 라우팅
│   └── run_ndjson_session()        SSH 채널로 NDJSON 메시지 루프
└── commands/plugin_command.rs      얇은 IPC 래퍼 (대부분 async)
```

`execute_plugin`은 `tauri::async_runtime::spawn_blocking`으로 돌림. plugin이 prompt에서 블록되는 동안 Tauri main thread는 자유로워야 다른 IPC(respond_to_plugin_prompt 포함)가 처리됨.

프롬프트 응답 라우팅:
- plugin → `prompt` 메시지 emit
- Rust: 전역 `Mutex<HashMap<id, mpsc::Sender>>`에 응답 채널 등록 + `plugin:prompt` Tauri 이벤트 emit
- frontend: 모달로 응답 수집 → `respond_to_plugin_prompt(id, value)` IPC 호출
- Rust IPC 핸들러: 레지스트리에서 sender 꺼내 send → execute_plugin 쓰레드 깨움 → stdin으로 응답 한 줄 write

### Svelte

```
src/sidebar/
├── PluginPanel.svelte           플러그인 목록 + install/enable/cron 토글.
│                                plugin:progress / plugin:prompt 리스너를 영구 보유.
│                                input이 0개인 trigger는 popup 없이 바로 invoke.
├── PluginInputPopup.svelte      input이 있는 trigger의 폼 + Execute 버튼.
├── PluginProgressModal.svelte   progress 메시지 → phase + 진행률 바.
├── PluginPromptModal.svelte     prompt 메시지 → confirm/select/input 모달.
├── PluginResultPopup.svelte     show_result 액션 → 탭 + copy 블록.
└── PluginDownloadPopup.svelte   download_files 액션 → 체크박스 + 진행률.
```

이벤트 라우팅:
- 리스너는 `PluginPanel` 마운트 시 한 번 등록 → 어디서 invoke했든 이벤트가 잡힘
- 프롬프트 응답은 `PluginPanel`이 IPC로 전송

---

## 제공되는 플러그인과 지원 범위

| 이름 | 트리거 | 용도 |
|---|---|---|
| blog-backup | manual + cron(weekly) | Hugo 사이트 백업 또는 innk 설정·콘텐츠·테마·SQLite 백업 |
| git-autopush | manual + cron | 자동 commit + push |
| git-autosquash | manual + cron | 기간 단위 커밋 squash |
| deploy-theme | manual | [B72](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b72.md) Hugo·innk 테마 검증과 교체 |
| remark42-setup | manual + cron | 댓글 서버 설치/백업 |
| goatcounter-setup | manual + cron | 방문자 분석기 설치/백업 |
| verify-image-link | manual | Hugo·innk 이미지 참조 정합성 검증 |
| fix-image-link | manual | 깨진 이미지 참조 자동 복구 |
| wayback | manual, cron | [웹과 이미지](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b181.md), [Git 보관과 archive-git](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b182.md) |

---

[플러그인 저장소](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/README.md)의 `blog-backup`, `verify-image-link`, `deploy-theme`, `wayback`이 innk를 지원한다. 나머지는 기존 Hugo 전용이다.

## 파일 훅

[workspace_create·workspace_move·workspace_remove](../../src-tauri/src/commands/workspace_command.rs)와 [after_manual_save](../../src-tauri/src/services/file_service.rs)는 성공한 작업에만 `after_event`를 호출한다. `AfterFileCreate`, `AfterFileSave`, `AfterFileDelete`는 `data.path`를, `AfterFileMove`는 `data.src`와 `data.dst`를 사용한다. 경로는 콘텐츠 루트 기준이며 앞에 `/`를 붙인다. 자동 저장에는 훅이 없다.

`run_hooks`는 등록된 이벤트마다 플러그인을 한 번씩 호출한다. 우선순위가 낮은 숫자부터 실행하고 기본값은 50이다. 같은 값이면 이름순이다. 각 호출 직전에 설치 상태를 다시 읽는다. 한 플러그인이 실패하면 다른 훅을 계속 실행하고 완료한 파일 작업은 유지한다. 질문을 요구하는 훅은 실패하며 필요한 오류 메시지는 `plugin-hook-action`으로 전달한다.

## B55 예약

1. [CronScheduler::toggle](../../src-tauri/src/services/plugin_service/scheduler.rs)은 `name`과 `triggerId`로 설치본의 `entry`와 `schedule`을 조회한다. `id`는 영문자·숫자·`_`·`-`로 구성한 1~128자다. 구형 매니페스트는 해당 문법의 라벨을 그대로 쓰고, 그 밖의 라벨은 `legacy-`와 SHA-256으로 변환한다. 표시 문구를 바꿔도 예약을 유지하려면 고정 ID를 쓴다.
2. SSH 채널로 [scheduler.py](../../src-tauri/src/services/plugin_service/scheduler.py)를 실행하고 표준 입력에 JSON을 쓴다. 등록·해제 시 계정별 잠금에서 읽은 원본 바이트를 유지한다. `# inn-plugin:<site_id>:<name>:<id>`가 일치하는 행만 편집한다. 기존 `# inn-plugin:<name>:<label>`은 Hugo에서만 인식한다. 읽기 실패, 외부 수정 감지, 잘못된 일정은 쓰기 전에 중단한다. 쓰기에 실패하면 이전 작업 JSON을 복원한다.
3. 등록한 계정의 cron이 [run_job.py](../../src-tauri/src/services/plugin_service/run_job.py)를 호출한다. 설치본·활성 상태·엔진·진입점·스케줄을 재확인하고 `trigger=cron`과 `trigger_id`를 보낸다. 입력 요구, 실패 결과, 비정상 종료, 30분 초과는 실패다. 예약과 수동 실행, 파일 훅은 `flock`으로 같은 사이트와 플러그인의 중복 실행을 막는다. 도구가 없으면 예약을 지원하지 않으며 INN 내부 작업은 작업 잠금으로 순차 실행한다.
4. 등록 중인 실행 파일·ID·일정 변경은 예약을 먼저 해제해야 한다. 비활성화와 삭제는 해당 플러그인의 예약만 정리한다. 예약 조회 오류는 스위치에 표시하며 임의로 빈 목록을 저장하지 않는다. 사용자가 직접 삭제한 예약의 남은 작업 파일도 해제 시 정리한다.

## 설치와 동기화

- `install_plugin`은 매니페스트와 실행 파일을 확인하고 압축본을 SFTP로 전송한다. 서버 임시 경로에서 압축 해제·개행 정리·실행 권한 설정을 끝내고 이전 설치본과 교체한다. [preserve.sh](../../src-tauri/src/services/plugin_service/preserve.sh)가 서버에서만 쓰는 숨김 파일과 `.disabled`를 교체 폴더에 복사한다. 실패하면 설치본은 유지한다.
- `pull_plugin`은 서버의 숨김 파일과 `__pycache__`를 제외하고 받은 파일을 별도 경로에 풀어 링크·특수 파일과 설정을 검증한다. `preserve_local`이 PC의 숨김 파일을 보존한 후 폴더를 교체한다. 교체에 실패하면 이전 버전을 복원한다. 복원까지 실패하면 이전 폴더를 남기고 위치를 알린다.
- 로컬·서버 파일은 CR을 제거한 내용의 SHA-256과 상대 경로를 정렬해 비교한다. 숨김 파일과 `__pycache__`는 제외한다.

## 검증

- `cargo test --manifest-path src-tauri/Cargo.toml --locked b55`와 `npm test`로 엔진별 입력과 예약 ID, 교체 조건과 IPC를 확인한다.
- Linux에서 `python3 -B tests/plugin_scheduler.py -v`로 [가짜 crontab과 임시 실행기](../../tests/plugin_scheduler.py)를 확인한다. 실제 예약은 변경하지 않는다.
- Windows에서 `npm run tauri build -- --no-bundle` 뒤 `python tests/windows_plugins.py`를 실행한다. [WebView2 테스트](../../tests/windows_plugins.py)는 Playwright와 Paramiko로 설치·교체·내려받기·삭제, 선택적 예약, 수동 실행, 글 생성 훅과 서버 전환을 검사한다.
- innk에서 `python tools/check_workspace.py --plugins ../inn/im-not-notion-plugins`로 [실제 서버 복원](https://git.dongkim.dev/blog/innk/-/blob/master/tools/check_workspace.py)을 확인한다.

## 보안

- 스크립트는 로컬에서는 현재 사용자, SSH에서는 서버 계정의 권한으로 실행된다. 신뢰하는 소스만 설치한다.
- base_path 외부 접근에 대한 샌드박싱 없음 — 신뢰할 수 있는 소스의 플러그인만 install
- prompt 응답 라우팅의 timeout은 600초

---

## 미결 사항

- [ ] 플러그인 업데이트 알림 (서버/로컬 hash 불일치 표시는 있음, 자동 sync는 없음)
- [ ] 플러그인 stderr 캡처/표시 (현재 호스트가 안 읽음)
- [ ] 빌트인 플러그인 (앱 번들 포함) vs 외부 설치 구분

## B59 · 이미지 주소와 설명 호환

등록한 Hugo에서 `verify-image-link` 2.3.0과 `fix-image-link` 2.1.0은 [이미지 편집](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b59.md)의 링크에서 실제 파일과 배치, 설명을 분리한다. 기존 설치는 새 버전으로 갱신한다. **Dry run**은 기본으로 켜져 있고 **Delete orphan images**는 기본으로 꺼져 있다. 정리 전에 두 옵션을 켜서 글 전용 폴더의 삭제 예정 경로를 확인한다. 표지와 코드 예시 등 Markdown 원문에 경로가 남은 파일은 보존한다. [검증 코드](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/tests/test_compatibility.py)는 임시 사이트에서만 정리를 실행한다.
