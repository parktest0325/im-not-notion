# IPC API Reference

Frontend에서 `@tauri-apps/api/core`의 `invoke()`로 호출하는 Backend command 목록.

---

## 작업 폴더와 설정

[호출 순서와 실패 처리](WORKSPACES.md) · [작업 명령](../../src-tauri/src/commands/workspace_command.rs) · [설정 명령](../../src-tauri/src/commands/config_command.rs) · [생성된 TypeScript 타입](../../src/types/generated.ts)

매개변수 이름은 웹뷰에서 전달하는 형태다. 작업 명령의 오류는 `WorkspaceError`로 반환한다. `message`는 화면에 표시하며 `conflict`가 참이면 편집본을 유지하고 자동 저장을 멈춘다.

| 작업 명령 | 매개변수 | 결과와 처리 |
| --- | --- | --- |
| `workspace_sites` | 없음 | `SavedSite[]`. ID, 표시 이름과 최근 성공 여부를 돌려준다. 설정 화면에서만 사용한 임시 SSH 연결을 정리한다. |
| `workspace_open_server` | `serverId` | B45. 연결 ID로 SSH 로그인 또는 로컬 폴더 탐색을 실행한다. 성공한 ID를 저장한다. `OpenedWorkspace.site.agent`는 실제로 프로토콜 확인에 성공했을 때만 참이다. `OpenedWorkspace.site.site_url`에는 B48에서 사용할 사이트 주소가 있으면 넣는다. B54의 `site.capabilities`가 지원 도구와 목록 방식을 정한다. |
| `workspace_search` | `id, query, tags, matchAll` | B46. `WorkspaceMatch[]`에 상대 경로, 줄 번호, 일치한 원문과 Hugo 숨김 여부를 담는다. 빈 문구와 태그가 있으면 파일별로 필터용 경로를 반환한다. |
| `workspace_close` | `id` | 해당 작업의 터미널을 정리하고 연결을 닫는다. |
| `workspace_list` | `id, directory` | B47·B54. `FileSystemNode[]`. B69의 `is_hidden`과 `is_draft`를 포함한다. 일반 폴더의 직계 항목 또는 등록된 Hugo의 전체 섹션 트리다. 루트는 빈 문자열이다. |
| `workspace_read` | `id, path` | `WorkspaceDocument`. 경로, UTF-8 원문, 지문, `hidden`, `page_url?`과 B54의 `fields: PostField[]`를 반환한다. |
| `workspace_create` | `id, path, directory, title?` | B193·B194. 실제 생성 경로를 반환한다. 제목이 비어 있으면 마지막 `.md`를 뺀 파일명으로 채운다. 폴더 파일이 있는 연결에서는 새 폴더에 이를 함께 만든다. 등록된 Hugo는 사이트의 생성 명령을 사용한다. |
| `workspace_move` | `id, path, destination, directory, revision?` | 파일 또는 폴더를 이동한다. 성공하면 반환값이 없다. |
| `workspace_remove` | `id, path, directory, revision?` | 파일 또는 폴더를 삭제한다. 성공하면 반환값이 없다. |
| `workspace_save` | `id, path, revision, edits, manual` | B53·B88. `WorkspaceSave`에 `revision, hidden, page_url?, synced`를 보낸다. 편집본과 저장 결과가 달라졌을 때만 `text`를 보낸다. 본문 저장 뒤 이미지 정리에 실패해도 저장된 버전을 반환하고 `synced`를 false로 둔다. |
| `workspace_attach` | `id, path, revision, bytes` | B58·B59. 글별 첨부를 저장한 뒤 본문용 링크를 반환한다. 이미지 교체도 같은 명령을 사용한다. |
| `workspace_image` | `id, path, link` | 현재 작업 폴더의 이미지 미리보기용 data URL을 반환한다. |
| `workspace_discard_images` | `id, path` | B88. 최신 글을 확인한 뒤 이번 연결에서 올린 미저장 innk 첨부만 정리한다. 성공하면 반환값이 없다. |

