# 서버별 편집 구조

[사용 방법](../guide/WORKSPACES.md) · [명령 목록](IPC_API.md) · [작업표](../TODO.md) · [innk와의 공동 계획](https://git.dongkim.dev/blog/innk/-/blob/master/docs/plan/README.md)

## 경계와 호출 순서

앱은 한 번에 작업 폴더 하나를 유지한다. 파일 저장 위치와 글 규칙은 독립적이다. 예를 들어 SFTP로 연결한 innk와 로컬 innk에서 작성하는 글은 동일한 프로필을 거친다. 선택한 프로필을 글마다 저장하거나 앱 전체의 기본 형식으로 사용하지 않는다.

| 단계 | 입력과 결과 | 구현 |
| --- | --- | --- |
| CMS-01 구형 설정 | `cms_config.engine` 생략 시 Hugo다. `content_paths`가 있으면 사용하고, 없으면 `content_path` 한 개를 목록으로 해석한다. 알 수 없는 엔진이면 연결을 실패 처리한다. | [SiteEngine과 HugoConfig](../../src-tauri/src/types/config/cms_config.rs) |
| CMS-02 저장소 | `Store::local` 또는 `Store::ssh`가 연 `Store::sftp`로 루트를 결정한다. 파일은 콘텐츠 폴더 기준 상대경로로 연다. 상위 경로, 숨김 파일, 하위 경로의 링크와 Windows 예약 이름은 거부한다. | [Store](../../src-tauri/src/workspace/store.rs) |
| CMS-03 사이트 규칙 | `open_server`가 저장된 사이트를 확인한다. `Layout::resolve`는 명시된 엔진 또는 로컬 TOML을 사용하고 `configured_hugo`는 기존 등록 값을 사용한다. | [서버 연결](../../src-tauri/src/services/workspace_service.rs) · [프로필 선택](../../src-tauri/src/workspace/profile.rs) · [Hugo](../../src-tauri/src/workspace/profile/hugo.rs) · [innk](../../src-tauri/src/workspace/profile/innk.rs) |
| CMS-04 화면 | `workspace_sites` → `workspace_open_server` → `provideSession` 순으로 연다. 작업마다 세션을 구분하고 CodeMirror와 탭을 공유한다. | [연결 처리](../../src/workspace/WorkspaceHost.svelte) · [앱](../../src/App.svelte) · [세션](../../src/workspace/session.ts) · [편집기](../../src/content/MainContent.svelte) |
| CMS-05 원격 연결 | 서버 ID → 등록 정보 → SFTP 홈의 사이트 설정 → 작업 폴더로 연결한다. 사이트를 변경하거나 저장하는 명령은 편집기가 닫힌 상태에서만 수행한다. | [설정 화면](../../src/sidebar/SettingsPopup.svelte) · [설정 서비스](../../src-tauri/src/services/config_service.rs) · [작업 명령](../../src-tauri/src/commands/workspace_command.rs) |
| CMS-06 글 속성 | `Workspace::create`가 초안을 만든다. 양식은 YAML의 값 범위만 교체하고 원문에 반영한다. 저장할 때 `prepare_save`가 엔진별 조건을 확인한다. | [Workspace](../../src-tauri/src/workspace/mod.rs) · [필드 정의와 편집](../../src/workspace/frontmatter.ts) · [속성 패널](../../src/workspace/Properties.svelte) |
| CMS-07 충돌 | `WorkspaceDocument`의 경로, 원문과 SHA-256 지문을 유지한다. 저장·이동·첨부 직전에 다시 확인한다. 다른 버전이면 `WorkspaceError.conflict`가 참이다. | [IPC 호출](../../src/workspace/api.ts) · [워크스페이스](../../src-tauri/src/workspace/mod.rs) · [SFTP 파일 교체](../../src-tauri/src/sftp_file.rs) |
| CMS-08 이미지와 경로 | `attach`가 이미지 형식을 검사하고 본문 링크를 돌려준다. `image`는 허용된 경로의 이미지 바이트를 data URL로 돌려준다. `move_post`가 글과 첨부를 옮긴다. | [첨부 처리](../../src-tauri/src/workspace/assets.rs) · [이동](../../src-tauri/src/workspace/move_post.rs) · [링크](../../src-tauri/src/workspace/links.rs) · [공통 트리](../../src/workspace/contentTree.ts) · [Hugo 동기화](IMAGE_SYNC.md) |

## CMS-11 · B44 로컬 테스트 패키지

[실행 진입점](../../src-tauri/src/main.rs)은 `INN.local.exe`에 독립된 창 제목과 WebView 식별자를 부여한다. [ClientConfig](../../src-tauri/src/types/config/client_config.rs)는 실행 파일 옆 `INN.local.client.json`에 연결 목록과 최근 성공 ID를 보관한다. 첫 실행 시 [initial_client](../../src-tauri/src/local_preview.rs)가 `INN.local.json`을 읽는다. `Manifest::load`는 ID·폴더·포트 중복을 확인하고 `into_client`는 두 예제를 일반 `ServerEntry`로 만든다. 기본 연결은 innk다. 이후 사용자가 수정하거나 삭제한 목록은 유지된다. [패키지 검증](https://git.dongkim.dev/blog/innk/-/blob/master/tools/local_preview/check.py)에서 두 서버의 HTTP 응답과 재시작을 확인한다.

## CMS-12 · B45 연결과 자동 로그인

- [WorkspaceHost.connect](../../src/workspace/WorkspaceHost.svelte)는 [chooseConnection](../../src/workspace/connections.ts)으로 최근 성공 ID나 명시적으로 고른 ID를 찾는다. [메뉴](../../src/workspace/ConnectionMenu.svelte)에 테스트용 분기를 두지 않는다.
- [설정 창](../../src/sidebar/SettingsPopup.svelte)의 [연결 정보](../../src/workspace/ConnectionFields.svelte)에서 `local`이 있으면 루트·설정 파일·포트·단축키를 사용한다. 없으면 기존 SSH 설정을 사용한다. 조회만 하고 닫으면 작업을 유지한다. 변경 직전 `prepareChange`와 `releaseWorkspace`가 미저장 상태를 확인한다.
- [open_server](../../src-tauri/src/services/workspace_service.rs)는 로컬 `Workspace::discover` 또는 SSH 사이트 연결을 마친 뒤 [remember_workspace](../../src-tauri/src/services/config_service.rs)를 호출한다. 사이트 탭의 일시 접속과 최근 성공 ID를 따로 관리한다. 실패하면 재시도와 연결 관리가 가능하다. [메뉴 선택 테스트](../../tests/connections.test.mjs)와 [두 종류의 실행 파일 재시작 테스트](../../tests/loopback_sftp.py)를 참조한다.

## CMS-13 · B46 편집기 검색과 태그

[doSearch와 refreshTagFilter](../../src/sidebar/FileControlSection.svelte)가 문구·태그·AND 여부를 [workspace_search](../../src-tauri/src/commands/workspace_command.rs)에 전달한다. [Workspace::search](../../src-tauri/src/workspace/search.rs)는 에이전트가 활성화되면 원격에서, 로컬과 기본 SSH innk에서는 직접 Markdown을 읽는다. [Filter::collect와 front_tags](../../inn-agent/src/search.rs)가 문구와 머리말의 태그 조건을 공유한다. 에이전트를 쓰지 않는 SSH Hugo는 기존 검색 명령을 시도하고 실행할 수 없으면 SFTP로 검색한다. `pathsWithParents`와 `filterTree`가 일치한 경로의 상위 폴더를 살리고 `gotoLine`이 미리보기나 편집기에서 일치한 줄로 이동한다. 결과가 늦게 도착해도 최신 요청만 적용한다.

[groupByFile](../../src/sidebar/searchResults.ts)은 서버에서 받은 파일 경로, 줄 번호와 원문으로 그룹을 만든다. 입력한 문구를 문자 그대로 비교하고 첫 일치 위치 앞부분을 줄인다. [SearchResults](../../src/sidebar/SearchResults.svelte)는 일치한 줄 수를 표시하고 문자열 조각을 텍스트로 렌더링한다. 파일별로 접은 상태는 화면을 전환할 때 유지하고 새 검색에서 초기화한다.

## CMS-14 · B47 파일 트리와 이동

[treeDrag](../../src/sidebar/treeDrag.ts)가 포인터 이동, 자동 펼침과 빈 공간 드롭을 처리한다. [트리](../../src/workspace/contentTree.ts)의 `move`는 파일을 [move_post](../../src-tauri/src/workspace/move_post.rs), 폴더를 [move_directory](../../src-tauri/src/workspace/entries.rs)로 보낸다. 두 경우 모두 `workspace_move`를 호출한다. 등록한 SSH Hugo에서는 같은 명령이 [Sections::move_entry](../../src-tauri/src/services/tree_service.rs)를 통해 이미지 경로와 섹션도 갱신한다. 작업 잠금이 풀리고 나서 [탭과 현재 경로](../../src/stores.ts)를 함께 갱신한다. [경로 대화상자](../../src/workspace/PathDialog.svelte)와 우클릭 메뉴도 같은 작업을 호출한다. `remove_entry`는 경로·파일 지문과 삭제 범위를 검사하고 대상 글과 전용 첨부, 또는 검증한 폴더와 하위 글을 제거한다. 범위 밖의 파일이 있으면 삭제를 시작하지 않는다. [트리 테스트](../../tests/content-tree.test.mjs), [로컬](../../src-tauri/tests/workspace.rs)과 [SFTP](../../src-tauri/tests/sftp.rs) 검사가 동작을 확인한다.

## B193 · 파일명과 제목

[PathDialog](../../src/workspace/PathDialog.svelte)의 `promptPath`가 선택된 폴더를 [FolderPrefix](../../src/workspace/FolderPrefix.svelte)에 전달한다. [newPost](../../src/workspace/newPost.ts)는 폴더와 파일명을 분리해 검증하고 `.md`를 붙인다. `submit`이 섹션을 검사한 뒤 `workspace_create`에 상대경로와 선택한 제목을 보낸다. [Folders::create](../../src-tauri/src/services/tree_service.rs)는 제목이 없으면 빈 문자열을 전달한다. [Workspace::create](../../src-tauri/src/workspace/mod.rs)가 검증한 파일명에서 마지막 `.md`를 한 번 제거해 `draft`에 전달한다. 제목을 입력하면 그 값이 우선한다. [파일명 검사](../../tests/content-tree.test.mjs) · [실제 창](../../tests/windows_new_post.py) · [섹션 검사](../../tests/windows_sections.py)

## B194 · 새 폴더의 설정 원문

[create_directory](../../src-tauri/src/workspace/entries.rs)가 대상 폴더 생성에 성공하면 [initialize_folder](../../src-tauri/src/workspace/folders.rs)가 연결에서 지정한 파일명을 조회한다. `folder_fields`에 따라 `visibility: public` 또는 `draft: false`로 시작한다. `publish_folder`에 이전 원문으로 `None`을 전달하므로 기존 파일을 교체할 수 없다. 실패하면 이번에 만든 폴더에 한해 비어 있을 때만 제거한다. 일반 Markdown에는 폴더 파일이 없다. 등록된 Hugo 섹션은 기존 `Sections::create`에서 `hugo new`를 호출한다. [원격 생성 실패와 동시 생성](../../tests/loopback_sftp.py) · [상속과 이동](../../src-tauri/tests/workspace.rs)

## CMS-15 · B48 현재 글의 사이트 주소

[open_server](../../src-tauri/src/services/workspace_service.rs)가 실제로 연 연결의 `site_url`을 정한다. [Workspace::document](../../src-tauri/src/workspace/mod.rs)는 실제 파일 위치에서 `hidden`과 `page_url`을 계산한다. [BlogEngine::page_url](../../src-tauri/src/workspace/profile.rs)은 [innk의 글·프로젝트](../../src-tauri/src/workspace/profile/innk.rs) 또는 [Hugo 폴더·머리말](../../src-tauri/src/workspace/profile/hugo.rs) 규칙을 적용한다. [TopBar.openPage](../../src/topbar/TopBar.svelte)는 현재 경로가 활성 탭과 맞을 때만 문서의 주소를 연다. 주소가 없거나 문서를 읽는 중에는 이전 탭 주소를 사용하지 않는다.

[주소 테스트](../../src-tauri/tests/workspace.rs)와 [실제 엔진 검사](../../src-tauri/tests/render_sites.rs)에서 한글, 공백, 특수 문자, 이동, 보호 글과 프로젝트 주소를 확인한다.

## B195 · 이 PC의 자동저장 간격

[WorkspaceHost](../../src/workspace/WorkspaceHost.svelte)는 첫 연결 전에 [syncAutoSave](../../src/content/autoSave.ts)로 `autosave_seconds`와 `save_on_exit`를 읽는다. [상태바](../../src/component/StatusBar.svelte)에서 여는 [자동저장 설정](../../src/content/AutoSaveSettings.svelte)이 두 값을 전달한다. [client_save_settings](../../src-tauri/src/commands/config_command.rs)가 [ClientConfig::save_settings](../../src-tauri/src/types/config/client_config.rs)를 호출한다. `CLIENT_WRITE`로 잠그고 최신 JSON에서 두 키만 갱신한 뒤 임시 파일로 교체한다. 연결을 저장할 때도 두 값을 보존한다.

간격은 1~3600초로 기본값은 5초다. 쓰기 성공 후에만 [MainContent](../../src/content/MainContent.svelte)의 `rescheduleAutoSave`가 타이머를 교체한다. [실제 타이머와 재시작 검사](../../tests/windows_autosave.py)

## B196 · 탭별 편집과 자동저장

[openTabs](../../src/stores.ts)의 `DocumentTab.buffer`가 [TabDocument](../../src/content/tabDocument.ts)를 보유한다. `switchToFile`에서 `rememberPosition`과 `detachEditor`로 위치와 CodeMirror 상태를 남기고 화면을 정리한다. `getFileContent`가 미저장 탭을 복원할 때는 다시 읽지 않는다. 저장된 탭은 리비전과 경로가 일치할 때만 편집 상태를 재사용한다.

`startAutoSave`는 작업 공간에 타이머 한 개를 둔다. `autoSaveBatch`가 변경된 탭을 순서대로 확인하고 `persist`가 소유 탭의 리비전과 변경분으로 `TabDocument.save`를 호출한다. 응답 대기 중 추가된 변경은 다음 저장에 남긴다. 실패하면 보낸 변경을 다시 합친다. 충돌, 첨부 동기화 오류, innk 폴더 정책은 자동 저장에서 건너뛴다. [탐색기](../../src/workspace/contentTree.ts)의 `write`와 `saveFolder`는 영향을 받는 비활성 탭까지 확인한다.

## B197 · 닫을 때 자동 저장

[TabBar.closeTab](../../src/topbar/TabBar.svelte)은 `confirmLeave(path)`로 문서 하나를, [App.allowLeave](../../src/App.svelte)는 `confirmLeave()`로 연결 전체를 검사한다. 진행 중인 저장 응답을 기다리고 `modifiedTabs`로 남은 대상을 고른다. 기본값 `save_on_exit: false`이면 경로 목록을 한 번에 확인한다. 켜면 `closeChanges`에서 일반 글을 `manual=false`로 저장한다. 직접 확인해 저장한 경우에만 `manual=true`를 전달한다. 실패, 충돌, 동기화 오류 또는 저장 중 새 입력이 있으면 편집본을 유지한다.

[변경분과 경로 보호 테스트](../../tests/content-tree.test.mjs), [Windows의 전환·저장·종료 시나리오](../../tests/windows_tab_saves.py)

## CMS-16 · B49 글 속성과 저장 상태

[MainContent](../../src/content/MainContent.svelte)는 문서의 `fields`가 비어 있지 않을 때만 탭의 글 작업 영역에 **글 속성**을 표시한다. `toggleProperties`는 읽기 중이면 `editFromStart`로 편집을 시작하고 [속성 패널](../../src/workspace/Properties.svelte)을 연다. 편집 중에는 패널만 전환한다. `applyProperties`가 바뀐 범위를 CodeMirror에 반영한다. `exitEditMode`에서 패널을 닫는다.

`handlePaste`는 클립보드의 이미지 파일을 `attach`에 넘긴다. 변경 내용은 설정한 간격으로 `autoSaveBatch`가 저장한다. `Ctrl+S`로 저장을 확인하면 `saveContent(true, currentFilePath)`를 호출한다. [StatusBar](../../src/component/StatusBar.svelte)는 저장 여부와 시각을 표시한다. 충돌과 자동 저장 오류는 본문 위에서 안내한다. [App](../../src/App.svelte)이 본문의 코드 블록 유무를 상태바에 전달하며 `codeWrap`은 읽기와 편집에 함께 적용한다.

[Windows 앱 검사](../../tests/windows_editor.py)의 `check_editor`는 읽기·편집 상태에서 글 속성을 열고 닫고, 붙여넣은 PNG의 표시와 저장된 원문을 확인한다. 일반 Markdown은 글 작업 버튼이 없으므로 본문 키보드 편집과 상태바의 줄 바꿈도 검사한다.

## CMS-17 · B50 편집기 테마와 화면

[theme.ts](../../src/theme.ts)는 기존 키 `inn-theme`을 읽어 `currentTheme`을 초기화한다. 알 수 없는 값은 `system`으로 처리한다. 왼쪽 아래 버튼이 `cycleTheme`을 호출하면 선택을 저장하고 Tauri 창의 `setTheme`에 밝기 또는 시스템 기본값인 `null`을 전달한다. [창 권한](../../src-tauri/capabilities/default.json)은 `core:window:allow-set-theme`이다. 창에 적용할 수 없으면 경고를 기록하고 내부 화면에는 선택한 테마를 유지한다.

`darkTheme`은 이 선택과 운영체제 설정을 조합한다. [공통 스타일](../../src/styles.css)의 색상 변수와 [터미널](../../src/sidebar/TerminalPane.svelte)의 `terminalColors`가 같은 설정을 사용한다. [Sidebar](../../src/sidebar/Sidebar.svelte)는 탐색기와 검색을 전환할 때 파일·검색 상태를 유지한다. [FileControlSection](../../src/sidebar/FileControlSection.svelte)의 `revealSelection`은 탐색기로 돌아오면 선택한 글의 상위 폴더를 펼친다. 좁은 창에서 패널을 닫아도 기존 넓은 창의 표시 상태는 유지한다.

[TabBar](../../src/topbar/TabBar.svelte)는 활성 탭이 보이도록 스크롤하고 수정 여부를 점으로 표시한다. [MainContent](../../src/content/MainContent.svelte)는 원문 줄 번호를 미리보기에 전달하고 편집 중에는 `updateCursor`로 줄과 열을 [상태바](../../src/component/StatusBar.svelte)에 보낸다. [markdownExtensions](../../src/content/markdownEditor.ts)가 줄 번호, 현재 줄과 YAML·Markdown 구문을 강조한다.

[Windows 앱 검사](../../tests/windows_editor.py)의 `check_theme`과 `check_editor`로 테마 자동 전환과 직접 선택, 다시 실행한 뒤의 설정, 좁은 창의 탐색기, 검색 결과, 편집 중인 본문과 저장 상태를 확인한다. [사용 가이드](../guide/WORKSPACES.md#편집기-테마와-화면)에서 두 테마의 실제 화면을 볼 수 있다.

## B173–B179 · Vim 모드와 탭 단축키

- **B173** [vimSettings](../../src/content/vimSettings.ts)의 `readSettings`는 이 WebView의 `inn-vim`에서 `enabled`와 `keys`를 읽는다. 기본값은 꺼짐이다. 켜져 있을 때만 [WorkspaceHost](../../src/workspace/WorkspaceHost.svelte)가 연결과 함께 [Vim 확장](../../src/content/vimEditor.ts)을 불러온다. [MainContent](../../src/content/MainContent.svelte)는 `vimKeys.reconfigure`로 현재 편집기와 실행 취소 기록을 유지한다. `runFileCommand`는 `:w`와 `:wq`에 기존 `saveContent(true, path)`를 사용한다. 저장 성공 후 같은 글에서 추가 변경이 없을 때만 읽기 화면으로 전환하거나 탭을 닫는다. `:q!`는 미저장 첨부 정리를 기다린다. 이미 자동 저장된 내용은 유지한다.
- **B174** [VimSettings](../../src/content/VimSettings.svelte)에서 `eventToString`으로 키를 기록한다. `defaultOwner`가 기존 편집 키와 활성 연결의 단축키를 INN에 우선 배정한다. `routeKey`는 편집 본문에서만 동작한다. INN이 맡은 키는 `runScopeHandlers`와 [handleShortcutEvent](../../src/shortcut.ts) 순으로 전달하고 처리되지 않은 복사·붙여넣기 등은 브라우저에 맡긴다. 입력 모드와 한글 조합 중에는 물리 키를 이동 명령으로 변환하지 않는다.
- **B175** [TabBar.closeTab](../../src/topbar/TabBar.svelte)은 `close-tab` 단축키와 닫기 버튼, Vim 종료 명령의 공통 경로다. 도구 탭은 [App](../../src/App.svelte)에서 터미널이 입력을 받기 전에 현재 탭 닫기만 처리한다. 문서 탭은 `confirmLeave(path)`에서 해당 글의 변경 사항과 닫기 설정을 확인한다. 키보드로 탭을 닫고 다시 열 때 `focusDocument`와 `focusLoadedPreview`가 포커스를 넘긴다.
- **B176** Vim이 해석한 `move` 명령의 0부터 시작하는 줄 값을 원문에 맞게 제한한다. 들여쓰기 뒤의 첫 문자로 이동하고 명령 처리가 끝난 직후 `EditorView.scrollIntoView`로 가운데에 표시한다. [buildCodeBlockDecorations](../../src/content/markdownEditor.ts)는 문법 분석이 아직 끝나지 않은 화면에서 기존 펜스 정보를 사용해 첫 커서 측정 전에 코드 여백을 적용한다. 편집기가 닫히면 이전 글을 가리키는 이동 기록을 지운다.
- **B177** [MainContent](../../src/content/MainContent.svelte)의 `focusLoadedPreview`는 읽기 화면에서 Vim을 켰을 때 [vimReader](../../src/content/vimReader.ts)를 연결한다. `renderedRow`가 텍스트 노드와 그림을 가시 문자로 묶고 `report`로 원문 오프셋과 줄·열을 보낸다. 커서는 현재 행의 가상 요소로 표시한다. `editFromCursor`가 입력 방향에 맞는 원문 위치에서 편집기를 열고 `firstKey`에 명령을 전달한다. `exitEditMode`는 저장 후 `seek`와 `reveal`로 읽기 위치를 복원한다. `destroy`에서 행 관찰과 이벤트를 해제한다.
- **B178** [vimReader](../../src/content/vimReader.ts)의 `keydown`이 `y` 양쪽의 횟수를 곱한다. [motionRange](../../src/content/vimReadSelection.ts)는 위아래 이동에 시작·끝 행을 모두 포함하고 `yankSource`는 줄 끝 개행을 보존한다. `rowHighlight`는 바뀐 줄만 갱신한다. [yankBlock](../../src/content/vimBlock.ts)은 표시 열을 원문 오프셋으로 바꿔 직사각형을 복사한다. [vimEditorSelection](../../src/content/vimEditorSelection.ts)의 `yank`와 `pasteRegister`가 같은 연결에서 레지스터를 공유한다. `put`은 `editFromCursor`로 편집기를 열고 [firstKey](../../src/content/vimEditor.ts)가 편집 명령 또는 `blockPut`의 변경 목록을 전달한다. `applyEdit`은 줄마다 다른 원문 위치를 함께 반영하고 `resumeVisual`은 `Enter`로 넘어온 선택의 두 끝점을 복원한다. `Ctrl+V`는 `defaultOwner`에서 입력 모드와 기존 키 할당을 구별한다.
- **B179** [StatusBar](../../src/component/StatusBar.svelte)의 `toggleVim`은 기존 키 할당을 유지하며 `enabled`만 뒤집는다. 설정창의 `apply`와 상태바 모두 [applyVimSettings](../../src/content/vimSettings.ts)를 호출한다. `vimApplying`으로 중복 실행을 막고 모듈 로드와 저장이 성공하면 `vimSettings`를 갱신한다. 글을 보고 있을 때만 `vimReading.mode` 또는 `vimMode`를 표시한다.

[단위 테스트](../../tests/vim.test.mjs)는 잘못된 저장값과 단축키 우선순위를 검사한다. [Windows 테스트](../../tests/windows_vim.py)는 임시 innk와 Hugo 글, 한글 조합, 저장 중 추가 편집과 충돌, 미저장 이미지 정리, 1,206줄 문서의 코드 행과 커서 좌표, 재실행을 검사한다. [도구 탭 검사](../../tests/windows_capabilities.py)는 로컬 SSH 시험 서버의 터미널 입력칸에서 `Ctrl+W`를 누른다. [읽기 커서 테스트](../../tests/windows_vim_reader.py)는 클릭과 드래그, 이동 중 원문 보존, 한글과 이모지, 이미지 앞뒤 삽입, 검색 결과, 빈 코드 블록과 긴 줄, 설정 해제를 검사한다. [Vim 비교 테스트](../../tests/windows_vim_selection.py)는 사용자 설정을 비운 Vim에 같은 키열을 보내고 실제 WebView2의 글 내용, 실행 취소, 연결별 격리를 확인한다. Git for Windows에 포함된 Vim 또는 PATH의 Vim이 필요하다. [상태바 테스트](../../tests/windows_vim_switch.py)는 키보드와 마우스 전환, 실행 취소, 저장 실패, 작은 창, 도구 탭과 재시작을 확인한다.

## B172 · 편집 상태에 따른 찾기

[App.find](../../src/App.svelte)는 [handleShortcutEvent](../../src/shortcut.ts)가 전달한 찾기 명령을 편집 상태에 따라 처리한다. 편집기에 포커스가 있으면 CodeMirror의 기본 검색 명령이 먼저 처리한다. 편집 중 사이드바에 포커스가 있으면 [findInDocument](../../src/content/MainContent.svelte)가 같은 편집기에 `openSearchPanel`을 호출한다.

읽기 화면에서는 [Sidebar.openSearch](../../src/sidebar/Sidebar.svelte)가 검색 탭을 열고 [focusSearch](../../src/sidebar/FileControlSection.svelte)가 검색어를 선택한다. 이때 기존 결과와 태그를 유지한다. [check_find_scope](../../tests/windows_editor.py)는 제목만 일치하는 글과 저장 전 선택 영역을 찾고 `workspace_search` 호출 횟수를 확인한다.

## CMS-18 · B51 현재 글 찾기와 바꾸기

[markdownExtensions](../../src/content/markdownEditor.ts)의 `createFindPanel`은 CodeMirror 패널과 [FindPanel](../../src/content/FindPanel.svelte)을 연결한다. `openReplacePanel`은 활성 편집기의 입력칸을 펼친다. `change`가 `SearchQuery`와 선택 위치를 전달하면 `refresh`는 바뀐 문서나 검색 조건에서 일치 항목을 계산한다. 이동, 선택, 바꾸기는 CodeMirror 명령을 사용하며 별도의 파일 읽기나 서버 검색을 요청하지 않는다. 1,000건을 넘으면 개수 표시와 전체 선택만 제한한다. 패널을 닫으면 키보드 리스너와 컴포넌트를 해제한다.

[Windows 앱 검사](../../tests/windows_editor.py)의 `check_find_and_images`로 현재 글의 키보드 이동, 정규식 오류, 선택과 바꾸기, 창 크기에 따른 입력칸 위치와 저장 파일을 검사한다.

## CMS-19 · B52 현재 코드 블록 편집

[MainContent](../../src/content/MainContent.svelte)의 `toPreviewBlocks`와 [codeFences](../../src/content/codeFences.ts)의 `fenceLayout`이 같은 구분자 판정을 사용한다. 머리말 다음부터 여는 줄과 닫는 줄을 0부터 센다. `createEditorView`는 더블클릭한 원본 줄을 첫 선택 위치로 넘긴다. [markdownExtensions](../../src/content/markdownEditor.ts)가 높이 0인 구분자 대체 표시와 경계 키 처리를 등록한다. 커서 이동은 접힌 표시 목록을 재사용하고 `selection.main.head`가 속한 블록의 두 표시만 제외한다. 문서를 수정할 때만 경계를 다시 계산한다.

`dispatchWithFences`는 블록을 넘을 때 `coordsAtPos`로 이전 이동을 반영한다. `foldedOffset`은 블록 위로 나가면 여는 줄의 높이를 더하고 아래로 나가면 닫는 줄의 높이를 빼서 구분자가 숨겨진 위치를 계산한다. `anchorSourceRow`가 변경된 배치에서 이 위치에 맞춘다. 이전 블록이 화면 밖에 있으면 현재 보이는 줄을 유지한다. `previewLine`은 편집 종료와 사이드바 검색에서 숨겨진 구분자를 가까운 코드 줄로 연결한다. `inCodeFence`는 예시 속 이미지 문법이 이미지 위젯으로 바뀌는 것을 막는다. 커서 이동으로 원본이나 자동 저장 상태가 바뀌지 않는다.

[단위 테스트](../../tests/frontmatter.test.mjs)에서 경계 규칙과 다중 선택을 검증한다. [Windows 앱 검사](../../tests/windows_editor.py)의 `check_code_fences`에서 240개 블록이 있는 문서의 높이, 검색, 삭제 키와 저장한 파일 전체를 확인한다. 클릭, 방향키, 범위 선택과 같은 프레임의 연속 입력으로 블록 경계를 왕복한 뒤 코드 줄의 좌표와 스크롤 값이 처음과 일치하는지도 검사한다.

## B171 · 코드 블록 간격과 고정된 줄 번호

[MainContent](../../src/content/MainContent.svelte)의 읽기 화면은 한 코드 블록의 행들을 같은 너비의 CSS 그리드에 놓고 줄 번호를 왼쪽에 고정한다. 번호와 코드 사이를 띄우고 탭의 기준점을 코드 시작에 맞춘다. [편집기 색상](../../src/styles.css)은 대화 상자 배경과 구분한다.

[fenceDecorations](../../src/content/codeFences.ts)는 구분자 바깥에 반 줄 높이의 블록 위젯을 등록한다. 커서 이동 때 여백 목록을 재사용한다. `sourceRow`는 위젯을 제외한 텍스트 높이와 위치를 반환하므로 구분자를 열고 닫을 때와 [미니맵](../../src/content/paintMinimap.ts)을 그릴 때 같은 좌표를 쓴다. [Windows 앱 검사](../../tests/windows_code_blocks.py)로 가로 스크롤 양끝의 줄 번호 좌표, 양쪽 테마, 줄 바꿈, 탭 정렬과 원문 보존을 확인한다.

## CMS-20 · B53 변경분 저장과 inn-agent

- [연결](../../src-tauri/src/workspace/store.rs)에서 `cms_config.use_agent`가 켜진 경우에만 사이트 루트에 있는 `inn-agent`의 일반 파일 여부와 `hello` 응답을 확인한다. [Agent](../../src-tauri/src/workspace/agent.rs)는 SSH 연결을 재사용하고 요청별로 새 채널을 연다. 표준 입력으로 JSON을 한 번 보내고 EOF, 응답 크기, 종료 상태, 프로토콜과 해시를 확인한다. 시작할 수 없는 사이트는 일반 SFTP로 열린다.
- [Workspace::read](../../src-tauri/src/workspace/mod.rs)는 해석한 실제 원격 경로별로 [원문과 SHA-256](../../src-tauri/src/workspace/cache.rs)을 보관한다. 한 작업 폴더에 원문 합계 16MiB, 최대 32개까지 최근 사용 순으로 유지한다. 에이전트가 있으면 캐시 적중 시 `hash`를 확인한다. 다른 버전은 SFTP로 다시 읽는다. 글·폴더를 옮기거나 Hugo 글을 숨기면 `Cache::relocate`가 저장 위치를 갱신하고, 삭제하면 해당 항목을 버린다. 다음 열기에서는 새 위치의 해시를 확인한다. 작업을 닫으면 전체 캐시를 비운다.
- [MainContent](../../src/content/MainContent.svelte)가 CodeMirror `ChangeSet`을 합친다. [encodeChanges](../../src/content/documentChanges.ts)가 편집기 UTF-16 위치를 원문 UTF-8 바이트 구간으로 바꾼다. 저장 중 입력은 다음 버전으로 남긴다. 실패하면 전송했던 변경과 다시 합친다. [workspace_save](../../src-tauri/src/commands/workspace_command.rs)는 `save_edits`로 원문에 적용하고 프로필 검증 후 새 ID가 생기면 `include_insertion`으로 그 구간만 추가한다.
- [에이전트](../../inn-agent/src/main.rs)의 `patch`는 글을 잠근 뒤 SHA-256, 구간 경계, 재구성한 결과의 SHA-256을 확인한다. 같은 폴더에 임시 파일을 쓰고 원본 내용과 파일 식별자를 다시 확인해 교체한다. 성공 응답과 기대한 해시가 다르면 캐시를 갱신하지 않는다. 응답을 잃었을 때 전체 파일로 재시도하지 않는다.
- [Hugo 목록](../../src-tauri/src/services/file_service.rs)의 `build_file_tree`는 `hugo_sections`로 경로·날짜·정렬 순서를 받고 숨김 폴더를 병합한다. [플러그인](../../src-tauri/src/services/plugin_service.rs) 훅이나 시작 시 단축키 조회는 파일 해시를 계산하지 않는다. [이미지 복사](../../inn-agent/src/images.rs)는 같은 사이트 안에서만 동작한다.
- [설치·제거와 프로토콜](../../inn-agent/README.md) · [100KiB 전송량과 충돌](../../tests/loopback_agent.py) · [Linux 바이너리 검사](../../tests/agent_binary.py) · [앱 검사](../../tests/windows_agent.py)

## CMS-21 · B54 엔진과 저장소, 연결별 도구

[기능 문서](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b54.md) · [명령과 인자](IPC_API.md) · [연결별 동작 검사](../../tests/windows_capabilities.py)

1. [open_server](../../src-tauri/src/services/workspace_service.rs)가 연결 설정에서 루트와 저장소를 고른다. [Layout](../../src-tauri/src/workspace/profile.rs)은 [Markdown](../../src-tauri/src/workspace/profile/markdown.rs), [Hugo](../../src-tauri/src/workspace/profile/hugo.rs), [innk](../../src-tauri/src/workspace/profile/innk.rs) 중 하나의 `BlogEngine`을 보관한다. `WorkspaceProfile`은 연결 선택과 표시용이다. 초안, 필드, URL, 이동 제한과 저장 검사는 해당 구현에 위임한다.
2. [Store](../../src-tauri/src/workspace/store.rs)는 경로와 파일 종류, 생성·교체 조건을 공통으로 확인한다. `Storage`의 [LocalStorage](../../src-tauri/src/workspace/store/local.rs)와 [SftpStorage](../../src-tauri/src/workspace/store/sftp.rs)가 실제 파일 작업을 수행한다. `Store::confirmed`와 `Store::update`는 B53의 선택적 에이전트가 있을 때 해시와 패치를 사용한다. 에이전트가 없어도 동일한 글 규칙이 적용된다.
3. `Layout::capabilities`가 엔진 설정과 실제 접속 방식을 합친다. [세션](../../src/workspace/session.ts)은 `site.capabilities`와 작업 ID를 공유한다. [속성 양식](../../src/workspace/frontmatter.ts)은 `workspace_read`가 반환한 `fields`에서 표시 순서와 입력 방식을 정한다. Hugo의 `timestamp`와 innk의 `date`는 원문의 같은 `date` 키를 쓴다. innk의 추가 영역은 카테고리·시리즈 필드를 받지 않는다. 일반 Markdown에는 양식이 없다.
4. [workspaceApi](../../src/workspace/api.ts)는 목록·생성·이동·삭제를 같은 명령으로 요청한다. [with_tree](../../src-tauri/src/services/tree_service.rs)는 `tree_mode`를 기준으로 `Folders` 또는 `Sections`를 선택한다. 폴더 생성과 글 생성의 차이는 `directory`로 전달한다. 반환받은 실제 경로를 기준으로 트리와 탭을 갱신한다.
5. [serverTools](../../src/workspace/serverTools.ts)는 작업 ID를 보관한다. [with_tool](../../src-tauri/src/commands/workspace_command.rs)이 현재 ID와 기능을 작업 잠금 안에서 확인한다. SSH의 터미널·원격 탐색기·플러그인·예약과 지원하는 innk·Hugo의 재시작은 각각 독립된 플래그다. 플러그인의 질문에는 질문 ID로 별도 응답한다. 터미널을 닫고 다시 열 때 시작·종료 순서를 유지하고 [이전 창의 이벤트](../../src/sidebar/TerminalPane.svelte)를 무시한다. [PTY 서비스](../../src-tauri/src/services/pty_service.rs)는 입력과 종료 대상의 작업 ID를 대조한다. 연결을 닫으면 해당 터미널과 SSH 세션을 정리하고 [재시작 상태 확인](../../src/sidebar/RebootPopup.svelte)의 타이머도 취소한다.

설정 파일과 에이전트 프로토콜은 그대로 사용한다. 내부 IPC 인자와 반환 형식이 바뀌었으므로 WebView와 Rust 실행 파일은 함께 빌드한다. [트리 명령 테스트](../../src-tauri/src/services/tree_service.rs), [엔진 계약 테스트](../../src-tauri/tests/workspace.rs), [지연 응답과 터미널 테스트](../../tests/content-tree.test.mjs)가 이 경계를 검증한다.

## CMS-22 · B55 플러그인과 예약

[PluginSite::opened](../../src-tauri/src/services/plugin_service/site.rs)가 사이트 정보와 설치 위치를 정한다. [with_plugins](../../src-tauri/src/commands/plugin_command.rs)는 작업 잠금 안에서 현재 연결을 검사한다. 기존 Hugo용 스크립트는 `engines`에 innk를 추가한 경우에만 innk에 보인다. [실행 순서와 예외 처리](PLUGIN.md)에 따라 서버 계정의 예약과 수동·파일 훅을 분리한다. [Linux 예약 테스트](../../tests/plugin_scheduler.py)와 [Windows 앱 테스트](../../tests/windows_plugins.py)로 검증한다.

## CMS-23 · B57 로컬 플러그인

로컬의 Hugo와 innk는 [LocalPlugins](../../src-tauri/src/services/plugin_service/local.rs)로 명시적으로 설치한 Python 스크립트를 즉시 실행한다. [실행 규칙](PLUGIN.md)과 [Windows 테스트](../../tests/windows_local_plugins.py)에서 사이트별 저장 공간, 설치와 다운로드, 예약과 파일 훅의 제외를 확인한다.

## CMS-24~26 · B58~B60 이미지 편집과 문자 입력

- **B58** [ImageLayout::link](../../src-tauri/src/workspace/assets.rs)는 Hugo의 두 저장 방식 모두 `/상대글경로.md/파일명`을 만든다. [HugoMove::add·commit](../../src-tauri/src/workspace/move_hugo.rs)이 로컬 글과 폴더를 옮길 때 해당 글의 이미지 참조만 복사·갱신하고 실패하면 복구한다. [저장소 시험](../../src-tauri/tests/workspace.rs)과 [구현 규칙](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b58.md)을 참고한다.
- **B59** [WorkspaceCapabilities](../../src-tauri/src/workspace/profile.rs)의 `image_syntax`를 [inlineImages](../../src/content/inlineImages.ts)에 넘긴다. [ImageTools](../../src/content/ImageTools.svelte)는 편집 모드의 [이미지 도구](../../src/content/inlineImageView.ts)에서 속성 버튼으로 연다. 이미지 자체에는 클릭 동작이 없다. [applyImage](../../src/content/MainContent.svelte)가 선택한 글과 원문을 확인한다. 교체는 기존 `workspace_attach`를 호출한다. `imageMarkdown` 결과나 제거할 때의 빈 문자열을 CodeMirror 한 건으로 적용한다. [실패 처리와 표시 규칙](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b59.md)을 참고한다.
- **B60** [단축키](../../src/shortcut.ts)와 [상태 표시줄](../../src/component/StatusBar.svelte)이 [팔레트](../../src/content/CharacterPalette.svelte)를 연다. [searchCharacters·rememberCharacter](../../src/content/characters.ts)는 내장 목록과 로컬 기록을 다룬다. [shortcodeAt](../../src/content/characterCompletion.ts)은 [코드 구분자](../../src/content/codeFences.ts)와 Markdown 문법 트리에서 본문인지 확인한다. 선언한 단축키는 `characters`이며 [저장 형식](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b60.md)은 실제 유니코드다.
- [편집기 단위 시험](../../tests/frontmatter.test.mjs)은 `npm test`로 실행한다. Windows에서는 `npm run tauri build -- --no-bundle` 후 [`python tests/windows_inserts.py`](../../tests/windows_inserts.py)로 두 사이트의 편집·재시작을 확인한다.

## CMS-27 · B61 본문 미니맵

- [MainContent](../../src/content/MainContent.svelte)가 글을 열면 [Minimap](../../src/content/Minimap.svelte)이 `observe`로 읽기의 `contentDiv` 또는 편집기의 `view.scrollDOM`에 연결한다. 글이 바뀌면 이전 요소의 이벤트, 예약 작업과 축소 이미지를 해제한다.
- [minimapLayout·thumbTop·scrollAt](../../src/content/minimap.ts)은 글 높이, 표시 높이와 스크롤 값을 축소판 좌표로 변환하고 반대로도 변환한다. 미니맵에서 이동할 때는 `scrollTop`만 바꾼다.
- [paintMinimap](../../src/content/paintMinimap.ts)은 실제 줄의 사각형과 구문 색을 그리고, 화면 밖은 CodeMirror의 문서·높이 정보·구문 트리로 채운다. 입력과 이미지 로딩을 모아 반영하고 스크롤 중에는 표시 범위를 먼저 갱신한다. 추가 파일 요청이나 서버 설정은 없다.
- [B61 사용법과 검증](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b61.md) · [좌표 테스트](../../tests/frontmatter.test.mjs) · [Windows 앱 테스트](../../tests/windows_minimap.py)

## CMS-29 · B63 같은 SSH 계정의 여러 사이트

[연결 입력](../../src/workspace/ConnectionFields.svelte)에서 선택한 `remote_site_dir`은 [ServerEntry](../../src-tauri/src/types/config/server_entry.rs)에 저장한다. [연결 서비스](../../src-tauri/src/services/config_service.rs)의 `relative_site_dir`이 상대 경로를 검사하고 `site_directory`가 읽기와 저장 시점에 SFTP 홈부터 각 폴더를 확인한다. 입력이 없으면 홈을 쓴다. 폴더가 없거나 심볼릭 링크가 경로에 있으면 작업을 중단한다. 지정 폴더에 설정 파일이 없으면 그 위치에 새 사이트를 등록할 수 있다. 홈의 설정을 가져오거나 이동하지 않는다.

[Windows 검사](../../tests/windows_multisite.py)는 한 계정에 두 사이트를 추가한 다음 앱을 다시 열어 최근 ID, 각 글의 URL, 두 설정 파일과 기존 홈 설정·로컬 연결 보존을 확인한다. [B63 구현 문서](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b63.md)에 예제 경로가 있다.

## 설정과 세션

1. [ClientConfig](../../src-tauri/src/types/config/client_config.rs)는 연결 목록·최근 성공 ID·환경 설정을 저장한다. 일반 앱의 경로는 `~/.inn_config.json`이다. `workspace_sites`에는 이름, ID와 최근 사용 여부만 전달한다. 연결 정보 전체는 설정 창에서 `load_config`로 조회한다.
2. `save_servers`는 PC의 연결 목록만 교체한다. 설정 창의 `inspect_site`는 [임시 세션](../../src-tauri/src/services/config_service/preview.rs)으로 원격 설정을 읽는다. `close_site_preview`는 같은 토큰의 세션만 해제한다. `save_config`는 서버 ID, 토큰, `cms_config`와 `shortcuts`를 받는다. [ServerConfig](../../src-tauri/src/types/config/server_config.rs)가 원본의 다른 엔진과 추가 필드를 보존하며 선택한 사이트를 갱신한다. 원본 설정 문자열은 비교용으로 Rust에만 보관한다.
3. `workspace_open_server`에는 ID만 전달한다. 등록한 innk는 `innk_config.base_path`에서 `config_path`를 해석한다. `post_password_hash`는 형식을 검사하고 공통 보호 가능 여부만 작업 정보로 보낸다. 원격 Hugo는 `hugo_config.base_path/content`와 기존 섹션, 숨김, 정적 경로를 사용한다.
4. [명령 처리](../../src-tauri/src/commands/workspace_command.rs)는 파일 I/O를 `spawn_blocking`으로 실행한다. 열린 작업을 잠그고 요청 ID와 현재 ID를 비교한 뒤 수행한다. 설정 변경과 열기 명령도 이 잠금을 거친다. `workspace_close`가 기존 작업을 버리고 원격 연결을 정리한다. 이미 닫힌 작업에서 보낸 요청은 새 파일에 쓰이지 않는다.
5. 모든 연결에서 [FileControlSection](../../src/sidebar/FileControlSection.svelte)과 [TreeNode](../../src/sidebar/TreeNode.svelte)가 같은 검색과 파일 동작을 제공한다. [contentTree](../../src/workspace/contentTree.ts)에서 연결별로 목록, 펼친 폴더와 요청 순서를 분리한다. 등록된 Hugo의 섹션·숨김 정보도 여기에서 처리한다.

## 글과 이미지 저장

- [편집기](../../src/content/MainContent.svelte)에서 본문에 포커스를 두고 Enter를 누르거나 읽기 중 글 속성을 열면 [`bodyStart`](../../src/workspace/frontmatter.ts)가 YAML·TOML의 구분선이나 유효한 JSON 객체 뒤의 본문 시작을 찾는다. 두 번 클릭하면 해당 줄로 이동한다. 첨부 후 `imageChange`는 머리말에서 시작하는 선택을 교체하지 않고 본문 시작에 링크를 넣는다. 본문에서 시작한 선택은 해당 범위를 교체한다.
- 먼저 본문을 읽고 지문을 만든다. 편집 중에는 원문의 CRLF 여부를 기억하고 저장 직전에 복원한다. YAML 속성 패널은 주석과 다른 필드를 유지한다. 별칭이나 복합 구조를 안전하게 치환할 수 없으면 원문 편집을 안내한다. Hugo의 TOML·JSON 머리말은 원문으로 다룬다.
- **B39/B43/B59** [inlineImages](../../src/content/inlineImages.ts)는 경로와 대체 문구, 원문 범위, 설명과 엔진별 크기·정렬을 읽는다. [imageView](../../src/content/inlineImageView.ts)는 읽기와 편집 모두 같은 범위를 줄 상단의 인라인 이미지로 그린다. CodeMirror 커서와 이미지가 한 줄을 공유하고, 이미지가 로드되면 `requestMeasure`로 높이를 갱신한다. 현재 검색이 선택한 부분이 이미지 안에 있으면 문법을 표시한다.
- innk는 제목, 날짜 형식, 공개 속성, 시리즈 순서, 보호 설정과 기존 UUID를 확인한다. 새 일반 글은 작성할 때 ID를 생성한다. ID가 없는 기존 글은 첫 저장에서만 추가한다. 서버가 먼저 ID를 추가했다면 다시 읽게 한다. 프로젝트도 동일하게 발급한다. B94에서 새 글의 첨부 경로가 이미 존재하면 생성을 중단한다.
- 저장 요청은 원문 버전과 변경 구간을 전달한다. 일반 SFTP와 로컬에서는 캐시로 편집본을 재구성한 뒤 임시 파일을 완성하고 기존 원문과 다시 비교한다. 로컬에서는 파일 교체를 사용한다. 기존 위치 덮어쓰기를 지원하지 않는 SFTP v3에서는 기존 파일을 임시 보관하고 새 파일을 놓는다. 교체가 실패하면 원본을 복구한다. 이 과정은 여러 번의 원격 요청을 포함하며 서버 간 분산 잠금을 제공하지 않는다.
- 저장 중 추가로 입력한 글자는 저장 응답으로 덮지 않는다. 원격 파일의 동시 변경이나 삭제는 충돌로 분류하고 자동 저장을 중단한다. 통신 오류와 검증 실패는 별도로 표시한다.
- `Layout`은 사이트를 열 때 한 가지 `ImageLayout`을 정한다. Markdown·innk는 `Adjacent`, 로컬 Hugo는 `HugoStatic`, 기존 서버 설정으로 연 Hugo는 `HugoSections`를 사용한다. `attach`와 `image`가 `image_file`에서 같은 저장 위치를 구한다. 확장자와 미리보기 형식은 `image_format`에서 함께 정한다. 링크에 들어가는 경로만 인코딩하며 파일명은 원래 문자를 유지한다.
- 글을 이동할 때 `foo.md`와 `foo/index.md`의 URL 충돌, 기존 파일이나 첨부 폴더, 콘텐츠 영역의 경계를 확인한다. 단일 글의 전용 첨부 폴더에 다른 글이 없는지 `check_articles`로 확인한 뒤 함께 옮긴다. `change_links`가 Markdown 파서의 실제 링크와 참조 정의 위치만 바꾼다. 코드 예제, YAML, 너비 속성과 줄바꿈을 보존한다. 오류가 나면 원래 위치로 돌아가며 복구할 수 없으면 오류를 보고한다. `index.md` 묶음은 다른 글을 포함하지 않은 경우에 폴더 단위로 이동한다.
- 등록된 Hugo는 기존 폴더 생성, 숨김, 이동과 [파일 서비스](../../src-tauri/src/services/file_service.rs)의 `after_manual_save`를 유지한다. 붙여넣기와 수동 저장은 [sync_images](../../src-tauri/src/services/file_service/images.rs)를 공유한다. 자동 저장은 이 후처리와 훅을 건너뛴다. [글 이동과 복구](MOVE_CONTENT_OPTIMIZATION.md)는 원래 경로와 섹션이 생략된 이전 경로를 한 번에 갱신한다. 이동 중 여러 글을 고치는 작업은 `write_checked`와 기존 복구 절차를 사용한다. 수동 저장 중 생성된 이미지 참조는 `save_edits`로 수정한다. 로컬 Hugo와 innk에서는 이 경로를 사용하지 않는다.

## 검증

앱 저장소 루트에서 실행한다. SFTP 검사는 Python에 `paramiko`가 필요하다. 매 실행마다 임시 홈을 만들며 개발자의 서버 설정 파일을 사용하지 않는다.

```text
npm run check
npm test
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
python tests/loopback_sftp.py
cargo test --locked --manifest-path inn-agent/Cargo.toml
python tests/loopback_agent.py
```

- [로컬 테스트](../../src-tauri/tests/workspace.rs)는 글 생성, 경로 제한, 원본 충돌, 첨부와 이동을 검사한다. [속성 테스트](../../tests/frontmatter.test.mjs)는 실제 TypeScript 모듈에서 변경 전후의 문자열을 비교한다.
- [임시 SFTP 서버](../../tests/loopback_sftp.py)가 [파일 교체·복구](../../src-tauri/tests/sftp.rs)와 [서버 전환](../../src-tauri/src/services/workspace_service.rs)의 별도 테스트를 실행한다. 두 서버에서 같은 글 경로를 사용해 설정이나 본문이 섞이는지 확인한다. 글 경로의 공백·`#`과 숨김·이미지 경로를 생략한 Hugo 설정으로도 이동을 확인한다. 폴더에서 두 번째 글의 참조 갱신을 거부하고 첫 글이 복구됐는지 서버가 확인한다. 양쪽 연결을 닫은 뒤에도 원본 폴더에서 이동한 글과 첨부 바이트, 교체 실패 시 복구한 글, 서버별 설정을 다시 검사한다.
- [두 엔진 검사](https://git.dongkim.dev/blog/innk/-/blob/master/tools/check_workspace.py)는 innk 저장소 루트에서 `python tools/check_workspace.py`로 실행한다. [파일 생성 테스트](../../src-tauri/tests/render_sites.rs)로 임시 사이트에 글을 쓰고 실제 Hugo 렌더링과 innk HTTP 응답을 대조한다. 이 검사는 별도 저장소와 실행 파일이 필요하므로 독립 명령으로 실행한다.

### Windows 앱에서 다시 확인하기

[tests/windows_editor.py](../../tests/windows_editor.py)는 별도의 임시 폴더에 릴리스 파일을 복사한 뒤 해당 앱의 WebView2를 조작한다. 두 임시 SFTP 홈과 로컬의 Hugo, innk, Markdown 폴더로 연결 등록, 재실행, 태그 필터, 결과 줄 이동, 우클릭, 드래그 직후 저장, 탭 전환과 숨김에 따른 실제 브라우저 호출 주소, 이미지 첨부와 상태 표시를 확인한다. 테스트 전용 웹뷰에서 브라우저 열기 요청만 기록하므로 사용자의 브라우저가 실행되지 않는다. [B54 검사](../../tests/windows_capabilities.py)는 터미널 재열기와 등록된 Hugo 섹션의 생성을 확인한다. 재시작 명령은 테스트 화면에서 응답을 대신 반환해 연결을 전환한 뒤 상태 확인 요청이 남는지 검사한다. 개인 설정이나 운영 서버를 사용하지 않는다. Windows에서 이 검사를 실행하려면 Python의 `playwright`와 `paramiko`가 필요하다.

```powershell
npm run tauri build -- --no-bundle
python tests/windows_editor.py
python tests/windows_vim.py
python tests/windows_multisite.py
python tests/windows_agent.py
python tests/windows_capabilities.py
```

## 새로운 엔진을 연결할 때

1. `SiteEngine`과 사이트 설정, [연결 서비스](../../src-tauri/src/services/workspace_service.rs)에 엔진을 등록한다. 기존 설정의 해석은 유지한다.
2. [profile](../../src-tauri/src/workspace/profile.rs) 아래에 `BlogEngine`을 구현한다. 새 엔진의 콘텐츠 위치와 `ImageLayout`을 정하고 지원할 기능만 `capabilities`에서 켠다. 글별 차이는 `fields(path)`에서 결정한다.
3. 새 입력 방식이 필요할 때 `PostField`와 [화면 필드 정의](../../src/workspace/frontmatter.ts)를 추가한다. `npm run typeshare`로 계약을 다시 생성한다. 저장소나 트리 방식이 같으면 기존 구현을 그대로 사용한다.
4. 로컬과 SFTP에 같은 글을 만들고 실제 엔진의 출력과 비교한다. 연결을 바꾸면 메뉴와 속성이 교체되고 이전 연결에서 시작한 작업이 새 서버에서 실행되지 않는지도 확인한다.

## CMS-30 · B64 커서 아래 문자 창

[MainContent.openPalette](../../src/content/MainContent.svelte)는 선택이 남아 있는 EditorView를 [CharacterPalette](../../src/content/CharacterPalette.svelte)에 넘긴다. `reveal`은 보이지 않는 커서를 먼저 표시하고 `place`는 미리보기 위치 또는 선택 끝의 `coordsAtPos`, 화면 높이, 창 너비로 위·아래와 좌우 위치를 정한다. 창 크기와 스크롤 변화에 다시 계산한다. Esc와 바깥 클릭은 원래 편집기에 포커스만 돌려준다. [B64 구현과 화면](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b64.md)

## CMS-31 · B65 저장·삭제와 도구 창

- [Popup](../../src/component/Popup.svelte)의 `showModal`과 [present](../../src/component/dialogs.ts)는 포커스와 알림 위치를 관리한다. [ConfirmModal](../../src/component/ConfirmModal.svelte)은 작업 이름, 대상, 설명과 버튼을 표시한다. 저장은 저장 버튼, 되돌리기 어려운 작업은 취소 버튼에 초점을 둔다.
- [MainContent](../../src/content/MainContent.svelte)의 `decide`가 자동 저장을 멈춘다. `finishDecision`은 원래 경로로 저장하고 성공한 경우에만 대기 중이던 동작을 끝낸다. [TabBar](../../src/topbar/TabBar.svelte)와 [App](../../src/App.svelte)은 `confirmLeave`의 결과를 기다린다. 취소나 실패 시 닫기를 중단하고 편집본을 유지한다. 충돌한 글의 자동저장은 멈춘다.
- [Windows 앱 검사](../../tests/windows_dialogs.py)는 실제 커서 좌표, 선택 영역 교체, 창 크기, 바깥 클릭, 원격 응답 지연, 저장 대기, 글 전환, 종료 취소, 충돌과 삭제를 검증한다. [B65 구현과 화면](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b65.md)

## CMS-32 · B66 이모지 미리보기와 시작 탭

- [initialCharacterCategory](../../src/content/characters.ts)는 즐겨찾기, 최근 사용, 전체 순으로 첫 탭을 정한다. [CharacterPalette](../../src/content/CharacterPalette.svelte)는 검색을 시작하면 전체 목록에서 찾고 검색어를 지우면 같은 우선순위로 돌아간다.
- [previewCharacter와 characterPreview](../../src/content/characterCompletion.ts)는 후보 문자열을 각 커서의 위젯이나 선택 영역의 대체 표시로 그린다. 표시 중에는 원문과 편집 기록이 유지된다. `anchor`가 주 커서의 표시 위치를 찾아 창을 배치하고 이미지가 늦게 표시되면 `imageLayout`이 다시 배치한다. 확정할 때 `insertCharacter`가 선택 영역을 한 번 바꾸고 최근 사용에 기록한다.
- [여러 커서와 실행 취소](../../tests/frontmatter.test.mjs), [자동 저장과 재시작](../../tests/windows_inserts.py), [이미지 로딩과 창 위치](../../tests/windows_dialogs.py) · [B66 구현과 화면](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b66.md)

## CMS-33 · B67 작업 탭과 화면 색상

[createToolTabs](../../src/workspace/toolTabs.ts)가 도구별 탭을 한 개씩 열고 최근 선택 순서를 기억한다. [ToolPanels](../../src/workspace/ToolPanels.svelte)는 비활성 도구를 가려 둔다. 탭을 닫으면 터미널과 탐색기를 해제한다. [TabBar](../../src/topbar/TabBar.svelte)는 글 경로와 도구 이름을 구분한다. [Windows 검증](../../tests/windows_capabilities.py)에서 본문과 PTY 상태를, [편집기 검증](../../tests/windows_editor.py)에서 테마별 작업 표시줄과 하단 바 색상을 확인한다.

## CMS-34 · B68 원격 설정 조회

[SettingsPopup](../../src/sidebar/SettingsPopup.svelte)의 `switchEditTab`은 PC의 연결 파일을 쓰지 않는다. 사이트나 단축키 탭에서 설정을 읽고 `saveServer`가 호출된 뒤에 작업 전환을 요청한다. [설정 서비스](../../src-tauri/src/services/config_service/preview.rs)가 조회 시점의 서버 원본과 연결 정보를 저장 시점에도 대조한다. [inspect_without_detaching](../../tests/windows_multisite.py)에서 성공, 잘못된 경로, 취소 후 편집 상태를 검사한다.

## CMS-35 · B69 글 공개 범위

[TopBar](../../src/topbar/TopBar.svelte)의 `toggleHidden`이 `metadata_visibility`와 `hidden_dir` 중 해당 작업에 맞는 동작을 선택한다. [saveMetadata](../../src/content/MainContent.svelte)는 헤더에서 속성만 고치고 `workspace_save`로 리비전과 변경분을 전송한다. 세 가지 상태는 B80 메뉴에서 명시적으로 선택하며, 잘못된 값은 원문 확인을 안내한다. [editor_entries](../../src-tauri/src/workspace/mod.rs)는 폴더별 `publications` 요청을 지원하지 않는 에이전트에서 본문 앞부분을 읽는다. [실제 앱 검증](../../tests/windows_visibility.py)은 선택 사항인 `--innk` 인자로 서버 저장소를 지정하면 HTTP 응답도 확인한다.

## CMS-36 · B70 서버 재시작

[handleReboot](../../src/sidebar/RebootPopup.svelte)가 `restart_server`를 호출하고 3초 후 `check_server`로 같은 작업을 확인한다. [server_service::control](../../src-tauri/src/services/server_service.rs)은 설치된 Windows 예제 또는 SSH 사이트의 작업 폴더를 고른다. [제어 코드](../../src-tauri/src/services/server_control.py)는 `cms_config.restart_service`가 지정되면 사용자 서비스의 작업 폴더를 대조하고 그 외에는 미리보기 소켓이나 단독 실행 프로세스를 확인한다. [버튼 검사](../../tests/windows_restart.py)와 [대상 검사](../../tests/server_control.py)에서 다른 사이트와 모호한 대상을 구분한다.

## CMS-40 · B74 innk 방문 통계

[VisitorPanel](../../src/visits/VisitorPanel.svelte)이 [serverTools.visitors](../../src/workspace/serverTools.ts)로 방문 기록과 집계를 요청한다. [visitor_report](../../src-tauri/src/commands/ssh_command.rs)는 현재 작업 ID와 `visitor_stats`를 확인한다. [visit_settings](../../src-tauri/src/workspace/visits.rs)가 열린 innk 설정의 사이트 내부 상대 경로와 수집 상태를 전달한다. 웹뷰는 DB 파일과 SQL을 지정할 수 없다.

[visitor_service::report](../../src-tauri/src/services/visitor_service.rs)는 PC나 선택된 SSH 세션에서 [visitor_report.py](../../src-tauri/src/services/visitor_report.py)를 Python 3 격리 모드로 실행한다. 방문 조건은 표준 입력 JSON으로 전달한다. 읽기 전용 sqlite3 연결에서 세계 지도의 국가별 대표점 또는 선택한 국가의 지도 지점 최대 600곳과 현재 페이지 25개 행까지 반환한다. 초기 조회는 최근 24시간이다. 전체 기간에서는 날짜 조건이 없고 이전 DB의 만료 열도 참조하지 않는다. 상세 기록이 없으면 누적 합계를 안내한다. DB가 없으면 파일을 만들지 않고 설정 안내를 표시한다.

[VisitMap](../../src/visits/VisitMap.svelte)의 [세계 지도 자료](../../tools/visit_map.py)는 Natural Earth 경계다. 지역 추정은 서버에 설치한 DB-IP MMDB에서 처리한다. [통계 검사](../../tests/test_visits.py)와 [앱 검사](../../tests/windows_visits.py)는 합성 데이터로 페이지 구분, IP 필터, 지도·국가 선택, 테마와 좁은 화면을 확인한다. [구현 문서](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b74.md)에 수집 기준과 보관 기간이 있다.

## B151 · innk 알림 채널과 본문 양식

[알림 설정 탭](../../src/notifications/NotificationPanel.svelte)은 `notifications` 기능이 있는 innk에서만 열립니다. [draft · preview · validate](../../src/notifications/model.ts)는 서버의 예시 값으로 문구를 한 번만 치환합니다. 저장된 주소와 토큰은 읽지 않습니다. `Ctrl+S`와 저장 버튼은 같은 `submit`을 실행합니다. 테스트는 별도 확인 후 현재 입력을 한 번 전송합니다. `deliveryHint`는 응답에서 읽은 `saved.enabled`와 편집 값 `current.enabled`를 구분합니다. 테스트 성공은 채널의 발송 상태를 바꾸지 않습니다.

`notification_settings` 명령은 [notification_service::run](../../src-tauri/src/services/notification_service.rs)과 [manage](../../src-tauri/src/services/owner_request.py)를 통해 사이트 폴더에 일회용 요청을 기록하고 관리 포트에는 ID만 보냅니다. 로컬과 SSH가 같은 요청을 사용합니다. [서버](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b151.md)는 `revision`이 일치할 때만 저장하고 채널 설정에서 비밀값을 제외한 응답을 돌려줍니다. 설정이 충돌하면 서버 값을 다시 읽습니다. 로그인 정보나 메시지 초안을 INN 설정에 저장하지 않습니다.

`npm test`에서 [양식과 자격 증명](../../tests/notifications.test.mjs)을 검증합니다. Windows에서는 `python tests/windows_notifications.py <innk.exe> <themes>`로 [실제 앱과 DB 없는 임시 서버](../../tests/windows_notifications.py)의 저장, 사용 중지, 삭제, 테스트 취소, 좁은 화면과 Hugo 전환을 확인합니다.

## B152–B154 · 알림 규칙과 방문 활동

- [RuleFields](../../src/activity/RuleFields.svelte)를 [RuleEditor](../../src/notifications/RuleEditor.svelte)와 [ActivityControls](../../src/visits/ActivityControls.svelte)가 함께 씁니다. [fromQuery · toQuery](../../src/activity/filters.ts)는 활동, 범위, 유입, 프로그램 분류와 경로 시작만 변환합니다. `visitRule`은 현재 작업 공간 메모리에만 남습니다. `NotificationPanel.importRule`에서 가져온 뒤 사용자가 저장할 때만 변경 요청을 보냅니다. `defaults.rule_limit`가 없는 서버에는 기존 이벤트 선택을 보여 줍니다.
- [TopBar.openPage](../../src/topbar/TopBar.svelte)에서 `prepare_site_visit`을 호출합니다. [prepare_visit](../../src-tauri/src/services/visitor_service.rs)과 알림 명령은 [site_query::owner](../../src-tauri/src/services/site_query.rs)를 공유합니다. [도우미](../../src-tauri/src/services/owner_request.py)는 `open_page`를 사이트별 일회용 파일로 보내며 응답에서 읽은 UUID만 브라우저 주소에 붙입니다. 실패하면 원래 주소를 엽니다. 표식은 인증이나 보호 글 접근 권한에 사용하지 않습니다.
- [VisitorPanel.load](../../src/visits/VisitorPanel.svelte)가 `VisitQuery`를 보내면 사이트에서 [activity_filters · read_report](../../src-tauri/src/services/visitor_report.py)가 같은 조건으로 숫자, 지도, 그룹과 페이지를 조회합니다. [ActivityTable](../../src/visits/ActivityTable.svelte)은 실패와 본문 열람, 출처, 요청 당시 공개 여부를 구분합니다. 실패 행은 `kind=locked`와 `activity=password_failed`를 함께 가지며 조회 수에 더하지 않습니다. 이전 데이터에는 확인할 수 있는 항목만 표시합니다.

## B157 · 자동화 추정 프로그램 필터

[innk의 분류기](https://git.dongkim.dev/blog/innk/-/blob/master/src/activity/agent.rs)가 기록한 `client_name`을 [VisitRow](../../src-tauri/src/types/visits.rs)의 선택 필드로 읽습니다. [ActivityTable](../../src/visits/ActivityTable.svelte)은 `client`가 `bot`일 때 **자동화 추정**을 표시합니다. 이름이 있는 경우에만 그 옆에 프로그램 필터 버튼을 붙입니다.

프로그램 이름을 우클릭해 필터로 추가하면 [VisitorPanel.select](../../src/visits/VisitorPanel.svelte)가 `VisitQuery.client_name`을 보냅니다. [activity_filters](../../src-tauri/src/services/visitor_report.py)는 로컬과 SSH에서 같은 SQLite 매개변수로 이름을 정확히 비교합니다. 열이 없으면 `NULL`로 취급합니다. 접속 유형을 변경하면 [ActivityControls.update](../../src/visits/ActivityControls.svelte)가 이름을 지웁니다. 이름은 조회 전용이라 선택 중에는 알림 조건으로 가져올 수 없습니다.

## B158 · 방문별 User-Agent 툴팁

[visitor_report.py](../../src-tauri/src/services/visitor_report.py)의 `activity_filters`가 `user_agent` 열을 확인합니다. [VisitRow](../../src-tauri/src/types/visits.rs)에는 `read_report`가 조회한 방문 기록 한 페이지에 한해 원문을 포함합니다. 열이 없는 DB는 `NULL`로 읽고 필드가 비어 있으면 Rust 응답에서 생략합니다. IP·페이지·지역·유입별 합계에는 포함하지 않습니다.

[ActivityTable](../../src/visits/ActivityTable.svelte)의 분류·프로그램 버튼에 연결한 [userAgentHint](../../src/visits/visitHint.ts)는 화면 좌표를 기준으로 한 번에 하나의 툴팁만 표시합니다. 문자열은 텍스트 노드로 넣습니다. 마우스를 올리거나 Tab으로 이동할 때 추가 서버 요청을 보내지 않습니다. [Windows 앱 테스트](../../tests/windows_activity.py)에서 포커스·Esc·긴 문자열·좁은 창·필터 전환을, [보고서 테스트](../../tests/test_visits.py)에서 현재 페이지에만 값이 포함되는지 확인합니다.

## B159 · 외부 유입 주소와 도메인 필터

[read_report](../../src-tauri/src/services/visitor_report.py)는 `visit_log.referrer`에서 `referrer_domain`으로 외부 호스트만 추립니다. 도메인 필터 추가 시 동일한 조건을 방문 목록·합계·지도에 적용하고 유입 경로 그룹에서는 가장 최근 행을 사용합니다. `referrer_url`은 방문 기록과 유입 경로 한 페이지에서만 조회합니다. 열이 없거나 값이 비어 있으면 출처를 표시합니다.

[originFilter](../../src/visits/places.ts)는 기존 출처를 조회 조건으로 보내며 상세 주소는 필터에 포함하지 않습니다. 방문 기록과 유입 경로의 버튼은 [visitHint](../../src/visits/visitHint.ts)를 공유합니다. `referrerHint`는 해당 행의 주소를, `latestReferrerHint`는 최근 방문의 주소를 표시합니다. 키보드 포커스와 마우스 이동은 추가 통신을 일으키지 않습니다.

`npm test`와 `python tests/test_visits.py`로 [필터와 구버전 DB](../../tests/test_visits.py)를 검사합니다. Windows에서는 `python tests/windows_activity.py <innk.exe> <themes>`로 [실제 INN, Chrome과 임시 서버](../../tests/windows_activity.py)의 일회용 주소, 한글 글 경로, 재시도, 화면 폭, 검색, 집계와 알림 이동을 확인합니다.


## B160 · 방문 통계의 포함·제외 필터

[filterAction](../../src/visits/visitFilters.ts)이 표, 지도, 지역 목록과 비밀번호 실패 건수에서 선택한 값을 [VisitFilterMenu](../../src/visits/VisitFilterMenu.svelte)에 전달합니다. [VisitorPanel.choose](../../src/visits/VisitorPanel.svelte)는 포함 시 기존 선택 함수를 호출하고, 제외 시 `excludeValue`로 현재 그룹을 유지합니다. `changeFilters`는 같은 값의 반대 조건을 지우고 페이지를 처음으로 되돌립니다. 우클릭과 Shift+F10은 조회하지 않습니다. 메뉴에서 선택한 후 요청합니다.

[VisitQuery.exclude](../../src-tauri/src/types/visits.rs)에 필드와 값, 도시라면 지역과 도시를 함께 보냅니다. [validate_query](../../src-tauri/src/services/visitor_service.rs)는 제외 조건을 128개로 제한하고 IP를 정규화합니다. 로컬과 SSH에서 동일한 [exclude_visits](../../src-tauri/src/services/visitor_report.py)가 필드별 SQL 조건과 바인딩 값을 만들어 합계, 지도, 그룹, 페이지에 함께 적용합니다. 이름을 알 수 없는 방문은 프로그램 하나를 제외해도 남습니다. 누적 통계와 알림 설정에는 제외 조건을 전달하지 않습니다.

`npm test`로 [필터 전환](../../tests/visit-filters.test.mjs), `python tests/test_visits.py`로 [방문 DB](../../tests/test_visits.py), `python tests/windows_visit_filters.py`로 [Windows 앱의 우클릭, 키보드, 해제와 좁은 창](../../tests/windows_visit_filters.py)을 검사합니다. 마지막 검사는 기본 릴리즈 대신 실행 파일 경로와 화면 저장 폴더를 인수로 지정할 수도 있습니다.

## B169 · 방문 기록에서 글과 외부 조회 열기

[visitLinks](../../src/visits/visitLinks.ts)가 클릭 가능한 글과 브라우저 대상을 고릅니다. [createVisitAction](../../src/visits/visitAction.ts)은 Google에 호스트와 경로만 보내고 IPinfo에 검증한 IP만 전달합니다. 글은 `visitor_post`가 [visit_candidates](../../src-tauri/src/workspace/visits.rs)로 경로를 검사하고 [resolve_post](../../src-tauri/src/services/visitor_report.py)가 ID를 대조합니다. 탭이 바뀌면 늦은 결과를 버립니다. [focusMap](../../src/visits/VisitorPanel.svelte)은 `map_country`로 지도만 다시 읽습니다. [로컬·SSH 앱 검사](../../tests/windows_visit_actions.py)와 [지도 검사](../../tests/windows_visits.py)를 실행합니다.

## B170 · 방문 필터 저장

[VisitorPanel](../../src/visits/VisitorPanel.svelte)은 시작 시 `visitor_filters`로 연결의 조건을 읽고 상세 조회에 성공하면 변경된 조건만 저장합니다. [preferences](../../src-tauri/src/services/visitor_service.rs)는 연결 ID와 사이트 식별값을 확인합니다. [ClientConfig::visit_filters](../../src-tauri/src/types/config/client_config.rs)는 클라이언트 설정에서 해당 항목만 바꾸며, 빈 조건은 삭제합니다. 응답 데이터와 조회 기간, 페이지, 그룹은 저장하지 않습니다. [앱 재실행과 복구 검사](../../tests/windows_visit_preferences.py)는 별도 프로필에서 복원과 초기화, 잘못된 설정 및 저장 실패를 확인합니다.

## B150 · 대한민국 행정구역 확대

[VisitMap](../../src/visits/VisitMap.svelte)은 국가와 도시 필터가 바뀌면 `center`로 화면을 맞춘다. [korea.ts](../../src/visits/korea.ts)의 `regionKey`와 `detailLevel`은 국가, 화면 범위, 확대율, 지도 너비를 받아 국내 경계가 필요한지 정한다. `loadRegions`와 `loadTowns`는 필요한 시도의 앱 내 파일을 읽고 요청 키가 달라진 이전 응답은 버린다. `townsInView`는 화면에 걸친 도형만 남기며 `mapNames`는 방문점과 서버, 조작 버튼 옆을 비워 둔다.

구역을 누르면 `zoomDistrict`가 화면을 확대한다. 방문 좌표나 조회 조건을 새로 만들지 않는다. 마우스를 올리면 해당 도형의 전체 지명이 보인다. [경계 자료와 재생성 방법](../../src/visits/korea/README.md), [이용 조건 표시](../../src/visits/KoreaCredit.svelte), [지도 검사](../../tests/visit-map.test.mjs), [Windows 화면 검사](../../tests/windows_visits.py)를 함께 관리한다.

## CMS-41 · B75 방문 지도와 도착 위치

[read_report](../../src-tauri/src/services/visitor_report.py)는 innk가 서버 외부 IP로 추정한 `visit_destination`의 좌표와 도시를 `destination`으로 읽는다. 이 테이블이나 자동 조회 설정이 없으면 생략한다. 방문자 좌표와 IP는 선택한 사이트의 SQLite에 남는다. INN은 외부 IP 조회나 MMDB 다운로드를 하지 않는다.

[MapDestination](../../src/visits/MapDestination.svelte)은 `server_id`별로 이 기기의 보정값을 읽고 숫자와 범위를 검사한 뒤 적용한다. [VisitMap](../../src/visits/VisitMap.svelte)은 지도 안에서 휠 이벤트를 받고 [scale](../../src/visits/mapGeometry.ts)로 커서 기준 확대율을 구한다. [VisitTrails](../../src/visits/VisitTrails.svelte)는 가려진 탭에서 멈추고 동작 줄이기 모드에서 정지한 선을 그린다. [drawTrails](../../src/visits/trails.ts)는 고정 경로 위로 한 번에 최대 5개의 빛을 그린다. [visitGeometry](../../src/visits/visitGeometry.ts)의 `countryView`와 `visibleArc`는 국가 확대와 서버 방향을 계산한다. [visit_regions.py](../../tools/visit_regions.py)에서 만든 Natural Earth 지역 경계는 국가 선택 때 읽는다. B147의 `referrers`는 `visit_log.referrer` 열이 없는 DB를 `legacy`로 분류한다.

[구현과 설정](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b75.md) · [좌표와 재생 순서](../../tests/visit-map.test.mjs) · [이전 DB와 집계](../../tests/test_visits.py) · [WebView2 동작](../../tests/windows_visits.py)

## CMS-42 · B76 Windows 디버그 독립 실행과 아이콘

[`npm run build:debug`](../../package.json)는 Tauri로 Vite 결과물을 내장하고 [Cargo의 `standalone-debug` 프로필](../../src-tauri/Cargo.toml)로 빌드한다. `dev`를 상속하므로 디버그 정보와 아이콘을 유지한다. 바로가기는 `src-tauri/target/standalone-debug/im_not_notion.exe`를 가리킨다. `cargo test`와 `tauri dev`가 공유하는 `target/debug`의 실행 파일은 복사하지 않는다.

[빌드 스크립트](../../src-tauri/build.rs)가 Cargo의 `PROFILE=debug`를 확인하면 Windows 실행 파일에 `icons/debug.ico`를 넣고 `inn_debug_icon`을 켠다. [앱 진입점](../../src-tauri/src/main.rs)도 이 조건에서만 같은 파일을 기본 창 아이콘으로 설정한다. 릴리스의 기본 아이콘은 [tauri.conf.json](../../src-tauri/tauri.conf.json)의 `icons/nottion.ico`다. B44의 로컬 설정과 창 제목은 아이콘 선택에 영향을 주지 않는다.

[생성 스크립트](../../tools/debug-icon.mjs)는 `nottion.png` 위에 열린 폴더의 [몬스터](../../public/invader_open.svg)를 얹는다. 원본을 바꾼 뒤 `npm run icon:debug`를 실행하고 `src-tauri/icons/debug.ico`를 함께 커밋한다. 일반 빌드에서는 저장된 아이콘을 바로 사용한다.

[개발 안내](../guide/GETTING_STARTED.md)의 `npm run build:debug`와 `npm run tauri build -- --no-bundle`을 실행한 뒤 `cargo test --locked --manifest-path src-tauri/Cargo.toml`을 실행한다. Vite를 끄고 Windows에서 `python tests/windows_icons.py`를 실행한다. [테스트](../../tests/windows_icons.py)는 실행 파일에서 추출한 아이콘을 각각의 원본과 비교한 뒤 같은 이름의 두 테스트 앱을 따로 실행해 내장 주소 `tauri.localhost`에서 글을 찾고 창 아이콘의 빨간 배지 위치를 검사한다.

### B198 · Windows에서 실행 중인 디버그 앱 갱신

[빌드 진입점](../../tools/build-debug.mjs)은 Windows에서 [전용 도구](../../tools/debug-app/Cargo.toml)를 `target/debug-tools`에 빌드한다. [inn-debug-build](../../tools/debug-app/src/bin/inn-debug-build.rs)의 `main`은 `.build.lock`을 독점하고 자식 Tauri에만 `CARGO_TARGET_DIR=src-tauri/target/embedded`의 절대 경로를 넘긴다. `publish`는 빌드 성공 후에 새 `standalone-debug/payloads/<ID>`에 실행 파일을 복사하고, 런처 파일이 바뀐 경우에만 설치한 다음 `current.txt`를 같은 폴더의 임시 파일로 교체한다. `prune`은 새 ID와 직전 ID를 남기고 `.inn-debug`로 소유권을 확인한 구버전만 정리한다. 잠긴 버전은 다음 빌드에서 다시 확인한다.

[고정 런처](../../tools/debug-app/src/bin/inn-debug-launcher.rs)는 [current_app](../../tools/debug-app/src/lib.rs)으로 자기 옆의 13자리 ID를 확인하고 실행 인자를 그대로 새 프로세스에 전달한 뒤 종료한다. `INN.local.exe`가 필요한 테스트에서는 [editor_binary](../../tests/windows_editor.py)로 실제 앱을 찾는다. 릴리스 빌드와 Tauri 개발 서버는 이 과정을 사용하지 않는다.

검증할 때 `cargo test --locked --manifest-path tools/debug-app/Cargo.toml --target-dir src-tauri/target/debug-tools`와 [`python tests/windows_debug_launcher.py`](../../tests/windows_debug_launcher.py)를 실행한다. 후자는 NTFS에서 실 앱을 별도 로컬 테스트 이름으로 실행하고, 두 번 빌드한 뒤 같은 PID와 글을 확인한다. 종료 후 한 번 더 빌드해 두 버전만 보존되는지 검사한다.

## CMS-43 · B77 탐색기에서 폴더 펼치기와 접기

[TreeNode.onFileClick](../../src/sidebar/TreeNode.svelte)은 경로와 폴더 여부를 [createContentTree.selectNode](../../src/workspace/contentTree.ts)에 전달한다. `selectedCursor`를 변경하기 전에 같은 항목이 선택돼 있었는지 확인한다. 이미 선택된 폴더가 펼쳐져 있으면 `expand(path, false)`로 접고 글 전환 없이 끝낸다. 접힌 폴더를 누르면 `expand(path, true)`로 펼친다. 화살표는 계속 `expand(path, !opened)`만 호출한다.

등록된 섹션의 경우 `updateList`가 탭을 정리할 때 만든 파일 경로 집합을 `sectionFiles`에 유지한다. 폴더별 조회에서는 `cache`에 직계 자식 목록이 있다. `selectNode`는 이 기기의 표시 옵션이 켜져 있고 `folder.filename`에 해당하는 파일이 실제 목록에 있을 때 원문 경로를 반환한다. 태그를 걸어도 실제 섹션 글 유무는 바뀌지 않는다. 글 경로가 없으면 현재 글과 도구 탭을 유지한다. 좁은 화면에서 폴더를 선택해도 탐색기가 닫히지 않도록 파일을 직접 선택할 때만 `open`을 보낸다.

[트리 검사](../../tests/content-tree.test.mjs) · [실제 앱의 check_section_folder](../../tests/windows_editor.py) · [입력과 예외 처리](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b77.md)

## CMS-44 · B78 왼쪽 도구 버튼의 탭 상태

[Buttons](../../src/sidebar/Buttons.svelte)는 [createToolTabs](../../src/workspace/toolTabs.ts)의 `opened`와 `active`를 구독한다. `opened`에 포함된 도구 중 현재 탭이 아닌 도구에만 `inBackground`가 참이 된다. [작업 표시줄 스타일](../../src/styles.css)은 `background-tab` 버튼의 아이콘과 세로선에 `--muted-fg`를 적용하고 현재 도구에는 `aria-pressed=true`와 파란색을 유지한다. 탭을 닫거나 연결을 바꾸면 별도의 상태 정리 없이 표시가 갱신된다.

[실제 앱 검사](../../tests/windows_capabilities.py)의 `check_tool_markers`와 `tool_marker`는 밝고 어두운 환경에서 버튼의 접근성 상태, 아이콘 색, 왼쪽 선, 활성 탭 전환과 닫기를 검사한다. [테마별 화면과 동작](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b78.md)

## CMS-45 · B79 비밀번호 보호와 목록 표시

[PostProtection](../../src/topbar/PostProtection.svelte)은 `PostField.Protected`가 있는 문서에만 표시한다. 공통 보호는 `protected`를 변경한다. 개별 비밀번호는 [workspace_hash_post_password](../../src-tauri/src/commands/workspace_command.rs)에서 현재 작업의 [InnkEngine](../../src-tauri/src/workspace/profile/innk.rs)을 통해 Argon2id로 해시한다. 기존 해시는 [글 속성](../../src/workspace/Properties.svelte)에 표시하지 않는다. [setProtection](../../src/workspace/frontmatter.ts)은 명시적으로 확인한 개별 해제에서 `password_hash`를 제거하고 함께 설정된 `protected`도 끈다.

[post_state](../../inn-agent/src/frontmatter.rs)가 글 하나의 공개 상태와 보호 여부를 같은 YAML 머리말에서 읽는다. [에이전트](../../inn-agent/src/main.rs)는 `publications`의 `include_protection` 요청에 `PostStates`를 반환한다. 구버전 서버에서는 SFTP로 머리말을 읽는다. [목록](../../src/sidebar/TreeNode.svelte)과 [검색](../../src/sidebar/SearchResults.svelte)의 `lock`은 `is_hidden`, `is_draft`와 별개다. 구버전 검색 응답에 보호 정보가 빠져 있으면 검색 결과에 나타난 파일별로 한 번만 SFTP로 머리말을 읽는다.

[저장과 형식 검사](../../src-tauri/tests/workspace.rs) · [실제 링크와 응답](../../tests/windows_visibility.py) · [에이전트 전송량](../../tests/windows_agent.py) · [구현과 화면](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b79.md)

## CMS-46 · B80 공개 범위 선택

[PostVisibility](../../src/topbar/PostVisibility.svelte)의 `choose`는 일반 클릭으로 정한 다음 상태나 우클릭으로 고른 한 상태만 [togglePublication](../../src/workspace/frontmatter.ts)에 전달한다. 읽기와 편집 화면에서 같은 [saveMetadata](../../src/content/MainContent.svelte)를 사용한다. 저장에 성공하기 전에는 CodeMirror와 목록 상태를 바꾸지 않는다. 응답을 기다리는 동안 본문만 수정했다면 `mergeSavedHeader`로 저장된 머리말을 반영하고 새 본문 입력을 다음 저장에 유지한다. 같은 범위에 겹친 변경이 있으면 자동 저장을 중단한다.

[YAML 검사](../../tests/frontmatter.test.mjs) · [세 상태 전환](../../tests/windows_visibility.py) · [응답 표](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b80.md)

## CMS-47 · B83 공개 범위 순환과 잠금 종류 선택

[PostAction](../../src/topbar/PostAction.svelte)이 버튼의 클릭, 우클릭과 키보드를 처리한다. [PostVisibility](../../src/topbar/PostVisibility.svelte)는 공개 → 숨김 → 초안 → 공개 순서로 다음 항목을 정한다. 우클릭하면 곧바로 선택한 값만 저장한다. [PostProtection](../../src/topbar/PostProtection.svelte)은 공용 잠금을 지원하지 않는 서버에서 공용 항목을 비활성화한다. 개인에서 공용으로 변경할 때 확인을 받은 뒤 `setProtection`에서 해시 제거와 `protected: true`를 한 번에 저장한다.

[post_state](../../inn-agent/src/frontmatter.rs)가 보호된 글의 `individual` 값을 판정한다. [검색 응답](../../inn-agent/src/search.rs)에는 `draft`도 있다. 이전 에이전트가 보낸 보호 표시만으로 종류를 알 수 없으면 [editor_entries](../../src-tauri/src/workspace/mod.rs)가 해당 머리말만 읽는다. [Workspace::search](../../src-tauri/src/workspace/search.rs)는 검색할 때 파일당 한 번까지 보충한다. `PostLock::of`는 보호된 글에 `shared`, `individual`, 종류를 확인할 수 없으면 `unknown`을 반환한다.

[PostLabel](../../src/sidebar/PostLabel.svelte)이 탐색기와 검색에서 같은 표시를 사용한다. [createContentTree](../../src/workspace/contentTree.ts)의 `stopPublication` 구독은 펼친 적 없는 폴더에서 연 문서의 마지막 상태도 기억한다. 상태가 바뀌면 탐색기 행과 열린 검색을 갱신한다.

[목록 변경 검사](../../tests/content-tree.test.mjs) · [상태 조합](../../src-tauri/tests/workspace.rs) · [실제 앱과 서버](../../tests/windows_visibility.py) · [에이전트](../../tests/agent_binary.py) · [화면과 사용법](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b83.md)

## CMS-48 · B85 Windows SSH 키 교환

Windows MSVC 빌드에서 [Cargo 설정](../../.cargo/config.toml)이 libssh2의 Windows CNG 백엔드에 `LIBSSH2_ECDSA_WINCNG`를 전달한다. [open_session](../../src-tauri/src/services/ssh_service.rs)의 SSH 핸드셰이크가 ECDH를 제안할 수 있다. 지원하지 않는 서버와 공통 방식이 없으면 사용자 인증 전에 연결 오류를 반환한다.

동일한 모듈의 `b85_windows_ssh_supports_ecdh`가 빌드한 라이브러리의 지원 목록에서 `ecdh-sha2-nistp256`을 확인한다. [빌드와 실서버 검증](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b85.md)

## CMS-49 · B88 innk 첨부 이미지

1. [handlePaste와 attach](../../src/content/MainContent.svelte)는 원래의 선택 범위를 기록하고 업로드 중의 문서 변경을 반영한다. [imageChange](../../src/workspace/frontmatter.ts)가 본문 위치에 업로드에 성공한 링크를 한 번에 넣는다.
2. [Workspace::attach](../../src-tauri/src/workspace/assets.rs)는 글에 속한 경로에 파일을 쓰고 미저장 상태의 경로와 SHA-256을 작업 폴더별로 보관한다. `workspace_discard_images`는 최신 원문과 파일을 대조하고 이번 연결의 미저장 첨부만 정리한다.
3. [save_with_images](../../src-tauri/src/workspace/mod.rs)는 이전 글과 새 글의 첨부 경로를 비교한다. `image_changes`가 필요한 실행 취소 파일을 먼저 복원한다. 원문 버전을 확인하고 본문을 저장한 뒤 `finish_images`가 마지막 참조를 잃은 파일을 임시 보관하고 원본을 지운다. 이 단계가 실패하면 [workspace_save](../../src-tauri/src/commands/workspace_command.rs)는 새 버전과 `synced=false`를 돌려준다.
4. [move_post](../../src-tauri/src/workspace/move_post.rs)가 첨부 폴더를 글과 같이 옮긴다. [bundle_images와 remove_entry](../../src-tauri/src/workspace/entries.rs)는 첨부 폴더만 분리하는 동작을 차단하고 글 삭제 전에 폴더 내용을 검사한다.

[저장·이동·충돌 테스트](../../src-tauri/tests/workspace.rs) · [삽입 위치](../../tests/frontmatter.test.mjs) · [Windows 로컬·SFTP·inn-agent 테스트](../../tests/windows_attachments.py) · [사용법과 예외 처리](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b88.md)

## CMS-50 · B89 SSH 비밀번호 재입력

[decrypt_password](../../src-tauri/src/types/config/ssh_config.rs)는 읽지 못한 암호문을 Rust 메모리에만 따로 보관합니다. [connect](../../src/workspace/WorkspaceHost.svelte)는 해당 서버를 선택하면 연결 수정 화면을 엽니다. [update_entries](../../src-tauri/src/services/config_service.rs)는 같은 ID와 접속 대상의 암호문을 보존하고 새 비밀번호를 저장할 때 교체합니다. 회귀 테스트는 `b89_unreadable_password_is_isolated`입니다.

## CMS-51 · B90 탐색기 다중 선택과 일괄 이동·삭제

[treeSelection](../../src/sidebar/treeSelection.ts)의 pick과 marquee는 화면에 펼쳐진 순서로 선택하고 owner는 하위 항목을 선택된 상위 폴더에 연결합니다. [TreeNode](../../src/sidebar/TreeNode.svelte)는 나중에 로드한 하위 행도 표시합니다. 행의 왼쪽 들여쓰기와 오른쪽 12px 여백은 클릭하면 항목을 열고 드래그하면 박스 선택을 시작합니다. 폴더 화살표는 펼치기와 접기에만 씁니다. [일괄 작업](../../src/workspace/contentTree.ts)은 이름 충돌을 먼저 검사하고 기존 연결별 이동·삭제 API를 순서대로 호출합니다. 진행 중 오류가 나면 완료한 항목의 탭과 트리만 갱신합니다. [모델](../../tests/content-tree.test.mjs)과 [Windows 앱](../../tests/windows_selection.py)에서 확인합니다.

## CMS-52 · B91 innk 내장 실행기

사이트 폴더에서 `./innk start`로 실행하면 [control](../../src-tauri/src/services/server_control.py)이 사용자 서비스 설정이 없는 innk 사이트에서 `.innk.sock`을 먼저 확인합니다. 소켓 소유자가 SSH 계정과 일치해야 합니다. 운영 서버는 별도 관리 스크립트 없이 사이트 내부 소켓만 사용합니다. `.preview.sock`은 Hugo와 innk를 함께 띄우는 테스트 환경에서 사용합니다. [test_native_innk](../../tests/server_control.py)에서 폴더명과 무관하게 같은 소켓으로 상태 확인과 재시작을 요청하는지 검사합니다.

## CMS-53 · B92 프로젝트와 B93 댓글·방명록

[탐색기](../../src/workspace/contentTree.ts)의 `sectionOf`가 기본 구성에서 `projects` 경로를 분리합니다. [관리 탭](../../src/community/CommunityPanel.svelte)은 작업 ID와 작업 종류를 서버에 전달합니다. [manage](../../src-tauri/src/services/community.py)는 현재 사이트와 관리 서버의 DB가 일치할 때만 기존 관리 폼을 호출합니다. [Windows 검증](../../tests/windows_community.py)은 임시 DB로 삭제, 취소, 계정 차단과 해제를 확인합니다.

## B155 · 알림에 접속 IP와 추정 지역 표시

[알림 편집기](../../src/notifications/NotificationPanel.svelte)는 `defaults.supports_ip`와 `defaults.supports_location`에 따라 두 항목을 따로 표시합니다. `location_mode`가 `off`, `local`, `aggregate`이면 서버가 지역을 확인할 수 없는 경우를 안내합니다. [draft · preview](../../src/notifications/model.ts)는 지원하지 않는 옵션을 전송하지 않고 예시 값에서 꺼진 항목을 비웁니다. `{{ip}}`와 `{{location}}`, `{{country}}`, `{{region}}`, `{{city}}`를 문구와 JSON 값에 배치합니다. 지역 변수 하나를 넣으면 전체 지역 자동 추가를 생략합니다. [서버](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b155.md)가 통계용 지역 조회 한 번으로 채널별 발송과 방문 기록을 처리합니다.

[양식 테스트](../../tests/notifications.test.mjs)와 [Windows 실앱 테스트](../../tests/windows_notifications.py)는 두 항목의 조합, JSON에 넣은 단위, 누락 경고와 재저장을 검증합니다.

## B156 · 사이트 설정에 따른 콘텐츠 영역

1. [Layout::resolve](../../src-tauri/src/workspace/profile.rs)가 기존 TOML을 읽습니다. [sections::read](../../src-tauri/src/workspace/profile/innk/sections.rs)가 최상위 `sections`를 검증합니다. 항목별 ID·표시 이름·콘텐츠 상대 경로만 `WorkspaceCapabilities.content_sections`에 보냅니다. TOML 원문이나 파싱 오류의 원문은 화면에 포함하지 않습니다.
2. 연결별 `Box<dyn BlogEngine>`이 경로 규칙을 보관합니다. [InnkEngine::section](../../src-tauri/src/workspace/profile/innk.rs)은 첫 경로 요소와 영역 이름을 정확히 비교합니다. `fields`, `page_path`, `validate_path`, `validate_move`와 `validate_directory_change`에서 같은 정의를 사용합니다. 기존 [위치별 첨부 이동](../../src-tauri/src/workspace/move_post.rs) 규칙을 유지합니다.
3. [createContentTree](../../src/workspace/contentTree.ts)는 조회한 루트를 폴더별로 한 번 분리합니다. `folder = ""`가 나머지 항목을 받고 폴더가 없어도 제목을 표시합니다. `folder`가 폴더 파일 형식을 지정하고 `grouped`는 영역 표시를 담당합니다. `showSection`은 선택한 영역을 기록합니다. `load`는 캐시를 비운 후에도 다른 영역의 하위 폴더를 재조회하지 않고 펼침 상태를 보존합니다. [탐색기](../../src/sidebar/FileControlSection.svelte)와 [경로 입력](../../src/workspace/PathDialog.svelte)이 `sectionOf`를 공유합니다. 일괄 이동 전에 선택한 경로 전체를 검사합니다.
4. [VisitorPanel](../../src/visits/VisitorPanel.svelte)이 목록 주소와 표시 이름을 매핑합니다. [누적 통계](../../src-tauri/src/services/visitor_report.py)는 기존 기록에 제목과 경로가 필요할 때 전달받은 폴더 목록을 사용합니다. 과거 방문 로그의 경로는 변경하지 않습니다.

[워크스페이스 검사](../../src-tauri/tests/workspace.rs), [탐색기 검사](../../tests/content-tree.test.mjs), [실제 서버와 렌더링](../../src-tauri/tests/render_sites.rs), [Windows 로컬·SSH](../../tests/windows_sections.py), [사이트 보기와 활동 기록](../../tests/windows_activity.py)에서 검증합니다.

### B187 전용 폴더와 이전 주소

- [sections::read](../../src-tauri/src/workspace/profile/innk/sections.rs)가 `folder`, `url`, `layout`과 `paths`를 확인합니다. `menu`는 공개 메뉴에만 쓰며 에디터의 섹션 필터로 사용하지 않습니다. WebView에는 상대 폴더, ID, 표시명, 현재 URL, 블로그 글 여부를 전달합니다.
- [InnkEngine::route](../../src-tauri/src/workspace/profile/innk.rs)는 가장 먼저 물리 루트를 분리합니다. `blog/index.md`는 `/blog/index/`, `blog/a/index.md`는 `/blog/a/`입니다. [ContentSection::matches_url과 candidates](../../src-tauri/src/workspace/profile.rs)는 명시한 주소와 별칭을 먼저 적용하고, 여러 블로그 폴더가 URL 접두사를 공유하면 두 경로를 모두 확인합니다. [글 생성과 이동](../../src-tauri/src/workspace/mod.rs)은 게시 주소 충돌을 막고, [방문 기록](../../src-tauri/src/workspace/visits.rs)은 후보와 글 ID로 현재 파일을 찾습니다.
- [folderSections](../../src/workspace/explorerSections.ts)는 `explorer_folders_only = true`일 때 저장된 행만 씁니다. `explorer_root`가 있으면 `.` 행을 삽입하고, 둘 다 없으면 기존 추가 행을 병합합니다. [createContentTree](../../src/workspace/contentTree.ts)는 한 개의 경로만 등록해도 실제 폴더를 지연 조회합니다. 검색에서도 표시한 경로를 적용합니다.
- [로컬과 SSH 설정·재접속](../../tests/windows_section_paths.py) · [이전 통계 주소](../../tests/test_visits.py) · [서버 설정 예시](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b187.md)

## B168 블로그 폴더 순서

[Workspace::editor_entries](../../src-tauri/src/workspace/mod.rs)는 [InnkEngine::folder_order](../../src-tauri/src/workspace/profile/innk.rs)가 선택한 형제 폴더가 두 개 이상일 때만 순서를 요청합니다. 별도 콘텐츠 영역, 일반 파일, 검색용 `Workspace::list`에는 적용하지 않습니다. [정렬 함수](../../inn-agent/src/folder.rs)는 로컬, SFTP와 SSH 도우미가 공유합니다. `weight == 0`, `weight`, 소문자 표시 이름, 실제 이름 순의 키는 innk의 형제 정렬과 같습니다.

[Agent::publications](../../src-tauri/src/workspace/agent.rs)는 글 상태와 폴더 순서를 한 번에 받습니다. 이전 도우미가 추가 필드를 거부하면 그 연결에서는 기존 요청을 사용합니다. [order_menu_folders](../../src-tauri/src/workspace/folders.rs)는 응답이 요청한 이름의 순열인지 확인합니다. 순서가 누락되거나 잘못되면 직계 폴더의 `_index.md` 머리말을 직접 읽습니다. [contentTree.saveFolder](../../src/workspace/contentTree.ts)는 저장 성공 후 부모의 목록 캐시를 비웁니다. 처음 폴더 파일이 생긴 경우 해당 폴더도 갱신하며 현재 펼침 상태를 유지합니다.

[로컬](../../src-tauri/tests/workspace.rs) · [원격 왕복과 이전 도우미](../../tests/loopback_agent.py) · [탐색기 캐시](../../tests/content-tree.test.mjs) · [실제 앱](../../tests/windows_folders.py)

## B189 폴더 파일 규칙

[BlogEngine](../../src-tauri/src/workspace/profile.rs)은 사이트의 글과 폴더 형식을 해석한다. 로컬 디스크, SFTP, SSH 에이전트는 동일한 파일 규칙을 사용한다. 서버 이름이나 주소로 규칙을 고르지 않는다.

1. `WorkspaceCapabilities.tree_mode`가 트리 조회를 결정한다. `folder: Option<FolderSpec>`는 파일명과 웹 페이지 여부를 준다. 폴더를 선택했을 때 여는 동작은 INN에서 공통으로 처리한다. 일반 Markdown에는 명세가 없다. [createContentTree](../../src/workspace/contentTree.ts)와 탭은 이 명세를 공유한다. [visibleFiles](../../src/workspace/folderFiles.ts)는 원래 트리를 보존한 채 `inn.tree.folderFiles`를 화면에 반영한다.
2. [folder_snapshot](../../src-tauri/src/workspace/folders.rs)은 디렉터리와 연결에 정의된 파일명을 합친다. `folder_fields`에서 편집 항목을 받고, `Visibility`가 있는 경우만 상위 공개 범위를 조회한다. 경로, 상위 공개 범위, 파일 존재 여부와 내용을 조합해 폼의 버전을 정한다.
3. innk 원문은 `read_policy`와 `update_policy`로 진입해 폼과 같은 검증과 교체 절차를 따른다. 사용자가 직접 저장한다. Hugo 페이지 원문은 기존 편집기 API를 유지한다. 소개 글 속성을 저장할 때도 에이전트가 있으면 `Store::update`가 변경분을 보낸다. 한쪽에서 저장한 뒤 다른 쪽의 과거 버전을 쓰면 충돌로 처리한다.
4. 로컬 Hugo와 SFTP만 허용하는 등록 사이트는 `page_folder_order`로 폴더 소개 글의 순서와 날짜를 읽는다. 에이전트나 셸이 제공하는 일괄 정렬 정보가 있으면 개별 파일을 다시 읽지 않는다. [sort_tree](../../src-tauri/src/services/file_service.rs)는 파일마다 정렬 키를 한 번만 만든다.
5. [Windows 시나리오](../../tests/windows_folders.py)가 두 연결을 번갈아 열어 원문, 폼, 파일 표시와 재정렬을 검증한다. [SSH 테스트](../../tests/loopback_agent.py)에서 소개 페이지의 재다운로드와 전체 재전송을 검사한다.

## B190 탐색기 정렬과 원문 자동 열기

[ExplorerGroup::of](../../src-tauri/src/workspace/mod.rs)를 첫 정렬 키로 사용한다. `Workspace::entries`는 편집기 목록에서만 폴더 파일을 마지막에 두고, 일반 목록은 기존 정렬을 유지한다. 등록된 Hugo는 [build_file_tree](../../src-tauri/src/services/file_service.rs)에서 숨김 경로를 병합한 후 `sort_tree`로 각 단계의 폴더, 일반 글, 폴더 파일을 정렬한다. 글과 폴더의 `weight`와 날짜는 실제 저장 경로로 찾는다.

[selectNode](../../src/workspace/contentTree.ts)는 선택한 폴더의 목록을 기다린다. 화살표가 먼저 요청한 경우에도 같은 `listing`을 기다린다. 응답 전에 다른 항목을 선택하거나 폴더를 접거나 목록을 다시 불러오면 원문 탭을 열지 않는다. [onFileClick](../../src/sidebar/TreeNode.svelte)은 선택이 유효한 경우에만 기존 문서 전환 흐름으로 전달한다. 화살표, 전체 펼치기, 드래그, 다중 선택은 자동으로 파일을 열지 않는다.

[로컬과 Markdown 정렬](../../src-tauri/tests/workspace.rs) · [느린 응답과 요청 횟수](../../tests/content-tree.test.mjs) · [Windows 탐색기](../../tests/windows_folders.py) · [SSH와 숨김 글](../../tests/windows_agent.py)

## B191 innk에서 밑줄로 시작하는 폴더

1. [`validate_path`](../../src-tauri/src/workspace/profile/innk.rs)는 폴더 경로의 각 요소를 [`content_directory`](../../inn-agent/src/folder.rs)로 검사하고 글의 마지막 파일 이름만 `article_name`으로 판정한다. 영역 설정의 [`valid_folder`](../../src-tauri/src/workspace/profile/innk/sections.rs)에도 같은 디렉터리 규칙을 적용한다.
2. [`move_directory`와 `deletion_plan`](../../src-tauri/src/workspace/entries.rs)은 글 파일을 현재 연결의 규칙으로 판정한다. `_note.md`는 상위 폴더를 옮길 때 함께 옮긴다. 이런 파일이 남아 있으면 일괄 삭제를 거부한다. `_index.md`는 기존 폴더 설정 처리와 삭제 순서를 따른다.
3. [`inn-agent`의 `walk`와 `Publications`](../../inn-agent/src/main.rs)는 파일 종류를 확인하고 재귀 검색과 정렬을 처리한다. [워크스페이스](../../src-tauri/tests/workspace.rs), [원격 검색과 정렬](../../tests/loopback_agent.py), [폴더 생성과 이름 변경](../../tests/windows_folders.py), [블로그 영역의 글 생성](../../tests/windows_section_paths.py), [사이트 열기](../../tests/windows_agent.py)에서 확인한다.

## B192 폴더와 글 개수

[FolderSummary](../../src/workspace/FolderSummary.svelte)는 속성 창 안에서만 `workspace_folder_stats`를 호출한다. 연결 ID, 상대 경로, 요청 ID를 보내며 결과를 글 캐시나 폴더 설정 버전에 넣지 않는다. 창을 닫으면 진행 중인 조회를 취소하고 늦은 응답을 무시한다. [명령 처리](../../src-tauri/src/commands/workspace_command.rs)는 SFTP를 여러 단계로 나눠 중간에 워크스페이스 잠금을 돌려주고 연결을 다시 확인한다.

[FolderScan](../../src-tauri/src/workspace/folder_stats.rs)은 [inn-agent](../../inn-agent/src/main.rs)에 `folder_inventory` 한 건으로 현재 폴더와 Hugo 숨김 경로를 전달한다. 경로별 상태만 돌려받고, 에이전트가 없거나 이전 버전이면 [동일한 순회 코드](../../inn-agent/src/inventory.rs)를 INN에서 실행한다. [머리말 판정](../../inn-agent/src/frontmatter.rs)은 파일당 최대 256KiB를 읽는다. 변경 여부를 확인하는 폴더 원문과 집계용 머리말은 서로 다른 요청이다.

`FolderStats::count`가 연결의 경로 규칙을 적용하고 `direct`와 `total`에 각각 폴더 수, 글 자체 상태별 개수, 하위 정책까지 고려한 개수를 반환한다. [appliedCounts](../../src/workspace/folderProperties.ts)는 상위 제한과 폼에서 선택한 범위를 적용한다. 체크박스나 공개 범위를 눌러도 추가 요청은 없다.

[워크스페이스 집계](../../src-tauri/tests/folder_stats.rs) · [SSH 전송량과 이전 버전](../../tests/loopback_agent.py) · [로컬 화면](../../tests/windows_folder_stats.py) · [원격 화면](../../tests/windows_agent.py)

## B161–B163 폴더 속성

`Layout::resolve`가 사이트를 열 때 `innk::folder_navigation`으로 활성 테마만 한 번 읽어 글 속성의 `category` 표시 여부를 정합니다. [폴더 편집](../../src/workspace/FolderProperties.svelte)은 `folder`가 있는 연결에서 제공하며 저장할 수 있는 항목은 `FolderDocument.fields`를 따릅니다. `workspace_folder`와 `workspace_save_folder`가 [Workspace::folder와 save_folder](../../src-tauri/src/workspace/folders.rs)를 호출합니다.

innk에서는 상위 공개 범위와 원본으로 만든 버전을 재검사하고 [설정 원문](../../src/workspace/folderProperties.ts)의 해당 값만 바꿉니다. `_index.md` 생성·교체에는 첨부나 글 ID 생성 처리가 들어가지 않습니다. SFTP v3에서 덮어쓰기가 거부되면 [replace_policy](../../src-tauri/src/sftp_file.rs)가 기존 SSH 세션의 `mv -fT`로 같은 폴더 안에서 교체합니다. 이것도 불가능하면 기존 문서를 옮기지 않고 중단합니다. 폴더 삭제 계획에서도 정책 파일을 하위 항목보다 늦게 제거합니다.

`npm test`와 `cargo test --manifest-path src-tauri/Cargo.toml --locked --test workspace`에서 필드 보존, 이름 변경, 삭제, 잘못된 입력과 충돌을 확인합니다. `python tests/loopback_sftp.py`에서 원격 성공·실패를, `python tests/windows_folders.py`에서 실제 창을 검증합니다. 서버와의 호환성은 innk의 [check_workspace.py](https://git.dongkim.dev/blog/innk/-/blob/master/tools/check_workspace.py)로 확인합니다.
