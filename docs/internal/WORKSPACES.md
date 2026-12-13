# 서버별 편집 구조

[사용 방법](../guide/WORKSPACES.md) · [명령 목록](IPC_API.md) · [작업표](../TODO.md) · [innk와의 공동 계획](https://git.dongkim.dev/blog/innk/-/blob/master/docs/plan/README.md)

## 경계와 호출 순서

앱은 한 번에 작업 폴더 하나를 유지한다. 파일 저장 위치와 글 규칙은 독립적이다. 예를 들어 SFTP로 연결한 innk와 로컬 innk에서 작성하는 글은 동일한 프로필을 거친다. 선택한 프로필을 글마다 저장하거나 앱 전체의 기본 형식으로 사용하지 않는다.

| 단계 | 입력과 결과 | 구현 |
| --- | --- | --- |
| CMS-01 구형 설정 | `cms_config.engine` 생략 시 Hugo다. `content_paths`가 있으면 사용하고, 없으면 `content_path` 한 개를 목록으로 해석한다. 알 수 없는 엔진이면 연결을 실패 처리한다. | [SiteEngine과 HugoConfig](../../src-tauri/src/types/config/cms_config.rs) |
| CMS-02 저장소 | `Store::local` 또는 `Store::sftp`로 루트를 결정한다. 파일은 콘텐츠 폴더 기준 상대경로로 연다. 상위 경로, 숨김 파일, 하위 경로의 링크와 Windows 예약 이름은 거부한다. | [Store](../../src-tauri/src/workspace/store.rs) |
| CMS-03 사이트 규칙 | `open_server`가 저장된 사이트를 확인한다. `Layout::resolve`는 명시된 엔진 또는 로컬 TOML을 사용하고 `configured_hugo`는 기존 등록 값을 사용한다. | [서버 연결](../../src-tauri/src/services/workspace_service.rs) · [프로필 선택](../../src-tauri/src/workspace/profile.rs) · [Hugo](../../src-tauri/src/workspace/profile/hugo.rs) · [innk](../../src-tauri/src/workspace/profile/innk.rs) |
| CMS-04 화면 | `workspace_sites` → `workspace_open_server` 또는 `workspace_open_local` → `provideSession` 순으로 연다. 상태는 작업 ID별로 새로 생성한다. 공통 CodeMirror와 탭을 사용한다. | [시작 화면](../../src/workspace/Launcher.svelte) · [앱](../../src/App.svelte) · [화면 상태](../../src/workspace/session.ts) · [편집기](../../src/content/MainContent.svelte) |
| CMS-05 원격 연결 | 서버 ID → 등록 정보 → SFTP 홈의 사이트 설정 → 작업 폴더로 연결한다. 사이트를 변경하거나 저장하는 명령은 편집기가 닫힌 상태에서만 수행한다. | [설정 화면](../../src/sidebar/SettingsPopup.svelte) · [설정 서비스](../../src-tauri/src/services/config_service.rs) · [작업 명령](../../src-tauri/src/commands/workspace_command.rs) |
| CMS-06 글 속성 | `Workspace::create`가 초안을 만든다. 양식은 YAML의 값 범위만 교체하고 원문에 반영한다. 저장할 때 `prepare_save`가 엔진별 조건을 확인한다. | [Workspace](../../src-tauri/src/workspace/mod.rs) · [필드 정의와 편집](../../src/workspace/frontmatter.ts) · [속성 패널](../../src/workspace/Properties.svelte) |
| CMS-07 충돌 | `WorkspaceDocument`의 경로, 원문과 SHA-256 지문을 유지한다. 저장·이동·첨부 직전에 다시 확인한다. 다른 버전이면 `WorkspaceError.conflict`가 참이다. | [IPC 호출](../../src/workspace/api.ts) · [워크스페이스](../../src-tauri/src/workspace/mod.rs) · [SFTP 파일 교체](../../src-tauri/src/sftp_file.rs) |
| CMS-08 이미지와 경로 | `attach`가 이미지 형식을 검사하고 본문 링크를 돌려준다. `image`는 허용된 경로의 이미지 바이트를 data URL로 돌려준다. `move_post`가 글과 첨부를 옮긴다. | [첨부 처리](../../src-tauri/src/workspace/assets.rs) · [이동](../../src-tauri/src/workspace/move_post.rs) · [링크](../../src-tauri/src/workspace/links.rs) · [공통 트리](../../src/workspace/WorkspaceFiles.svelte) · [Hugo 동기화](IMAGE_SYNC.md) |

## CMS-11 · B44 로컬 테스트 패키지

1. [실행 진입점](../../src-tauri/src/main.rs)이 실행 파일 이름을 확인한다. `INN.local.exe`로 실행할 때 테스트 창 제목과 WebView 식별자를 구분한다. [ClientConfig](../../src-tauri/src/types/config/client_config.rs)에서 개인 설정 접근을 차단한다.
2. [서버 연결 서비스](../../src-tauri/src/services/workspace_service.rs)의 `available_sites`가 실행 파일 옆의 `INN.local.json`을 읽는다. [테스트 설정](../../src-tauri/src/local_preview.rs)의 `Manifest::load`는 ID·폴더·포트 중복을 확인한다. 목록의 `preview_url`은 루프백 주소와 포트로 만든다. 이전 선택을 개인 설정에 쓰지 않는다.
3. `open_server`에서 `Manifest::open`이 선택한 사이트 폴더를 확인하고 `Workspace::discover`로 실제 TOML을 읽는다. 표준 편집기와 로컬 파일 처리를 그대로 사용한다. 파일이 없거나 잘못된 경우 오류를 표시한다. 임의 폴더 열기와 개인 SSH 목록 접근은 거부한다.
4. `cargo test --locked --manifest-path src-tauri/Cargo.toml local_preview`로 설정 누락과 잘못된 경로, 동일 상대경로에 대한 서버별 초안 생성을 검사한다. [패키지 검증](https://git.dongkim.dev/blog/innk/-/blob/master/tools/local_preview/check.py)은 준비된 두 서버의 실제 HTTP 응답과 재시작을 검사한다.

## 설정과 세션

1. [ClientConfig](../../src-tauri/src/types/config/client_config.rs)는 PC의 `~/.inn_config.json`에 접속 목록, 마지막 서버 ID, 로컬 경로를 둔다. 최초 조회는 설정을 읽기만 한다. 서버 목록의 이름, ID와 최근 사용 여부만 첫 화면으로 전달한다. 연결 정보를 편집할 때만 설정 창에서 전체 목록을 불러온다.
2. `save_servers`는 PC의 연결 목록만 교체한다. 설정 창의 `switch_server`는 서버 ID로 접속하여 원격 설정을 읽는다. `save_config`는 서버 ID, `cms_config`와 `shortcuts`를 받는다. [ServerConfig](../../src-tauri/src/types/config/server_config.rs)가 원본의 다른 엔진과 추가 필드를 보존하며 선택한 사이트를 갱신한다. 원본 설정 문자열은 비교용으로 Rust에만 보관한다.
3. `workspace_open_server`에는 ID만 전달한다. 등록한 innk는 `innk_config.base_path`에서 `config_path`를 해석한다. `post_password_hash`는 형식을 검사하고 공통 보호 가능 여부만 작업 정보로 보낸다. 원격 Hugo는 `hugo_config.base_path/content`와 기존 섹션, 숨김, 정적 경로를 사용한다.
4. [명령 처리](../../src-tauri/src/commands/workspace_command.rs)는 파일 I/O를 `spawn_blocking`으로 실행한다. 열린 작업을 잠그고 요청 ID와 현재 ID를 비교한 뒤 수행한다. 설정 변경과 열기 명령도 이 잠금을 거친다. `workspace_close`가 기존 작업을 버리고 원격 연결을 정리한다. 이미 닫힌 작업에서 보낸 요청은 새 파일에 쓰이지 않는다.
5. 일반 파일 트리는 [FileTree](../../src/workspace/FileTree.svelte)에서 펼친 폴더를 읽는다. 등록된 Hugo는 [기존 섹션 트리](../../src/sidebar/FileControlSection.svelte)를 사용한다. [hugoTree](../../src/workspace/hugoTree.ts)가 작업별 목록과 요청 순서를 관리한다. 플러그인의 목록 갱신도 해당 트리에 전달한다.

## 글과 이미지 저장

- [편집기](../../src/content/MainContent.svelte)가 편집 버튼으로 열릴 때 [`bodyStart`](../../src/workspace/frontmatter.ts)가 YAML·TOML의 구분선이나 유효한 JSON 객체 뒤의 본문 시작을 찾는다. 두 번 클릭하면 해당 줄로 이동한다. 첨부 후 `imageChange`는 머리말에서 시작하는 선택을 교체하지 않고 본문 시작에 링크를 넣는다. 본문에서 시작한 선택은 해당 범위를 교체한다.
- 먼저 본문을 읽고 지문을 만든다. 편집 중에는 원문의 CRLF 여부를 기억하고 저장 직전에 복원한다. YAML 속성 패널은 주석과 다른 필드를 유지한다. 별칭이나 복합 구조를 안전하게 치환할 수 없으면 원문 편집을 안내한다. Hugo의 TOML·JSON 머리말은 원문으로 다룬다.
- innk는 제목, 날짜 형식, 공개 속성, 시리즈 순서, 보호 설정과 기존 UUID를 확인한다. 새 일반 글은 작성할 때 ID를 생성한다. ID가 없는 기존 글은 첫 저장에서만 추가한다. 서버가 먼저 ID를 추가했다면 다시 읽게 한다. 프로젝트에는 자동 발급하지 않는다.
- 저장 요청은 원문 버전과 편집본을 전달한다. 임시 파일을 완성하고 기존 원문과 다시 비교한다. 로컬에서는 파일 교체를 사용한다. 기존 위치 덮어쓰기를 지원하지 않는 SFTP v3에서는 기존 파일을 임시 보관하고 새 파일을 놓는다. 교체가 실패하면 원본을 복구한다. 이 과정은 여러 번의 원격 요청을 포함하며 서버 간 분산 잠금을 제공하지 않는다.
- 저장 중 추가로 입력한 글자는 저장 응답으로 덮지 않는다. 원격 파일의 동시 변경이나 삭제는 충돌로 분류하고 자동 저장을 중단한다. 통신 오류와 검증 실패는 별도로 표시한다.
- `Layout`은 사이트를 열 때 한 가지 `ImageLayout`을 정한다. Markdown·innk는 `Adjacent`, 로컬 Hugo는 `HugoStatic`, 기존 서버 설정으로 연 Hugo는 `HugoSections`를 사용한다. `attach`와 `image`가 `image_file`에서 같은 저장 위치를 구한다. 확장자와 미리보기 형식은 `image_format`에서 함께 정한다. 링크에 들어가는 경로만 인코딩하며 파일명은 원래 문자를 유지한다.
- 글을 이동할 때 `foo.md`와 `foo/index.md`의 URL 충돌, 기존 파일이나 첨부 폴더, 프로젝트와 일반 글의 구분을 확인한다. 단일 글의 전용 첨부 폴더에 다른 글이 없는지 `check_articles`로 확인한 뒤 함께 옮긴다. `change_links`가 Markdown 파서의 실제 링크와 참조 정의 위치만 바꾼다. 코드 예제, YAML, 너비 속성과 줄바꿈을 보존한다. 오류가 나면 원래 위치로 돌아가며 복구할 수 없으면 오류를 보고한다. `index.md` 묶음은 다른 글을 포함하지 않은 경우에 폴더 단위로 이동한다.
- 등록된 Hugo는 기존 폴더 생성, 숨김, 이동과 [파일 서비스](../../src-tauri/src/services/file_service.rs)의 `after_hugo_save`를 유지한다. 붙여넣기와 수동 저장은 [sync_images](../../src-tauri/src/services/file_service/images.rs)를 공유한다. 자동 저장은 이 후처리와 훅을 건너뛴다. [글 이동과 복구](MOVE_CONTENT_OPTIMIZATION.md)는 원래 경로와 섹션이 생략된 이전 경로를 한 번에 갱신한다. 이미지 참조를 고쳐 다시 쓸 때도 `write_checked`로 본문 충돌을 검사한다. 로컬 Hugo와 innk에서는 이 경로를 사용하지 않는다.

## 검증

앱 저장소 루트에서 실행한다. SFTP 검사는 Python에 `paramiko`가 필요하다. 매 실행마다 임시 홈을 만들며 개발자의 서버 설정 파일을 사용하지 않는다.

```text
npm run check
npm test
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
python tests/loopback_sftp.py
```

- [로컬 테스트](../../src-tauri/tests/workspace.rs)는 글 생성, 경로 제한, 원본 충돌, 첨부와 이동을 검사한다. [속성 테스트](../../tests/frontmatter.test.mjs)는 실제 TypeScript 모듈에서 변경 전후의 문자열을 비교한다.
- [임시 SFTP 서버](../../tests/loopback_sftp.py)가 [파일 교체·복구](../../src-tauri/tests/sftp.rs)와 [서버 전환](../../src-tauri/src/services/workspace_service.rs)의 별도 테스트를 실행한다. 두 서버에서 같은 글 경로를 사용해 설정이나 본문이 섞이는지 확인한다. 글 경로의 공백·`#`과 숨김·이미지 경로를 생략한 Hugo 설정으로도 이동을 확인한다. 폴더에서 두 번째 글의 참조 갱신을 거부하고 첫 글이 복구됐는지 서버가 확인한다. 양쪽 연결을 닫은 뒤에도 원본 폴더에서 이동한 글과 첨부 바이트, 교체 실패 시 복구한 글, 서버별 설정을 다시 검사한다.
- [두 엔진 검사](https://git.dongkim.dev/blog/innk/-/blob/master/tools/check_workspace.py)는 innk 저장소 루트에서 `python tools/check_workspace.py`로 실행한다. [파일 생성 테스트](../../src-tauri/tests/render_sites.rs)로 임시 사이트에 글을 쓰고 실제 Hugo 렌더링과 innk HTTP 응답을 대조한다. 이 검사는 별도 저장소와 실행 파일이 필요하므로 독립 명령으로 실행한다.

## 새로운 엔진을 연결할 때

`SiteEngine`과 사이트 설정 타입, [서버 연결 서비스](../../src-tauri/src/services/workspace_service.rs)에 연결 방법을 추가한다. [프로필](../../src-tauri/src/workspace/profile.rs) 아래 엔진 모듈에서 콘텐츠 위치, 초안, 글·이미지 경로와 저장 검사를 정의한다. 설정 탭과 속성 양식에 필요한 차이를 기록하고 `npm run typeshare`로 타입을 재생성한다. 새 형식을 시작 화면, 공통 탭이나 저장소 구현에서 고르지 않는다. 로컬과 SFTP로 같은 글을 만들고 해당 엔진으로 렌더링하는 회귀 테스트를 추가한다.