`id`는 작업 폴더를 열 때마다 바뀐다. 등록한 서버의 `serverId`와 innk 글의 영구 UUID는 각기 별개다. `path`와 `destination`은 콘텐츠 폴더 기준 상대경로다. `directory`는 목록에서 폴더 경로이고 생성·이동·삭제에서는 폴더 여부를 나타내는 불리언이다. `revision`은 읽은 원문의 SHA-256 지문이다. B53의 `edits`는 `[시작 바이트, 끝 바이트, 새 문자열]` 배열이다. 모든 범위는 원본 UTF-8에서 끝을 제외하고 BOM·CRLF를 포함해 센다. [원격 프로토콜](../../inn-agent/README.md)은 IPC와 별개로 서버에서 기준 해시와 결과 해시를 확인한다.

| 설정 명령 | 매개변수 | 결과와 처리 |
| --- | --- | --- |
| `client_save_settings` | `settings?` | B195, B197. 생략하면 로컬 설정을 읽는다. `{autosave_seconds: number, save_on_exit: boolean}`을 보내면 두 키만 한 번에 갱신하고 같은 형식을 반환한다. 초는 1~3600 사이 정수이며 기본값은 5, 닫을 때 자동 저장은 기본값이 `false`다. |
| `load_config` | 없음 | 설정 창용 `AppConfig`를 읽는다. SSH 연결을 시작하지 않는다. |
| `save_servers` | `servers` | PC의 등록 목록을 저장하고 `AppConfig`를 돌려준다. SSH 항목의 `remote_site_dir`은 SFTP 홈 기준의 선택적 설정 폴더다. |
| `inspect_site` | `entry` | B68. 선택한 접속 정보로 임시 SSH 연결을 열고 `{token, site}`를 받는다. 작업 중인 연결은 그대로 둔다. |
| `close_site_preview` | `token` | 편집 중인 설정 조회용 연결을 해제한다. |
| `save_config` | `serverId, site, token` | 해당 서버의 `ServerConfig`를 검증하고 SFTP로 저장한 뒤 `AppConfig`를 돌려준다. |
| `save_plugin_local_path`, `save_download_path` | `path` | 해당 PC 경로만 갱신한다. |
| `get_download_path` | 없음 | 현재 다운로드 경로를 반환한다. |
| `check_connection` | `id` | 현재 작업의 연결 상태를 반환한다. 로컬은 참이다. |

## B54 · 트리와 등록된 Hugo의 추가 동작

[공통 호출](../../src/workspace/api.ts)은 모든 연결에 같은 네 가지 트리 명령을 보낸다. [with_tree](../../src-tauri/src/services/tree_service.rs)가 작업 ID 확인 후 구현을 선택한다.

- `Folders`는 펼친 폴더별로 읽고 파일 이동·삭제에 `revision`을 요구한다. 폴더 이동은 하위 경로와 첨부 충돌을 확인한다.
- B58~B60. `WorkspaceInfo.capabilities.image_syntax`가 `markdown`, `attributes`, `fragment` 중 하나를 전달한다. 기존 불리언 `image_sizes`를 대체한다. [이미지 속성·문자 입력](WORKSPACES.md)은 문서 변경분으로 저장하며 추가 IPC 명령을 만들지 않는다.
- `Sections`는 `directory: ""`로 등록한 섹션과 숨김 폴더를 병합한다. B53의 `inn-agent`가 연결되면 `tree` 한 번으로 정렬 키와 경로를 받는다. 새 폴더는 `_index.md`를 생성하고 이름 중복을 해소한 실제 경로를 돌려준다. 이동은 기존 이미지 참조 갱신과 복구 절차를 거친다. 섹션 이동·삭제는 기존 경로 기반 동작을 유지하며 글 지문을 요구하지 않는다.

### `toggle_hidden_file`

`id, path, state`를 받는다. `state`는 이동 전 숨김 상태다. `Workspace::toggle_hugo_hidden`이 실제 파일과 캐시 키를 함께 옮긴다. 이동 후 `workspace_read`가 실제 경로에 맞는 `hidden`과 `page_url`을 반환한다. 편집기는 원래 `revision`을 유지해 외부 수정을 확인한다.

### `download_remote_files`

작업 `id`와 원본·저장 경로를 쌍으로 담은 `items`를 전달한다. B57부터 [PluginSite::download](../../src-tauri/src/services/plugin_service/local.rs)가 SSH에서는 SFTP로 가져오고 로컬에서는 현재 사이트의 `data/<플러그인>/`에 있는 결과만 새 파일로 복사한다. 각 항목의 성공 여부를 요청한 순서로 반환한다.

