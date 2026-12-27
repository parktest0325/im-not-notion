# im-not-notion

INN은 VS Code 스타일의 Markdown 편집기입니다. 왼쪽 아이콘으로 탐색기와 본문 검색을 전환하고, 왼쪽 아래 테마 버튼으로 시스템 설정·밝은 화면·어두운 화면을 선택합니다. 선택은 다음 실행에도 유지됩니다.

앱을 열면 마지막으로 사용한 서버에 로그인하거나 로컬 폴더를 다시 엽니다. 편집기 왼쪽 위의 **연결 메뉴 → 연결 추가**에서 SSH 서버와 폴더를 등록하세요. Hugo, innk, 일반 Markdown에서 같은 검색·태그 필터와 파일 트리를 사용합니다. 폴더 이름이나 아이콘을 누르면 펼쳐지고 같은 폴더를 다시 누르면 접힙니다. 글과 폴더는 끌어 옮기고 우클릭으로 관리할 수 있습니다.

innk의 [콘텐츠 영역](docs/guide/WORKSPACES.md#innk-콘텐츠-영역)은 사이트의 `config.toml`에서 정합니다. 기본값은 **블로그**와 **프로젝트**입니다. `project/`는 블로그 카테고리, `projects/`는 소개 글을 모은 독립 영역입니다. `sections`를 설정하면 로컬과 SSH 모두 지정한 이름과 순서로 영역을 표시합니다.

innk의 **글 속성**에서 [고정과 대표 이미지](docs/guide/WORKSPACES.md#innk-고정과-대표-이미지)를 설정할 수 있습니다. 실제 표시 위치는 테마가 정합니다.

Hugo와 innk의 탐색기에서 [폴더 파일과 원문 편집](docs/guide/WORKSPACES.md#폴더-파일과-원문-편집)을 같은 방식으로 사용할 수 있습니다. 각 폴더는 하위 폴더 → 일반 글 → `_index.md` 순으로 표시합니다. 폴더 이름을 누르면 해당 폴더의 `_index.md`가 원문 탭으로 열립니다. 탭을 유지하려면 왼쪽 화살표를 사용하세요. 섹션 제목을 우클릭해 **폴더 설정 파일 표시**를 끄면 이 기기의 모든 연결에서 파일 표시와 자동 열기가 함께 꺼집니다.

탐색기에서 **폴더 우클릭 → [폴더 속성](docs/guide/WORKSPACES.md#폴더와-글-개수)**으로 폴더 수와 글 파일의 공개·비공개·초안별 개수를 확인합니다. **하위 포함**을 끄면 바로 아래만 셉니다. innk의 폴더 설정을 바꿀 때는 저장 전에도 적용 후 개수를 확인할 수 있습니다.

innk에서 [`_memo`처럼 밑줄로 시작하는 폴더](docs/guide/WORKSPACES.md#innk-폴더-속성)도 만들고 검색할 수 있습니다. 폴더 이름만으로 글을 숨길 수는 없습니다.

innk의 탐색기에서 폴더를 우클릭해 [폴더 속성](docs/guide/WORKSPACES.md#innk-폴더-속성)을 열면 `_index.md`의 이름, 순서, 설명, 공개 범위를 관리할 수 있습니다. 비공개 폴더의 하위 글은 메뉴와 RSS에서 빠지고, 초안 폴더의 하위 글은 직접 열 수도 없습니다. 폴더 공개 범위에는 [B162](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b162.md) 이상 서버가 필요합니다.

폴더 메뉴를 쓰는 innk 사이트에서는 [탐색기의 블로그 폴더](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b168.md)도 메뉴 순서로 정렬됩니다. 순서나 표시 이름을 바꿔 저장하면 읽던 글을 유지하면서 해당 단계의 순서가 바로 바뀝니다. 탐색기에는 실제 폴더명이 표시됩니다.

사이드바의 **댓글·방명록**에서 댓글과 방명록을 조회·삭제하고 로그인 계정을 차단하거나 해제합니다. 계정 전체 삭제는 보호 댓글을 포함합니다. 서버의 `management_port`, 사이트 안의 상대 경로 `database`, Python 3이 필요합니다. 원격에서는 관리 포트를 공개하지 마세요.

탐색기에서 Ctrl+클릭으로 항목을 추가하거나 빼고, Shift+클릭으로 범위를 선택합니다. Ctrl+Shift+클릭은 범위를 추가합니다. 왼쪽 들여쓰기나 파일명 오른쪽 여백을 드래그하면 박스로 선택합니다. 파일명이 길어도 오른쪽 끝 12px은 선택에 쓸 수 있습니다. 섹션 제목이나 빈 배경을 우클릭해 **드래그 박스 선택**을 끌 수 있습니다. 폴더 선택에는 접힌 하위 항목도 포함됩니다. 선택한 파일명이나 아이콘을 끌어 한 번에 옮기고 Delete로 삭제 대상을 확인합니다.

다른 PC로 설정을 옮겨 저장된 SSH 비밀번호를 읽을 수 없으면 해당 서버의 연결 수정 화면이 열립니다. 비밀번호를 다시 입력하고 **저장 후 연결**을 누르세요. 창을 닫고 다른 연결을 선택해도 기존 암호문은 유지됩니다.

[새 글](docs/guide/WORKSPACES.md#글을-만들고-수정하기) 창에서는 파일명만 입력해도 됩니다. `.md`가 자동으로 붙고 제목은 확장자를 뺀 파일명으로 시작합니다. 저장 폴더를 바꾸려면 파일명 왼쪽의 경로를 누르세요. **새 폴더**로 만든 innk와 Hugo 폴더에는 `_index.md`도 생깁니다.

Hugo와 innk에서 탭 오른쪽의 **글 속성**을 누르면 제목과 날짜 등을 바로 수정할 수 있습니다. 본문은 더블 클릭해 편집하고 이미지는 붙여넣습니다. 다른 탭으로 이동해도 편집하던 글이 유지됩니다. 기본 5초 간격으로 열린 탭의 변경분을 저장합니다. 하단 **저장됨**이나 **변경 사항 있음**에서 [저장 간격과 닫을 때 자동 저장](docs/guide/WORKSPACES.md#자동저장-간격)을 설정할 수 있습니다. 탭을 닫거나 연결을 바꾸거나 앱을 종료할 때 남은 변경을 바로 저장하려면 **닫을 때 자동 저장**을 켜세요. `Ctrl+S`로 [글 저장 창](docs/guide/WORKSPACES.md#저장과-삭제-확인)을 열고 **사이트 보기**로 현재 글을 브라우저에서 확인할 수 있습니다.

- [이미지 편집](docs/guide/WORKSPACES.md#이미지-편집)은 편집 모드에서 그림에 마우스를 올리고 원문 버튼 옆의 톱니바퀴를 누릅니다. 설명, 정렬과 크기를 바꾸고 교체하거나 본문에서 제거할 수 있습니다. innk에서는 붙여넣은 파일이 글과 함께 이동합니다. 마지막 참조를 지우고 저장하면 글 전용 폴더의 파일도 삭제합니다. 프로젝트에도 UUID가 부여됩니다. 새 글의 전용 첨부 경로가 이미 있으면 다른 이름을 선택하세요. 같은 글에서 미리보기를 재사용하며 다른 글을 열면 캐시를 비웁니다. 새 Hugo 첨부는 로컬과 SSH 모두 글별 정적 폴더에 둡니다.
- [이모지와 특수문자](docs/guide/WORKSPACES.md#이모지와-특수문자)는 편집 중 **Ctrl+.**, **⌘+.** 또는 상태 표시줄에서 엽니다. 즐겨찾기 → 최근 → 전체 순으로 항목이 있는 탭이 커서 근처에 열립니다. 방향키나 마우스로 고른 문자를 본문에서 미리 보고 Enter로 확정합니다. `:rocket:`은 🚀로 입력됩니다. 코드 예시 안에서는 자동으로 바뀌지 않습니다.

읽기 화면에서 `Ctrl+F`를 누르면 [전체 글 검색](./docs/guide/WORKSPACES.md#사이드바로-글-찾기와-파일-관리)이 열립니다. 제목이나 본문 일부를 입력하고 `Enter`를 누르세요. 편집 중에는 `Ctrl+F`로 [현재 글을 찾고](./docs/guide/WORKSPACES.md#현재-글-찾기와-바꾸기) `Ctrl+H`로 바꿉니다. 편집을 유지하면서 여러 글을 검색하려면 왼쪽 돋보기를 누르세요.

[글 탭](./docs/guide/WORKSPACES.md#글-탭과-읽던-위치)에는 글 제목이 표시됩니다. 제목이 같은 탭끼리는 폴더나 파일명으로 구별합니다. 다른 탭으로 갔다 돌아오면 읽던 줄이 다시 보입니다.

`Ctrl+W`로 현재 탭을 닫고 `Ctrl+Shift+T`로 닫은 글을 다시 엽니다. 하단 상태바의 **일반 모드** 스위치로 [Vim 모드](./docs/guide/WORKSPACES.md#vim-모드와-탭-닫기)를 켜면 스위치가 파란색으로 바뀌고 옆에 `READ`, `NORMAL`, `INSERT` 등 현재 상태가 보입니다. 클릭이나 `h j k l`로 위치를 정하고 `i`로 글자 앞에, `a`로 뒤에 입력합니다. `Esc`로 편집기의 일반 모드에 돌아갑니다. `:42`는 원문 42번째 줄로 이동하고 `:w`는 저장 후 읽기 화면으로 돌아갑니다. `:wq`는 저장하고 현재 탭을 닫습니다. 스위치 옆 톱니바퀴에서 단축키마다 INN과 Vim의 우선순위를 바꿀 수 있습니다.

읽기 화면에서도 `v`로 글자, `Shift+V`로 줄, `Ctrl+V`로 직사각형을 선택하고 `y`로 복사할 수 있습니다. 2행에서 `3` → `y` → `↓`를 누르면 2~5행을 복사합니다. `p`나 `P`로 붙여넣으면 편집기가 열립니다. 입력 모드의 `Ctrl+V`는 클립보드 붙여넣기입니다.

긴 글을 읽거나 편집할 때는 오른쪽 [본문 미니맵](./docs/guide/WORKSPACES.md#본문-미니맵)에서 원하는 문단을 클릭하거나 현재 구간을 끌어 이동합니다.

[코드 블록 편집](./docs/guide/WORKSPACES.md#코드-블록-편집) 중에는 커서가 있는 블록의 시작과 끝 표시만 보입니다. 다른 블록은 코드만 표시합니다. [코드 블록 위아래](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b171.md)에 반 줄씩 여백이 있고, 가로로 스크롤해도 줄 번호는 왼쪽에 남습니다.

같은 SSH 계정에서 블로그를 여러 개 관리한다면 [사이트 설정 폴더](docs/guide/WORKSPACES.md#같은-계정에서-블로그-전환)를 연결마다 지정하세요. 비워 두면 SSH 홈 설정을 사용합니다.

왼쪽의 플러그인과 SSH 연결의 터미널·원격 파일 탐색기는 글 옆 탭으로 열립니다. 왼쪽 도구 버튼 옆에 현재 탭은 파란 선, 열어 둔 다른 탭은 회색 선으로 표시합니다. 탭을 바꿔도 실행 중인 셸과 파일 탐색 위치가 유지됩니다. 연결 관리에서 다른 서버의 설정을 읽어도 현재 작업은 유지됩니다. 서버 계정에서 해당 작업을 허용해야 합니다. 전원 버튼은 Windows 테스트 묶음과 SSH의 innk·Hugo를 사이트별로 재시작합니다. SSH 서버의 Python 3을 사용합니다. systemd 사용자 서비스인 경우 사이트 설정에 `blog.service`와 같은 이름을 지정하고 해당 서비스의 작업 디렉터리를 블로그 실행 폴더로 설정하세요. [연결별 동작](./docs/internal/WORKSPACES.md)을 참고하세요.

innk 글에서는 탭 오른쪽의 [공개 범위](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b80.md) 아이콘을 누르면 공개 → 숨김 → 초안 → 공개 순으로 즉시 저장합니다. 우클릭하면 원하는 상태를 직접 고릅니다. 숨긴 글은 주소를 알면 열리고 초안은 직접 주소도 열리지 않습니다. 등록된 Hugo의 눈 버튼은 지정한 숨김 폴더와 원래 위치 사이에서 글을 이동합니다.

[자물쇠](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b79.md)를 눌러 보호를 켜거나 끕니다. [우클릭](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b83.md)으로 서버의 **공용 비밀번호**나 이 글의 **개인 비밀번호**를 고릅니다. **글 속성**에서도 개인 비밀번호를 바꿀 수 있습니다. 목록과 검색에서 청록색 연필은 초안, 보라색 자물쇠는 공용 잠금, 분홍색 자물쇠는 개인 잠금입니다. 아이콘에 마우스를 올리거나 Tab으로 이동하면 설명이 나타납니다. 지원서를 보낼 때는 [innk 로컬 관리의 보호 글 공유](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b82.md)를 사용하세요.

**연결 관리 → 수정 → 사이트 → [탐색기 섹션](./docs/guide/WORKSPACES.md#탐색기-섹션)**에서 블로그, 프로젝트, 아카이브 등 모든 섹션의 표시 이름과 순서를 바꿉니다. `archive/git`처럼 하위 폴더를 따로 보거나 섹션을 제거해도 실제 글과 공개 주소는 유지됩니다. **나머지 글을 기본 폴더에 표시**를 끄면 등록한 폴더만 표시합니다. [전용 폴더 설정](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b187.md)에서는 블로그의 `blog/archive`와 Wayback의 `archive`가 구분됩니다.

[플러그인](./docs/guide/PLUGINS.md)은 로컬과 SSH의 Hugo·innk에서 사용할 수 있습니다. **플러그인 → 설치**로 각 사이트에 설치한 뒤 **Verify Image Links**, **Backup Now**, [**Deploy Theme**](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b72.md), [**Wayback**](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b73.md) 중 원하는 작업을 누르세요. Wayback의 웹 수집에는 monolith, Git 보관에는 Git과 SSH가 필요합니다. [회원 글 보관](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b184.md)은 **Archive URL → 로그인 정보 (선택)**에서 이번 수집에 쓸 요청 헤더를 입력합니다. [Wayback 4 사용법](./docs/guide/PLUGINS.md#wayback-4)에서 한 저장소 안에 폴더별로 원본을 모으는 방법을 확인하세요. 로컬에서는 PC의 Python 3으로 직접 실행합니다. innk 백업에는 Python 3.11 이상 또는 `tomli`가 필요합니다. 파일 훅과 서버 cron 예약은 SSH에서만 사용합니다. 예약에는 `crontab`, `flock`과 Python 3.8 이상이 필요합니다.

큰 글을 SSH로 자주 수정한다면 [inn-agent](./inn-agent/README.md)를 블로그 실행 폴더에 두고 **연결 관리 → 사이트 → inn-agent로 변경분 저장 및 검색**을 켜세요. 상태바에 `inn-agent`가 나타나면 같은 글을 다시 열 때 SHA-256을 확인하고 저장할 때 변경 구간만 보냅니다. 기본값은 일반 SFTP입니다.

[서버 연결과 글 작성](./docs/guide/WORKSPACES.md) · [설치와 실행](./docs/guide/GETTING_STARTED.md) · [편집기 구조와 테스트](./docs/internal/WORKSPACES.md)

Windows에서는 `npm run build:debug`로 화면을 내장한 앱을 만들고 [디버그 런처](./docs/guide/GETTING_STARTED.md#windows-디버그-독립-실행과-아이콘) `src-tauri\target\standalone-debug\im_not_notion.exe`를 엽니다. 앱을 켜 둔 채 다시 빌드할 수 있습니다. 작업을 저장하고 창을 닫은 뒤 같은 바로가기를 열면 새 버전이 실행됩니다.

Windows에서 두 엔진을 비교하려면 [INN 로컬 테스트 패키지](https://git.dongkim.dev/blog/innk/-/blob/master/tools/local_preview/template/README.md)의 `start.cmd`를 실행하세요. 처음에는 innk가 열립니다. 테스트용 `INN.local.exe`도 연결 추가와 관리를 지원합니다. 목록과 최근 연결은 실행 파일 옆 `INN.local.client.json`에 저장합니다. 추가한 SSH 서버에 저장하면 실제 원격 파일이 변경됩니다.

![INN에서 여러 글을 탭으로 열어 편집하는 화면](./docs/static/guide-workbench.png)

## DOCS
### Guide — 사용자 가이드

| Document | Description |
|----------|-------------|
| [GETTING_STARTED.md](./docs/guide/GETTING_STARTED.md) | 빌드, 설치, 실행 방법과 Windows 디버그 독립 실행 |
| [WORKSPACES.md](./docs/guide/WORKSPACES.md) | 서버별 사이트 연결, 초안, 글 속성, 이미지, 이동, 충돌 복구 |
| [SERVER_SETUP.md](./docs/guide/SERVER_SETUP.md) | 기존 Hugo 서버 구성 예시 |
| [PLUGINS.md](./docs/guide/PLUGINS.md) | Hugo·innk 플러그인 설치, 수동 실행과 예약 |

### Internal — 내부 동작 가이드

| Document | Description |
|----------|-------------|
| [WORKSPACES.md](./docs/internal/WORKSPACES.md) | 프로필, 작업 ID, 로컬·SFTP 저장, 검증 절차 |
| [ARCHITECTURE.md](./docs/internal/ARCHITECTURE.md) | Tech stack, 프로젝트 구조, 아키텍처, 데이터 흐름 |
| [IPC_API.md](./docs/internal/IPC_API.md) | Frontend ↔ Backend IPC 커맨드 레퍼런스 |
| [IMAGE_SYNC.md](./docs/internal/IMAGE_SYNC.md) | 등록된 Hugo 사이트의 이미지 저장과 동기화 |
| [PLUGIN.md](./docs/internal/PLUGIN.md) | 플러그인 시스템: manifest, trigger, JSON 프로토콜, 타입 |
| [MOVE_CONTENT_OPTIMIZATION.md](./docs/internal/MOVE_CONTENT_OPTIMIZATION.md) | move_content SFTP 호출 최적화 계획 |

### Development

| Document | Description |
|----------|-------------|
| [TODO.md](./docs/TODO.md) | 기능 추적, 리팩토링 노트 |

[플러그인 동기화](docs/guide/PLUGINS.md)는 PC와 서버에서 폴더 내용을 비교하고 두 방향으로 복사합니다. 확인 후 대상의 기존 일반 파일도 교체됩니다.

[innk 방문 통계](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b74.md)는 왼쪽 막대그래프를 눌러 엽니다. 처음에는 최근 24시간의 고유 IP와 조회 수를 표시합니다. 선택한 사이트에 Python 3과 sqlite3 모듈이 필요합니다. `visits = true`와 사이트 내부 `database`를 지정하세요. `visit_details = true`로 켠 뒤 재시작하면 이후 방문의 IP와 경로, 유입 사이트를 서버에 만료 없이 저장합니다. 원격 서버에서 집계한 결과와 현재 페이지를 받아 표시합니다.

[국가별 지도와 지역 상세](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b146.md)에서 나라를 선택하면 지역 경계와 도시별 출발점이 펼쳐집니다. 세계 지도에서는 국가별 대표점 하나를 사용합니다. [유입 경로](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b147.md)를 누르면 외부 사이트, 내부 이동, 직접 방문이나 출처 미상, 이전 기록을 구분해 볼 수 있습니다.

**방문 통계 → [방문 기록](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b154.md)**에서 잠금 화면, 비밀번호 실패, 인증 수단별 열람과 일반 방문을 구분합니다. **본문 열람 전체 → 비공개 글 → INN 제외**를 고르면 [사이트 보기로 연 방문](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b153.md)을 빼고 비공개 본문 열람을 확인할 수 있습니다. **조건으로 알림 만들기**를 누르면 같은 조건으로 알림을 편집할 수 있습니다. 이 단계에서 자동으로 저장하거나 발송하지 않습니다.

**방문 기록 → 접속 유형 → 자동화 추정**에서 [프로그램 이름](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b157.md)을 우클릭해 **필터 추가**를 고르면 해당 프로그램의 방문만 표시합니다. 이름을 알 수 없는 요청에는 **자동화 추정**만 표시합니다.

방문 기록에서 외부 도메인 위에 마우스를 올리면 [유입 주소](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b159.md)가 표시됩니다. 도메인을 우클릭해 **필터 추가**를 고르면 같은 호스트에서 온 방문을 모아 봅니다. 경로와 쿼리는 서버의 `visit_referrer` 설정과 브라우저가 전달한 주소에 따라 달라집니다.

[방문 통계의 글](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b169.md)을 클릭하면 INN에서 해당 파일을 엽니다. 외부 유입 도메인을 클릭하면 쿼리를 제외한 도메인과 경로를 Google에서 검색하고, IP를 클릭하면 IPinfo에서 조회합니다. 지도 클릭은 지도만 확대합니다.

[포함·제외 조건과 검색어](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b170.md)는 이 기기의 연결별 설정에 자동 저장됩니다. 다시 열면 같은 조건으로 최근 24시간을 표시합니다. 필터로 지정한 IP나 경로는 설정 파일에 평문으로 남습니다. **필터 초기화**는 현재 연결에 저장한 조건도 지웁니다.

방문 통계에서 프로그램 이름, IP, 유입 도메인 등을 우클릭해 [필터 추가 또는 제외](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b160.md)를 선택합니다. 예를 들어 **Facebook 미리보기**를 제외하면 다른 자동화 프로그램은 계속 표시됩니다.

접속 유형이나 프로그램 이름 위에 마우스를 올리면 [저장된 User-Agent](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b158.md)가 나옵니다. innk에서 `visit_details = true`와 함께 `visit_user_agent = "bots"` 또는 `"all"`을 설정한 뒤 서버를 재시작하세요. 기본값은 `"off"`입니다.

innk에 연결한 뒤 왼쪽 **[알림 설정](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b151.md)**을 열면 텔레그램과 HTTPS 웹훅을 등록할 수 있습니다. [활동과 범위, 유입, 접속 유형과 경로](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b152.md)를 조합하고 메시지와 JSON을 직접 작성하세요. 창 아래에서 **방문 알림**을 켜고 저장하면 다음 방문부터 INN을 종료해도 innk가 전송합니다. 테스트 전송은 꺼진 상태에서도 실제 수신처로 예시 한 건을 보내며 방문 알림 설정은 바꾸지 않습니다.

채널별로 [접속 IP와 추정 지역](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b155.md)을 각각 켜세요. 기본으로 꺼져 있습니다. `{{ip}}`는 IP, `{{location}}`은 국가·시도·도시 한 줄입니다. `{{country}}`, `{{region}}`, `{{city}}` 중 필요한 단위만 쓸 수도 있습니다. 지역은 방문 통계를 위해 이미 확인한 값을 사용합니다.

[대한민국 상세 지도](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b150.md)에서 도시를 선택하고 구역을 누르거나 휠로 확대하면 읍·면·동 경계까지 볼 수 있습니다. 구역에 마우스를 올려 전체 지명을 확인하세요. 지도 자료는 앱에 포함되며 아래쪽 **SGIS / vuski**에서 [출처와 이용 조건](src/visits/korea/README.md)을 확인할 수 있습니다.

[방문 지도](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b75.md)에서 휠로 확대·축소하고 드래그로 이동할 수 있습니다. 서버에 [DB-IP City Lite](https://db-ip.com/db/download/ip-to-city-lite) MMDB를 직접 설치하고 `geoip_db`와 `visit_map_auto = true`를 지정하면 서버가 자기 외부 IP로 위치를 추정합니다. 지도 아래 **도착 위치**에서 연결별로 좌표를 보정하거나 자동 위치로 복원할 수 있습니다. IP Geolocation by [DB-IP](https://db-ip.com/) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
