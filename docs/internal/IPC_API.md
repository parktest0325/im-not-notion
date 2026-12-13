# IPC API Reference

Frontend에서 `@tauri-apps/api/core`의 `invoke()`로 호출하는 Backend command 목록.

---

## 작업 폴더와 설정

[호출 순서와 실패 처리](WORKSPACES.md) · [작업 명령](../../src-tauri/src/commands/workspace_command.rs) · [설정 명령](../../src-tauri/src/commands/config_command.rs) · [생성된 TypeScript 타입](../../src/types/generated.ts)

매개변수 이름은 웹뷰에서 전달하는 형태다. 작업 명령의 오류는 `WorkspaceError`로 반환한다. `message`는 화면에 표시하며 `conflict`가 참이면 편집본을 유지하고 자동 저장을 멈춘다.

| 작업 명령 | 매개변수 | 결과와 처리 |
| --- | --- | --- |
| `workspace_sites` | 없음 | `SavedSite[]`. ID, 표시 이름, 최근 성공 여부와 선택적 `preview_url`을 돌려준다. 설정 화면에서만 사용한 임시 SSH 연결을 정리한다. |
| `workspace_open_server` | `serverId` | B45. 연결 ID로 SSH 로그인 또는 로컬 폴더 탐색을 실행한다. 성공한 ID를 저장하고 `OpenedWorkspace`를 돌려준다. |
| `workspace_search` | `id, query, tags, matchAll` | B46. `WorkspaceMatch[]`에 상대 경로, 줄 번호, 일치한 원문과 Hugo 숨김 여부를 담는다. 빈 문구와 태그가 있으면 파일별로 필터용 경로를 반환한다. |
| `workspace_mkdir` | `id, path` | B47. 비어 있는 새 폴더를 만든다. |
| `workspace_move_folder` | `id, path, destination` | B47. 하위 글의 새 경로와 충돌을 검사하고 폴더를 이동한다. |
| `workspace_remove` | `id, path, directory, revision?` | B47. 파일과 폴더를 구분해 삭제한다. 파일은 원문 지문을 비교한다. |
| `workspace_close` | `id` | 열린 작업을 종료한다. |
| `workspace_list` | `id, directory` | `WorkspaceEntry[]`. 루트는 빈 문자열이다. |
| `workspace_read` | `id, path` | `WorkspaceDocument`. 경로와 UTF-8 원문, 지문을 돌려준다. |
| `workspace_create` | `id, path, title` | 엔진별 새 글을 저장하고 `WorkspaceDocument`를 돌려준다. |
| `workspace_save` | `id, path, revision, text, manual` | `WorkspaceSave`. 저장된 문서와 후처리 성공 여부 `synced`를 전달한다. |
| `workspace_move` | `id, path, revision, destination` | 새 경로로 이동한 `WorkspaceDocument`를 반환한다. 등록된 Hugo는 기존 트리에서 이동한다. |
| `workspace_attach` | `id, path, revision, bytes` | 이미지 저장 후 본문에 사용할 링크 문자열을 돌려준다. |
| `workspace_image` | `id, path, link` | 현재 작업 폴더의 이미지 미리보기용 data URL을 반환한다. |

`id`는 작업 폴더를 열 때마다 바뀐다. 등록한 서버의 `serverId`와 innk 글의 영구 UUID는 각기 별개다. `path`와 `directory`는 콘텐츠 폴더 기준 상대경로다. `revision`은 읽은 원문의 SHA-256 지문이다.

| 설정 명령 | 매개변수 | 결과와 처리 |
| --- | --- | --- |
| `load_config` | 없음 | 설정 창용 `AppConfig`를 읽는다. SSH 연결을 시작하지 않는다. |
| `save_servers` | `servers` | PC의 등록 목록을 저장하고 `AppConfig`를 돌려준다. |
| `switch_server` | `serverId` | 설정 창에서 서버를 선택하여 원격 설정을 병합한 `AppConfig`를 받는다. |
| `save_config` | `serverId, site` | 해당 서버의 `ServerConfig`를 검증하고 SFTP로 저장한 뒤 `AppConfig`를 돌려준다. |
| `save_plugin_local_path`, `save_download_path` | `path` | 해당 PC 경로만 갱신한다. |
| `get_download_path` | 없음 | 현재 다운로드 경로를 반환한다. |
| `check_connection` | 없음 | SSH 연결 상태를 반환한다. |

## 등록된 Hugo 사이트의 파일 명령 (`file_command.rs`)

### `get_file_tree`
- **Parameters**: none
- **Returns**: `Vec<FileSystemNode>` (tree)
- **Description**: content_paths + hidden_path를 SFTP로 탐색 후 merge된 트리 반환
- **Note**: depth limit 5

### `new_content_for_hugo`
- **Parameters**: `file_path: String`
- **Returns**: `Result<String, String>`
- **Description**: Hugo frontmatter가 포함된 새 컨텐츠 파일 생성

### `move_file_or_folder`
- **Parameters**: `src: String`, `dst: String`
- **Returns**: `Result<(), String>`
- **Description**: 파일/폴더 이동 (SFTP rename + 이미지 이동 + 참조 업데이트)

### `remove_file`
- **Parameters**: `path: String`
- **Returns**: `Result<(), String>`
- **Description**: 파일/폴더 삭제 (recursive, 이미지는 고아로 유지)

### `toggle_hidden_file`
- **Parameters**: `path: String`, `state: bool`
- **Returns**: `Result<(), String>`
- **Description**: content ↔ hidden_content 간 파일 이동 (draft toggle)

