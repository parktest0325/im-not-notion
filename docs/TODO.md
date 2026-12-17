# TODO / Improvement Notes

> 작업 진행 시 이 파일을 업데이트하며 추적합니다.
> TODO에는 유저가 직접 논의한 항목만 기록합니다.

---

## Feature

### [F15] 서버별 Hugo·innk 편집

- [x] **CMS-01~03** 기존 Hugo 설정을 호환하고 서버에 저장한 엔진으로 작성 규칙과 디렉터리를 결정한다.
- [x] **CMS-04~05** 마지막 서버 연결, 로컬 TOML 판별, 작업 전환과 SFTP 글 관리를 구현한다.
- [x] **CMS-06~08** 공통 편집기와 속성 양식, 지문 비교와 충돌 처리, 이미지 첨부와 이동을 검증한다.
- [x] **CMS-09** 플러그인별 지원 엔진을 확인해 호환되는 작업만 연결한다.
- [ ] **CMS-10** 구형 Hugo 사이트에서만 쓰는 섹션·숨김·이미지 처리를 실제 사이트 복사본에서 검토한다.
- [x] **CMS-11 · B44** [Windows 테스트 패키지](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b44.md)에 두 예제 서버와 편집기를 포함한다.
- [x] **CMS-12 · B45** [연결 메뉴와 자동 로그인](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b45.md)으로 SSH와 폴더를 등록·관리한다.
- [x] **CMS-13 · B46** [본문 검색·태그 필터](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b46.md)로 일치한 줄로 이동한다.
- [x] **CMS-14 · B47** [공통 트리](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b47.md)에서 드래그앤드롭, 우클릭 작업과 탭 이동을 처리한다.
- [x] **CMS-15 · B48** [사이트 보기](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b48.md)에서 활성 글의 주소를 연다.
- [x] **CMS-16 · B49** [글 속성과 저장 상태](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b49.md). 중복 편집·저장·이미지 도구 모음을 없애고 하단에 저장 상태와 코드 줄 바꿈을 표시한다.
- [x] **CMS-17 · B50** [VS Code 스타일 편집기](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b50.md)에서 탐색기와 검색을 전환하고, 편집기 전체에 시스템·밝은 테마·어두운 테마를 적용한다.
- [x] **CMS-18 · B51** [현재 글 찾기와 바꾸기](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b51.md). 일치 항목 이동과 개수 표시, 대소문자·단어·정규식 옵션, 선택과 바꾸기를 지원한다.
- [x] **CMS-19 · B52** [현재 코드 블록 편집](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b52.md). 커서가 있는 블록의 구분자만 표시하고 읽기와 편집 사이에 같은 코드 줄을 유지한다.
- [x] **CMS-20 · B53** [원문 캐시와 변경분 저장](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b53.md). [inn-agent](../inn-agent/README.md)로 해시 확인, 변경 구간 적용, 검색, Hugo 섹션 목록과 서버 내부 이미지 복사를 처리한다. [SSH 전송량](../tests/loopback_agent.py)과 [Windows 앱](../tests/windows_agent.py)을 검증한다.
- [x] **CMS-21 · B54** [엔진과 저장소, 연결별 도구 분리](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b54.md). [구현](internal/WORKSPACES.md)과 [명령](internal/IPC_API.md)을 기록하고 [Windows 연결 전환](../tests/windows_capabilities.py)으로 메뉴와 글 속성, 터미널 재실행을 확인한다.

- [x] **CMS-22 · B55** [플러그인과 서버 예약](internal/PLUGIN.md). 엔진별 설치·훅·실행, 고정 예약 ID와 [실제 앱 테스트](../tests/windows_plugins.py)를 추가했다.