### `sync_pasted_refs`

`id, filePath, pastedText`를 받는다. 등록된 Hugo에서 같은 사이트 이미지 경로를 모아 복사하고 링크를 바꾼 문자열을 반환한다. 외부 URL 다운로드는 기존 편집기 경로를 사용한다.

---

## B54 · 서버 도구와 연결

[serverTools](../../src/workspace/serverTools.ts)가 열린 작업의 `id`를 각 요청에 넣는다. [with_tool](../../src-tauri/src/commands/workspace_command.rs)은 작업 잠금 안에서 활성 ID와 해당 기능의 지원 여부를 확인한다. 작업이 바뀌었거나 지원하지 않으면 요청을 실행하지 않고 `WorkspaceError`를 반환한다. 프런트엔드가 표시할 오류 문구는 `describe`가 고른다.

| 명령 | 매개변수 | 결과와 처리 |
| --- | --- | --- |
| `visitor_report` | `id`, `query` | B74. 현재 innk 작업의 [VisitQuery](../../src-tauri/src/types/visits.rs)로 기간·그룹·페이지와 조건을 지정한다. [보고서](../../src-tauri/src/services/visitor_service.rs)는 사이트에서 읽은 요약·지도와 현재 페이지를 `VisitReport`로 돌려준다. |
| `restart_server` | `id` | B70. [서버 제어](../../src-tauri/src/services/server_service.rs)가 해당 작업의 innk 또는 Hugo만 확인하고 재시작한다. |
| `check_server` | `id` | 화면이 3초 후 같은 연결에 요청해 서버 상태 문자열을 받는다. 연결을 닫으면 예약된 확인을 취소한다. |

## Setup Commands (`setup_command.rs`)

### `check_prerequisites_cmd`
- **Parameters**: none
- **Returns**: `PrerequisiteResult`
- **Description**: 서버 사전 요구사항 확인 (curl, tar, git 존재 여부)

### `check_hugo_installed_cmd`
- **Parameters**: none
- **Returns**: `Option<String>`
- **Description**: Hugo 설치 여부 확인 (설치 시 버전 반환)

### `detect_server_platform_cmd`
- **Parameters**: none
- **Returns**: `(String, String)` — (OS, arch)
- **Description**: 서버 OS 및 아키텍처 감지 (`uname -s`, `uname -m`)

### `get_latest_hugo_version_cmd`
- **Parameters**: none
- **Returns**: `String`
- **Description**: GitHub API로 최신 Hugo 릴리즈 버전 조회

### `install_hugo_cmd`
- **Parameters**: `os: String`, `arch: String`, `version: String`
- **Returns**: `String` (설치 경로)
- **Description**: Hugo 바이너리를 서버에 설치 (`~/.local/bin/hugo`)

### `generate_site_name_cmd`
- **Parameters**: none
- **Returns**: `(String, String)` — (display name, slug)
- **Description**: 사이트 이름 생성 (그리스 알파벳 순차 순회)

### `create_hugo_site_cmd`
- **Parameters**: `hugo_cmd_path: String`, `site_path: String`
- **Returns**: `Result<(), String>`
- **Description**: 새 Hugo 사이트 생성

### `validate_hugo_project_cmd`
- **Parameters**: `path: String`
- **Returns**: `bool`
- **Description**: Hugo 프로젝트 유효성 검증 (config.toml/hugo.toml 존재 확인)

### `git_init_site_cmd`
- **Parameters**: `site_path: String`
- **Returns**: `Result<(), String>`
- **Description**: Hugo 사이트에 Git 저장소 초기화

### `install_theme_cmd`
- **Parameters**: `theme_url: String`, `site_path: String`
- **Returns**: `String` (테마 이름)
- **Description**: Git submodule로 Hugo 테마 설치

---

## B54 · SSH 터미널과 원격 탐색기

[터미널](../../src-tauri/src/commands/pty_command.rs)은 시작 시 연결 기능을 검증한다. 이후 쓰기·크기 변경은 해당 ID의 터미널에만 적용한다. 이미 닫힌 터미널의 종료 요청은 다른 연결에 영향을 주지 않는다.