### `check_file_hidden`
- **Parameters**: `path: String`
- **Returns**: `bool`
- **Description**: 파일이 hidden_path에 있는지 확인

### `download_remote_files`

원격 경로와 로컬 경로의 쌍을 `items` 배열로 전달한다. 각 항목의 다운로드 성공 여부를 같은 순서로 반환한다.

### `sync_pasted_refs`
- **Parameters**: `file_path: String`, `pasted_text: String`
- **Returns**: `String` (수정된 텍스트)
- **Description**: 붙여넣기 텍스트 내 외부 이미지 참조를 내 디렉토리로 복사 + 링크 수정

---

## SSH Commands (`ssh_command.rs`)

### `start_server`
- **Parameters**: none
- **Returns**: `Result<(), String>`
- **Description**: Hugo dev server 시작 (`nohup hugo server`)

### `kill_server`
- **Parameters**: none
- **Returns**: `Result<(), String>`
- **Description**: Hugo dev server 중지 (`pkill -f`)

### `execute_ssh`
- **Parameters**: `cmd: String`
- **Returns**: `String` (stdout + stderr)
- **Description**: 임의의 SSH 명령 실행 (Terminal popup에서 사용)

---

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

## PTY Commands (`pty_command.rs`)

### `start_pty_cmd`
- **Parameters**: `cols: u32`, `rows: u32`, `on_event: Channel<String>`
- **Returns**: `Result<(), String>`
- **Description**: SSH PTY 세션 시작 (streaming callback으로 출력 전달)

### `write_pty_cmd`
- **Parameters**: `data: String`
- **Returns**: `Result<(), String>`
- **Description**: PTY 세션에 데이터 쓰기

### `resize_pty_cmd`
- **Parameters**: `cols: u32`, `rows: u32`
- **Returns**: `Result<(), String>`
- **Description**: PTY 터미널 크기 변경

### `stop_pty_cmd`
- **Parameters**: none
- **Returns**: `Result<(), String>`
- **Description**: PTY 세션 종료

---

## Plugin Commands (`plugin_command.rs`)

### `list_plugins`
- **Parameters**: `local_path: String`
- **Returns**: `Vec<PluginInfo>`
- **Description**: 로컬 + 서버 플러그인 목록 조회 (병합)

### `install_plugin`
- **Parameters**: `local_path: String`, `name: String`
- **Returns**: `Result<(), String>`
- **Description**: 로컬 플러그인을 서버에 설치 (SFTP 업로드)

### `uninstall_plugin`
- **Parameters**: `name: String`
- **Returns**: `Result<(), String>`
- **Description**: 서버에서 플러그인 제거

### `enable_plugin`
- **Parameters**: `name: String`
- **Returns**: `Result<(), String>`
- **Description**: 플러그인 활성화 (`.disabled` 마커 제거)

### `disable_plugin`
- **Parameters**: `name: String`
- **Returns**: `Result<(), String>`
- **Description**: 플러그인 비활성화 (`.disabled` 마커 생성)

### `run_plugin`
- **Parameters**: `name: String`, `input: String`
- **Returns**: `PluginResult`
- **Description**: 플러그인 실행 — SSH 채널로 NDJSON 양방향 세션을 열고, 플러그인이 emit하는 `progress`/`prompt`는 `plugin:progress`/`plugin:prompt` Tauri 이벤트로 전달. `result` 메시지가 도착하면 그 내용을 반환. (`spawn_blocking`으로 실행되어 main thread 점유하지 않음)

### `respond_to_plugin_prompt`
- **Parameters**: `id: String`, `value: serde_json::Value`
- **Returns**: `Result<(), String>`
- **Description**: 진행 중인 plugin의 prompt 요청에 사용자 응답 전달 — Rust 내부 레지스트리에서 해당 id의 mpsc sender를 찾아 값을 보냄. 실행 중인 plugin이 stdin readline에서 깨어남.

### `register_plugin_cron`
- **Parameters**: `name: String`, `schedule: String`, `entry: String`, `label: String`
- **Returns**: `Result<(), String>`
- **Description**: 플러그인 cron 스케줄 등록 (서버 crontab)

### `unregister_plugin_cron`
- **Parameters**: `name: String`, `label: String`
- **Returns**: `Result<(), String>`
- **Description**: 플러그인 cron 스케줄 해제

### `list_registered_crons`
- **Parameters**: none
- **Returns**: `Vec<String>`
- **Description**: 등록된 모든 cron 스케줄 조회

### `pull_plugin`
- **Parameters**: `local_path: String`, `name: String`
- **Returns**: `Result<(), String>`
- **Description**: 서버 플러그인을 로컬로 동기화

### `open_plugin_in_editor`
- **Parameters**: `local_path: String`, `name: String`
- **Returns**: `Result<(), String>`
- **Description**: 플러그인 디렉토리를 VS Code 또는 기본 에디터로 열기

---

## Tauri Events (Rust → Frontend)

| 이벤트 이름 | Payload 타입 | 발신처 | 용도 |
|---|---|---|---|
| `plugin-hook-action` | `PluginAction` | `emit_hook_actions` (file_service hooks) | hook 플러그인 결과의 후속 action을 frontend에서 처리 |
| `plugin:progress` | `PluginProgress` | `plugin_service::handle_progress` | 실행 중인 플러그인의 진행률 표시 |
| `plugin:prompt` | `PluginPrompt` | `plugin_service::handle_prompt` | 사용자 응답이 필요한 플러그인 모달 표시 |
| `transfer:progress` | `TransferProgress` | `transfer_service::emit_progress` | 파일 업로드/다운로드 진행률 |