- [x] **CMS-23 · B57** [로컬 실행](internal/PLUGIN.md)에서 두 엔진에 설치하고 [실제 검사와 백업 복원](../tests/windows_local_plugins.py)을 검증했다.
- [x] **CMS-24 · B58** [글별 첨부와 이동](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b58.md)을 설정 파일과 SSH Hugo에 적용하고 [경로와 롤백](../src-tauri/tests/workspace.rs)을 검증했다.
- [x] **CMS-25 · B59** [이미지 편집](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b59.md)에서 대체 문구·설명·정렬·크기·교체·제거를 지원하고 [사용 위치와 실행 취소](../tests/windows_inserts.py)를 검사했다.
- [x] **CMS-26 · B60** [이모지와 특수문자](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b60.md)에 한글·영문 검색, 최근 사용, 즐겨찾기와 [코드 밖 자동완성](../src/content/characterCompletion.ts)을 연결했다.
- [x] **CMS-27 · B61** [본문 미니맵](guide/WORKSPACES.md#본문-미니맵)에서 클릭·드래그·휠·키보드 이동, 접힌 코드, 이미지와 테마 전환을 [Windows 앱](../tests/windows_minimap.py)으로 검증했다.
- [x] **CMS-28 · B62** [원격 테스트 배포](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b62.md)에서 두 엔진의 에이전트와 SFTP 편집, 이동과 저장 충돌을 확인했다.
- [x] **CMS-29 · B63** [같은 SSH 계정의 여러 블로그](guide/WORKSPACES.md#같은-계정에서-블로그-전환)를 연결별 설정 폴더로 분리하고 [실제 앱 재시작](../tests/windows_multisite.py)을 검증했다.
- [x] **CMS-30 · B64** [커서 아래 이모지 창](guide/WORKSPACES.md#이모지와-특수문자)의 위치와 입력 복귀를 [Windows 앱에서 검증](../tests/windows_dialogs.py)했다.
- [x] **CMS-31 · B65** [저장·삭제와 도구 창](guide/WORKSPACES.md#저장과-삭제-확인)을 통일하고 [자동 저장, 취소, 원본 충돌, 연결 전환과 닫기](../tests/windows_dialogs.py)를 검증했다.
- [x] **CMS-32 · B66** [이모지 미리보기와 시작 탭](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b66.md)을 구현하고 [자동 저장, 선택 영역 복구와 앱 재시작](../tests/windows_inserts.py)을 검사했다.
- [x] **CMS-33 · B67** [작업 탭과 밝은 화면·어두운 화면](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b67.md) · [탭 전환·PTY 종료](../tests/windows_capabilities.py)
- [x] **CMS-34 · B68** [연결을 유지하는 원격 사이트 설정](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b68.md) · [inspect_without_detaching](../tests/windows_multisite.py)
- [x] **CMS-35 · B69** [숨기기 버튼과 글 목록의 공개 상태](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b69.md) · [실제 공개 응답](../tests/windows_visibility.py)
- [x] **CMS-36 · B70** [선택한 블로그 서버만 재시작하기](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b70.md) · [INN 버튼](../tests/windows_restart.py)
- [x] **CMS-37 · B71** [플러그인 원본과 설치본 동기화](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b71.md) · [변경 중단·양방향 복사](../tests/windows_plugins.py)
- [x] **CMS-38 · B72** [사이트별 테마 배포와 복구](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b72.md) · [Windows 양쪽 엔진](../tests/windows_deploy_theme.py)
- [x] **CMS-39 · B73** [Wayback 페이지 보관과 관리](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b73.md) · [Windows 실행](../tests/windows_wayback.py)
- [x] **CMS-40 · B74** [INN에서 방문 지도와 IP별 기록 보기](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b74.md) · [통계 화면](../tests/windows_visits.py)
- [x] **CMS-41 · B75** [서버 위치와 방문 지도 경로 재생](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b75.md) · [지도](../src/visits/VisitMap.svelte) · [좌표와 휠](../tests/visit-map.test.mjs) · [실제 앱](../tests/windows_visits.py)
- [x] **CMS-42 · B76** [디버그 빌드 아이콘](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b76.md) · [실행 파일](../src-tauri/build.rs) · [창](../src-tauri/src/main.rs) · [두 빌드 비교](../tests/windows_icons.py)
- [x] **CMS-43 · B77** [폴더 펼치기와 접기](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b77.md) · [선택 처리](../src/sidebar/TreeNode.svelte) · [목록과 섹션 글 검사](../tests/content-tree.test.mjs) · [실제 앱](../tests/windows_editor.py)
- [x] **CMS-44 · B78** [열린 도구 탭 표시](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b78.md) · [버튼](../src/sidebar/Buttons.svelte) · [테마별 색](../src/styles.css) · [실제 앱 검사](../tests/windows_capabilities.py)
- [x] **CMS-45 · B79** [비밀번호와 보호 표시](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b79.md) · [자물쇠](../src/topbar/PostProtection.svelte) · [엔진](../src-tauri/src/workspace/profile/innk.rs) · [저장 및 전송](../tests/windows_agent.py)
- [x] **CMS-46 · B80** [공개·숨김·초안 선택](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b80.md) · [선택 메뉴](../src/topbar/PostVisibility.svelte) · [검증](../tests/windows_visibility.py)
- [x] **CMS-47 · B83** [공개 범위 순환과 잠금 종류 선택](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b83.md) · [우클릭 메뉴](../src/topbar/PostAction.svelte) · [목록과 검색](../src/sidebar/PostLabel.svelte) · [실제 앱 검사](../tests/windows_visibility.py)
- [x] **CMS-48 · B85** [Windows SSH 키 교환](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b85.md) · [빌드 설정](../.cargo/config.toml) · [연결과 지원 방식 검사](../src-tauri/src/services/ssh_service.rs)
- [x] **CMS-49 · B88** [innk 이미지 붙여넣기와 이동·삭제](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b88.md) · [첨부 관리](../src-tauri/src/workspace/assets.rs) · [저장소와 복원](../src-tauri/tests/workspace.rs) · [Windows 앱](../tests/windows_attachments.py)

[사용법](guide/WORKSPACES.md) · [구현 파일과 테스트](internal/WORKSPACES.md) · [공동 작업표](https://git.dongkim.dev/blog/innk/-/blob/master/docs/plan/im-not-notion.md)

여기부터는 이전 Hugo 중심의 작업 기록이다. 변경된 연결 및 파일 저장 명령은 [현재 IPC 목록](internal/IPC_API.md)을 기준으로 한다.

### [F1] Hugo Auto Setup — New Site / Connect Existing
- **상태**: 완료

SSH 설정 완료 후 Setup 화면에서 2가지 선택지 제공:

#### UI 위치
SettingsPopup > Hugo 탭 안에 Quick Setup 영역으로 배치
```
SettingsPopup
├── [SSH 탭]          ← SSH 설정 입력 (기존과 동일)
├── [Hugo 탭]
│   ├── Quick Setup 영역
│   │   ├── [New Site]           ← Hugo 설치 + 사이트 생성
│   │   └── [Connect Existing]   ← 기존 사이트 경로 입력
│   └── Config 필드들            ← base_path, content_path 등
│       (Quick Setup 완료 시 자동으로 채워짐, 수동 편집도 가능)
│
└── 하단 버튼: [Save] [Cancel]
```

#### 사용 전제조건
- 서버에 SSH 접속 가능한 계정만 있으면 됨
- sudo 불필요 (Hugo는 `~/.local/bin/`에 설치, 사이트는 `~/` 하위)
- `curl`, `tar`는 거의 모든 리눅스에 기본 설치됨
- `git`은 테마 설치 시 필요 → 없으면 경고만 표시, 진행은 가능

#### New Site 버튼
서버에 Hugo를 설치하고 새 사이트를 생성하여 im-not-notion에 연결
```
[New Site] 클릭
  → 사전 체크: curl, tar, git 존재 여부 확인 (git 없으면 경고만)
  → which hugo (설치 확인)
  → 없으면:
      uname -s, uname -m → OS/아키텍처 감지
      GitHub API로 최신 릴리즈 버전 조회
      curl -L로 바이너리 다운로드 + tar 압축 해제
      ~/.local/bin/hugo 에 배치
      hugo version 으로 설치 확인
  → 사이트 이름 생성 (그리스 알파벳 순차)
  → hugo new site ~/{name}
  → config 필드 자동 채움 (base_path, content_path, hugo_cmd_path 등)
  → 유저가 Save 클릭하면 저장
```

#### 사이트 이름 생성 규칙
그리스 알파벳 24개를 순서대로 순회하며, 한 사이클 끝나면 suffix 증가:
```
alpha → beta → gamma → ... → omega          (suffix 없음)
→ alpha-1 → beta-1 → gamma-1 → ... → omega-1  (suffix -1)
→ alpha-2 → beta-2 → gamma-2 → ... → omega-2  (suffix -2)
→ ...
```
서버 홈 디렉토리에서 첫 번째로 존재하지 않는 이름을 선택.

#### Connect Existing 버튼
기존 Hugo 프로젝트를 im-not-notion에 연결
```
SSH 연결 완료
  → 유저가 기존 Hugo 프로젝트 경로 입력 (e.g., ~/my-blog)
  → 경로 유효성 검증 (config.toml/hugo.toml 존재 확인)
  → Hugo 바이너리 설치 여부도 체크 (서버 재설치 등 대비)
  → config 자동 저장
  → 완료 → 메인 화면 전환
```

#### 결정된 사항
- [x] UI 위치: SettingsPopup > Hugo 탭 > Quick Setup 영역
- [x] 사이트 이름: 그리스 알파벳 순차 순회 + 사이클마다 suffix 증가
- [x] Hugo 설치: 공식 바이너리 직접 다운로드 (sudo 불필요, `~/.local/bin/`)
- [x] 사용 전제조건: SSH 접속 가능한 계정만 있으면 됨

#### 진행률 표시
Quick Setup 버튼 영역을 인라인 단계 목록으로 교체 (별도 창 없음):
```
[New Site] 클릭 후 (버튼 자리에):
┌─ Quick Setup ──────────────┐
│  ✓ curl, tar 확인           │
│  ✓ Hugo 설치 완료            │
│  ⏳ 사이트 생성 중...         │
│  ○ config 설정              │
└────────────────────────────┘
```
- 진행 중 Save/Cancel 비활성화
- 완료 시 아래 config 필드에 값 자동 채움

#### 미결 사항
(없음)

---

### [F2] SSH 세션 재사용 — 중복 연결 방지
- **상태**: 완료

현재 `connect_ssh`가 호출될 때마다 새 TCP 연결을 생성함.
`load_config`, `save_config` 등에서 반복 호출되어 짧은 시간에 다수의 SSH 연결이 발생.
Synology NAS 등에서 브루트포스 공격으로 오탐하여 IP 차단되는 문제.

#### 해결 방향
- 기존 세션이 살아있으면 `connect_ssh`를 건너뛰기
- `SSH_CLIENT`에 세션이 있고, 아직 유효한지 체크 후 재사용
- 세션이 끊어졌을 때만 재연결

---

### [F3] 토스트 알림
- **상태**: 완료

에러/성공 토스트 알림. 우측 하단에 3초간 표시 후 자동 소멸. 클릭 시 즉시 닫기.
- Toast store (`stores.ts`) + `addToast(message, type)` 헬퍼
- `Toast.svelte` 컴포넌트 (fly 트랜지션, error/success/info 색상)
- 에러 토스트 14건, 성공 토스트 9건 적용

---

### [F4] 코드 리팩토링
- **상태**: 완료 (S5 검색 미구현 제외)

---

#### 구조적 문제 (Architecture)

**[F4-A1] file_command thin wrapper화 — ✅ 완료**
- `file_command.rs` 230줄 → 52줄 (setup_command.rs와 동일 패턴)
- 비즈니스 로직(sftp_and_config, try_both, find_unique_path, path_exists 등) → `file_service.rs`로 이동
- 고수준 Hugo 함수 9개 추가: build_file_tree, read_content, write_content, write_image, create_content, remove_content, move_content, toggle_hidden, check_hidden
- `services/mod.rs` re-export 전부 제거, 직접 모듈 import로 변경

**[F4-A2] pty_service 역방향 의존 제거 — ✅ 완료**
- `pty_service`에서 `config_service::get_app_config()` 의존 제거
- `start_pty(cols, rows)` → `start_pty(host, port, username, password, cols, rows)` 파라미터 주입
- `pty_command`에서 config 추출 후 전달 (command → service 정방향)

**[F4-A3] get_server_home_path → ssh_service 이동 — ✅ 완료**
- SSH 유틸리티 함수를 config_service에서 ssh_service로 이동
- config_service import를 re-export 대신 직접 모듈 경로로 변경
- setup_service import 경로 변경

**[F4-A4] Frontend/Backend 타입 자동 동기화 (typeshare) — ✅ 완료**
- `typeshare` 크레이트 + CLI 도입, Rust 타입에 `#[typeshare]` 어트리뷰트 추가
- 대상: SshConfig, HugoConfig, CmsConfig, AppConfig, FileSystemNode, NodeType, PrerequisiteResult
- `src/types/generated.ts` 자동 생성, `setting.ts`는 re-export + createDefault* 헬퍼만 유지
- `serde(default)` 필드→구조체 레벨 이동 (typeshare optional 필드 문제 해결)
- FileSystemNode.children: `#[typeshare(serialized_as = "Vec<FileSystemNode>")]`로 IndexMap→Vec 매핑
- TreeNode.svelte: `NodeType` enum import, 문자열 비교 → enum 비교로 변경
- SettingsPopup.svelte: `asFields()` 캐스트 헬퍼 추가 (DynamicField Record 호환)
- `npm run typeshare`로 Rust 타입 변경 시 TypeScript 자동 재생성

**[F4-A5] GLOBAL_FUNCTIONS context 분리 — ✅ 완료**
- `src/context.ts` 신규 생성 (GLOBAL_FUNCTIONS symbol + GlobalFunctions interface)
- `stores.ts`에서 context 섹션 제거 (상태 + 토스트만 남음)
- App.svelte, TopBar.svelte, TreeNode.svelte, FileControlSection.svelte import 경로 변경

---

#### 코드 레벨 — Backend (Rust)

**[F4-R1] channel+execute 보일러플레이트 — ✅ 완료**
- `setup_service.rs`에 `run_ssh(cmd)` 헬퍼 추출, 20+ 반복 → 1줄 호출

**[F4-R2] sftp+hugo_config 보일러플레이트 — ✅ 완료**
- `sftp_and_config()` 헬퍼 추출, 9개 함수에서 2줄 → 1줄 (A1에서 file_service.rs로 이동)

**[F4-R3] dual-path 반복 패턴 — ✅ 완료**
- `try_both()` 제네릭 헬퍼 추출 (A1에서 file_service.rs로 이동)
- `remove_file` 16줄→4줄, `move_file_or_folder` 18줄→5줄

**[F4-R4] get_home_path 중복 — ✅ 완료**
- `get_server_home_path()`를 `pub`으로 변경 (A3에서 ssh_service.rs로 이동)
- `setup_service`에서 `echo $HOME` 3번 반복 제거, 기존 함수 재사용

**[F4-R5] kill_server 취약 — ✅ 완료**
- `ps/grep/awk` 파이프라인 → `pkill -f` 교체, 2채널→1채널

**[F4-R6] get_file_content/save_file_content 경로 — ✅ 완료**
- MainContent.svelte: `fullFilePath` → `relativeFilePath`로 변경 (invoke 호출 + 더블클릭 가드), `fullFilePath` import 제거
- file_service.rs: `/content/` 하드코딩 → `content_abs()` + `hidden_abs()` fallback (`or_else` 패턴)
- `save_file_image`과 동일한 `relativeFilePath` 기반 패턴으로 통일

**[F4-R7] get_file_list_() 이름 — ✅ 완료**
- `get_file_list_()` → `get_file_tree()` (backend + frontend 모두 변경)

**[F4-R8] depth 5 하드코딩 — ✅ 완료**
- `FILE_TREE_MAX_DEPTH` 상수 추출

---

#### 코드 레벨 — Frontend (Svelte)

**[F4-S1] console.log 잔류 — ✅ 완료**
- 10개 제거: TreeNode(7), FileControlSection(1), TopBar(1), RebootPopup(1)

**[F4-S2] commented-out 코드 — ✅ 완료**
- TreeNode: trashcan invoke 주석 제거
- TopBar: onMount 블록 10줄 제거, checkHidden guard 주석 제거

**[F4-S3] 미사용 변수 — ✅ 완료**
- TopBar: `let config: AppConfig`, `import { onMount }`, `import type { AppConfig }` 제거

**[F4-S4] class 바인딩 과다 — ✅ 완료**
- TopBar: 16개 `class:` 디렉티브 → `btn-visible`/`btn-hidden` CSS 클래스 2개 (`@apply`)

**[F4-S5] 검색 미구현 (LOW)**
- `FileControlSection.svelte` — searchFiles 빈 함수, UI는 존재

---

### [B1] 파일 이동/숨김 토글 시 대상 경로 중복 체크 누락
- **상태**: 완료

hidden 파일을 이동할 때 content 경로에 동일한 이름이 있어도 에러 없이 이동되는 버그.
`move_content`가 `try_both`로 content 실패 → hidden 시도하는데, hidden 쪽에는 중복이 없어서 성공.
`toggle_hidden`도 동일한 위험 (대상 경로에 이미 파일 존재 시 덮어쓸 수 있음).

- `move_content`: 이동 전 `path_exists()` (content+hidden 양쪽) 체크 추가
- `toggle_hidden`: 이동 전 `sftp.stat(dst)` 체크 추가

---

### [F5] 문서 작성
- **상태**: 완료

문서 구조 개편 완료:
- [x] docs/ 폴더 구조 재구성 (guide/ + internal/)
- [x] ARCHITECTURE.md + PROJECT_STRUCTURE.md 병합 → internal/ARCHITECTURE.md
- [x] IPC_API.md 전체 커맨드 업데이트 (45개)
- [x] GETTING_STARTED.md 신규 작성
- [x] README 인덱스 갱신

---

### [F6] Git Autosquash 테스트
- **상태**: 대기

`plugins/git-autosquash` 플러그인 실제 서버 환경에서 테스트.
- [ ] Manual trigger (since/until 날짜 지정) 테스트
- [ ] Cron trigger (지난달 자동 squash) 테스트
- [ ] 최신 커밋 이후에도 커밋이 있는 경우 (rebase 경로) 테스트
- [ ] force-with-lease push 테스트

---

### [F7] Hugo 커스텀 테마 제작 (im-not-notion-theme)
- **상태**: 완료

`inn-plugins/deploy-theme/im-not-notion-theme/` 에 Hugo 테마 구현.

#### Blog 섹션 — HugoBook 스타일
- 왼쪽 사이드바 폴더 트리 (재귀, `_index.md` weight 정렬)
- 접기/펼치기 토글 (기본 접힘, 현재 경로 자동 펼침)
- **깊이별 색상 가이드 라인**: `mod depth 4` 로 accent/cyan/magenta/green 순환 (무한 depth 대응)
- 깊이별 폰트 크기 감소, hover 시 가이드 라인 강조
- 오른쪽 TOC (Table of Contents)
- 코드 하이라이팅 (Chroma, dracula 테마)
- 이전/다음 글 네비게이션
- 모바일 반응형 (사이드바 토글)

#### Projects 섹션 — 사이버펑크 카드
- 네온 글로우 보더 + hover 글리치 효과 (다크모드)
- 스캔라인 오버레이, 크로매틱 어버레이션
- 모달 팝업 (카드 클릭 → 상세 정보 + 기술 스택 + 링크)
- 태그 필터링 (JS data attribute)
- 상태 인디케이터 (active/completed/archived)
- Front matter: `technologies`, `status`, `links` (blog/showcase/demo/github)

#### 홈페이지
- Hero 섹션 (글리치 타이틀, 타이핑 커서)
- About 섹션 (아바타, 바이오, 소셜 링크)
- Featured Projects (카드 그리드 + 모달)
- Site Stats (빌드타임 통계 + GoatCounter 방문자 수)
- Recent Posts 리스트

#### 통합 기능
- **다크/라이트 모드**: `[data-theme]` CSS 변수 + localStorage
- **GoatCounter**: 푸터 페이지뷰 + 홈페이지 총 방문자
- **Giscus 댓글**: 블로그 글 + 방명록 페이지 (사이트 테마 자동 동기화)
- **방명록**: `/guestbook/` 별도 페이지 (nav 메뉴)
- **반응형**: 768px/1100px breakpoints

#### exampleSite
- 26개 블로그 글 (depth 4, game-dev/security/os-dev)
- 3개 프로젝트 (game-engine/ctf-toolkit/micro-os)
- `hugo.toml` 전체 설정 옵션 문서화 (주석 + placeholder)

---

### [F8] AI 크롤링 플러그인
- **상태**: 대기

AI를 활용한 웹 크롤링 플러그인.

---

### [F9] AI 문서 작성 보조 플러그인
- **상태**: 대기

AI를 활용한 문서 작성 보조 플러그인.

---

### [F12] deploy-theme 플러그인
- **상태**: 완료

`inn-plugins/deploy-theme/` — 테마 + 데모 콘텐츠를 Hugo 사이트에 배포.

- 테마 배포: `shutil.rmtree` 후 clean overwrite
- 콘텐츠 배포: rename 방식 (`_old` → copy new → delete old)
- `hugo.toml` 패치: theme 설정 + Blog/Projects/Guestbook 메뉴 자동 추가
- `content_paths` 서버 config 자동 업데이트
- 트리거: manual (`deploy_content` boolean 입력)

---

### [F13] 플러그인 싱크 tar 최적화
- **상태**: 완료

플러그인 install/pull을 파일별 SFTP → tar 기반 벌크 전송으로 변경.
257개 파일 개별 전송 → 1개 tar.gz 파일로 전환.

- `install_plugin()`: 로컬 tar.gz 생성 → SFTP 업로드 → 서버에서 추출
- `pull_plugin()`: 서버에서 tar.gz 생성 → SFTP 다운로드 → 로컬 추출
- 추가 크레이트: `flate2`, `tar`, `walkdir`
- 기존 `upload_dir_recursive`, `download_dir_recursive` 제거

---

### [F14] 섹션 아코디언 UI
- **상태**: 완료

`FileControlSection.svelte` 사이드바 섹션 표시 개선.

- 섹션 헤더 항상 표시 (flex-shrink: 0)
- 한 번에 하나의 섹션만 열림
- 열린 섹션이 남은 공간 100% 사용 + 내부 스크롤
- 첫 번째 섹션 자동 열림 (최초 1회만)
- 클릭으로 접기/펼치기 토글

---

### [F11] move_content SFTP 최적화

**완료** · CMS-08 / B43

- [x] 각 글의 참조 변환과 이미지 복사를 한 번의 본문 처리로 통합했다. 충돌 확인용 원문 비교는 유지한다.
- [x] `rebase_images`로 경로 변환을 분리하고 등록된 Hugo 서버의 붙여넣기와 저장에서 동기화 코드를 공유한다.
- [x] 같은 폴더 안에서 이름만 바꾸면 부모 폴더 조회를 생략한다.
- [x] 임시 SFTP 서버에서 두 번째 파일의 저장을 거부해 첫 번째 파일의 참조와 이동된 경로가 복구되는지 검사한다.

[구현과 검증](./internal/MOVE_CONTENT_OPTIMIZATION.md)

---

### [F10] 파일 업로드 액션
- **상태**: 대기

플러그인 액션에 `upload_files` 타입 추가 (클라이언트→서버).
- 파비콘/로고 등 Hugo 사이트 리소스 업로드
- 백업 복원 (restore)
- `download_files`의 반대 방향, 대칭 구조

---

## 작업 이력

| Date | ID | Action | Note |
|------|----|--------|------|
| 2026-02-19 | - | Initial docs creation | Project structure, architecture, API, TODO 문서화 |
| 2026-02-19 | F1 | Feature 논의 | Hugo Auto Setup (New Site / Connect Existing) 흐름 정리 |
| 2026-02-19 | F1 | UI/이름 확정 | Hugo 탭 내 Quick Setup 영역, 그리스 알파벳 순차 순회 이름 |
| 2026-02-19 | F1 | 설치/전제조건 확정 | 공식 바이너리 설치, SSH 계정만 있으면 됨, sudo 불필요 |
| 2026-02-19 | F1 | 진행률 확정 | 인라인 단계 목록, 별도 창 없음 |
| 2026-02-19 | F2 | 완료 | connect_ssh 세션 재사용, save 시만 reconnect_ssh 강제 재연결 |
| 2026-02-19 | F3 | 등록 | 에러 토스트 알림 (3초 후 자동 사라짐) |
| 2026-02-19 | F3 | 완료 | 에러 14건 + 성공 9건 토스트 적용, 영어 메시지 |
| 2026-02-19 | F4 | 상세 작성 | 구조 5건 (A1-A5) + 백엔드 8건 (R1-R8) + 프론트 5건 (S1-S5) |
| 2026-02-19 | F5 | 등록 | 플러그인 기능 (상세 미정) |
| 2026-02-19 | F4-S | 완료 | 프론트엔드 S1-S4 수정 (console.log 10개 제거, 주석코드 제거, 미사용 변수 제거, class 간소화) |
| 2026-02-19 | F4-R | 완료 | 백엔드 R1-R5,R7-R8 수정 (run_ssh 헬퍼, sftp_and_config 헬퍼, try_both 헬퍼, home_path 재사용, pkill, 함수명 변경, 상수 추출) |
| 2026-02-19 | F4-A | 완료 | 구조적 리팩토링 A1-A3,A5 (file_command thin wrapper화, pty_service 역방향 의존 제거, get_server_home_path ssh_service 이동, context.ts 분리) |
| 2026-02-19 | F4-A4 | 완료 | typeshare 도입 (Rust→TS 타입 자동 생성, generated.ts, serde(default) 구조체 레벨 이동, NodeType enum 적용) |
| 2026-02-19 | F4-R6 | 완료 | 파일 경로 통일 (fullFilePath→relativeFilePath, /content/ 하드코딩→content_abs()/hidden_abs()) |
| 2026-02-19 | B1 | 완료 | 파일 이동/숨김 토글 대상 경로 중복 체크 (move_content + toggle_hidden) |
| 2026-02-22 | - | 완료 | 이미지 관리 재구현 (IMAGE_SYNC.md 명세 기반, sync_images_on_save/move/paste 재작성) |
| 2026-02-22 | - | 완료 | 텍스트 붙여넣기 시 이미지 동기화 (sync_pasted_refs, preventDefault 방식) |
| 2026-02-22 | - | 완료 | verify/fix-image-link 플러그인 재작성 (v1.0.0, 5개 카테고리, collapsible 출력) |
| 2026-02-22 | - | 완료 | 플러그인 호환성 수정 (blog-backup, git-autosquash, git-autopush config 경로) |
| 2026-02-22 | F5 | 완료 | 문서 구조 개편 (docs/tmp/ → docs/, README 인덱스, IMAGE_SYNC 보강) |
| 2026-02-22 | F6-F9 | 등록 | TODO 업데이트 (autosquash 테스트, hugo 테마, AI 플러그인 2종) |
| 2026-02-22 | F7 | 완료 | Hugo 커스텀 테마 (blog sidebar + cyberpunk projects + homepage + dark/light) |
| 2026-02-22 | F7 | 완료 | 테마 추가기능: GoatCounter, Giscus 댓글, 방명록, About 섹션, 반응형 |
| 2026-02-22 | F7 | 완료 | exampleSite: 26개 블로그 글 (depth 4) + 3개 프로젝트 + hugo.toml 문서화 |
| 2026-02-22 | F12 | 완료 | deploy-theme 플러그인 (테마+콘텐츠 배포, hugo.toml 패치, Guestbook 메뉴) |
| 2026-02-22 | F13 | 완료 | 플러그인 싱크 tar 최적화 (flate2+tar+walkdir, 파일별 SFTP→벌크 전송) |
| 2026-02-22 | F14 | 완료 | 섹션 아코디언 UI (항상 표시 헤더, 하나만 열림, 내부 스크롤) |
| 2026-02-22 | - | 완료 | 플러그인 업로드 시 기존 폴더 클리어 후 업로드 |
| 2026-02-22 | - | 버전 | 1.0.1 → 1.1.0 (Cargo.toml, tauri.conf.json, docs/README.md) |