| 명령 | 매개변수 | 결과와 처리 |
| --- | --- | --- |
| `start_pty_cmd` | `id, cols, rows, onEvent` | 전용 SSH 세션을 시작하고 `Channel<string>`으로 출력을 보낸다. |
| `write_pty_cmd` | `id, data` | 터미널에 입력한다. |
| `resize_pty_cmd` | `id, cols, rows` | 터미널 크기를 바꾼다. |
| `stop_pty_cmd` | `id` | 해당 작업의 터미널을 닫는다. |
| `remote_home_dir` | `id` | 홈 경로를 반환한다. |
| `list_remote_dir` | `id, path` | `FsEntry[]`를 반환한다. |
| `mkdir_remote_path` | `id, path` | 폴더를 만든다. |
| `move_remote_path` | `id, src, dst` | 파일이나 폴더를 옮긴다. |
| `delete_remote_paths` | `id, paths` | 선택한 경로를 삭제한다. |
| `check_upload_conflicts` / `check_download_conflicts` | `id, localPaths, remoteDir` / `id, remotePaths, localDir` | `ConflictItem[]`을 반환한다. 검사 오류 시 전송을 시작하지 않는다. |
| `upload_to_remote` / `download_to_local` | 각 충돌 검사와 같은 입력에 `policy`를 추가 | 전송 결과 문자열을 반환하고 `transfer:progress`로 진행 상황을 알린다. |

[탐색기 명령](../../src-tauri/src/commands/transfer_command.rs)과 [화면](../../src/sidebar/FileExplorerPane.svelte)에서 전송 대상과 충돌 처리 방식을 확인할 수 있다.

## B54, B55, B57 · 로컬과 SSH Hugo·innk의 플러그인

[플러그인 명령](../../src-tauri/src/commands/plugin_command.rs) 중 서버 작업은 현재 작업을 확인한다. `list_plugins`는 설정 창의 별도 연결에서 단축키를 읽을 때만 `id`를 생략할 수 있다. [실행 규칙](PLUGIN.md)에 따라 `capabilities.plugins`와 `capabilities.cron`을 독립적으로 확인한다.

| 명령 | 매개변수 | 결과와 처리 |
| --- | --- | --- |
| `list_plugins` | `id?, localPath, compare?` | `PluginInfo[]`. 비교를 요청하고 로컬 경로가 있을 때만 해시를 계산한다. |
| `install_plugin` / `pull_plugin` | `id, localPath, name, syncKey` | B71. 확인한 비교 키를 다시 대조한 뒤 현재 사이트에 설치하거나 지정한 원본 폴더로 가져온다. |
| `uninstall_plugin` / `enable_plugin` / `disable_plugin` | `id, name` | 제거하거나 `.disabled` 마커를 변경한다. |
| `run_plugin` | `id, name, input` | 현재 연결의 로컬 Python 또는 SSH로 수동 실행하고 `plugin:progress`와 `plugin:prompt`를 발행한 뒤 `PluginResult`를 반환한다. |
| `respond_to_plugin_prompt` | `id, value` | 여기의 `id`는 질문 ID다. 실행 중인 작업이 응답을 기다리므로 작업 잠금을 다시 얻지 않고 해당 채널로 전달한다. |
| `register_plugin_cron` | `id, name, triggerId` | 설치본에서 실행 경로·일정을 찾아 서버에 등록한다. |
| `unregister_plugin_cron` | `id, name, triggerId` | 현재 사이트의 한 작업만 해제한다. |
| `list_registered_crons` | `id` | `name:triggerId` 문자열 배열을 반환한다. 구형 Hugo는 `legacy:name:label`을 함께 인식한다. |
| `open_plugin_in_editor` | `localPath, name` | PC의 편집기에서 로컬 디렉터리를 연다. |

## Tauri Events (Rust → Frontend)

| 이벤트 이름 | Payload 타입 | 발신처 | 용도 |
|---|---|---|---|
| `plugin-hook-action` | `PluginAction` | `emit_hook_actions` (저장·생성·이동·삭제 훅) | hook 플러그인 결과의 후속 action을 frontend에서 처리 |
| `plugin:progress` | `PluginProgress` | `plugin_service::handle_progress` | 실행 중인 플러그인의 진행률 표시 |
| `plugin:prompt` | `PluginPrompt` | `plugin_service::handle_prompt` | 사용자 응답이 필요한 플러그인 모달 표시 |
| `transfer:progress` | `TransferProgress` | `transfer_service::emit_progress` | 파일 업로드/다운로드 진행률 |
