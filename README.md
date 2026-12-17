# im-not-notion

INN은 VS Code 스타일의 Markdown 편집기입니다. 왼쪽 아이콘으로 탐색기와 본문 검색을 전환하고, 왼쪽 아래 테마 버튼으로 시스템 설정·밝은 화면·어두운 화면을 선택합니다. 선택은 다음 실행에도 유지됩니다.

앱을 열면 마지막으로 사용한 서버에 로그인하거나 로컬 폴더를 다시 엽니다. 편집기 왼쪽 위의 **연결 메뉴 → 연결 추가**에서 SSH 서버와 폴더를 등록하세요. Hugo, innk, 일반 Markdown에서 같은 검색·태그 필터와 파일 트리를 사용합니다. 폴더 이름이나 아이콘을 누르면 펼쳐지고 같은 폴더를 다시 누르면 접힙니다. 글과 폴더는 끌어 옮기고 우클릭으로 관리할 수 있습니다.

Hugo와 innk에서 탭 오른쪽의 **글 속성**을 누르면 제목과 날짜 등을 바로 수정할 수 있습니다. 본문은 더블 클릭해 편집하고 이미지는 붙여넣습니다. 변경 내용은 5초 간격으로 자동 저장합니다. `Ctrl+S`로 [글 저장 창](docs/guide/WORKSPACES.md#저장과-삭제-확인)을 열고 **사이트 보기**로 현재 글을 브라우저에서 확인할 수 있습니다.

- [이미지 편집](docs/guide/WORKSPACES.md#이미지-편집)은 그림을 한 번 클릭합니다. 설명, 정렬과 크기를 바꾸고 교체하거나 본문에서 제거할 수 있습니다. innk에서는 붙여넣은 파일이 글과 함께 이동합니다. 마지막 참조를 지우고 저장하면 글 전용 폴더의 파일도 삭제합니다. 새 Hugo 첨부는 로컬과 SSH 모두 글별 정적 폴더에 둡니다.
- [이모지와 특수문자](docs/guide/WORKSPACES.md#이모지와-특수문자)는 편집 중 **Ctrl+.**, **⌘+.** 또는 상태 표시줄에서 엽니다. 즐겨찾기 → 최근 → 전체 순으로 항목이 있는 탭이 커서 근처에 열립니다. 방향키나 마우스로 고른 문자를 본문에서 미리 보고 Enter로 확정합니다. `:rocket:`은 🚀로 입력됩니다. 코드 예시 안에서는 자동으로 바뀌지 않습니다.

왼쪽 돋보기로 여러 글의 일치한 줄을 찾습니다. [현재 글 찾기와 바꾸기](./docs/guide/WORKSPACES.md#현재-글-찾기와-바꾸기)는 본문을 편집할 때 `Ctrl+F`와 `Ctrl+H`로 엽니다. `Esc`를 누르면 검색을 닫고 편집을 계속합니다.

긴 글을 읽거나 편집할 때는 오른쪽 [본문 미니맵](./docs/guide/WORKSPACES.md#본문-미니맵)에서 원하는 문단을 클릭하거나 현재 구간을 끌어 이동합니다.

[코드 블록 편집](./docs/guide/WORKSPACES.md#코드-블록-편집) 중에는 커서가 있는 블록의 시작과 끝 표시만 보입니다. 다른 블록은 코드만 표시합니다.

같은 SSH 계정에서 블로그를 여러 개 관리한다면 [사이트 설정 폴더](docs/guide/WORKSPACES.md#같은-계정에서-블로그-전환)를 연결마다 지정하세요. 비워 두면 SSH 홈 설정을 사용합니다.

왼쪽의 플러그인과 SSH 연결의 터미널·원격 파일 탐색기는 글 옆 탭으로 열립니다. 왼쪽 도구 버튼 옆에 현재 탭은 파란 선, 열어 둔 다른 탭은 회색 선으로 표시합니다. 탭을 바꿔도 실행 중인 셸과 파일 탐색 위치가 유지됩니다. 연결 관리에서 다른 서버의 설정을 읽어도 현재 작업은 유지됩니다. 서버 계정에서 해당 작업을 허용해야 합니다. 전원 버튼은 Windows 테스트 묶음과 SSH의 innk·Hugo를 사이트별로 재시작합니다. SSH 서버의 Python 3을 사용합니다. systemd 사용자 서비스인 경우 사이트 설정에 `blog.service`와 같은 이름을 지정하고 해당 서비스의 작업 디렉터리를 블로그 실행 폴더로 설정하세요. [연결별 동작](./docs/internal/WORKSPACES.md)을 참고하세요.

innk 글에서는 탭 오른쪽의 [공개 범위](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b80.md) 아이콘을 누르면 공개 → 숨김 → 초안 → 공개 순으로 즉시 저장합니다. 우클릭하면 원하는 상태를 직접 고릅니다. 숨긴 글은 주소를 알면 열리고 초안은 직접 주소도 열리지 않습니다. 등록된 Hugo의 눈 버튼은 지정한 숨김 폴더와 원래 위치 사이에서 글을 이동합니다.

[자물쇠](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b79.md)를 눌러 보호를 켜거나 끕니다. [우클릭](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b83.md)으로 서버의 **공용 비밀번호**나 이 글의 **개인 비밀번호**를 고릅니다. **글 속성**에서도 개인 비밀번호를 바꿀 수 있습니다. 목록과 검색에서 청록색 연필은 초안, 보라색 자물쇠는 공용 잠금, 분홍색 자물쇠는 개인 잠금입니다. 아이콘에 마우스를 올리거나 Tab으로 이동하면 설명이 나타납니다. 지원서를 보낼 때는 [innk 로컬 관리의 보호 글 공유](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b82.md)를 사용하세요.

[플러그인](./docs/guide/PLUGINS.md)은 로컬과 SSH의 Hugo·innk에서 사용할 수 있습니다. **플러그인 → 설치**로 각 사이트에 설치한 뒤 **Verify Image Links**, **Backup Now**, [**Deploy Theme**](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b72.md), [**Wayback**](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b73.md) 중 원하는 작업을 누르세요. Wayback에는 monolith가 필요합니다. 로컬에서는 PC의 Python 3으로 직접 실행합니다. innk 백업에는 Python 3.11 이상 또는 `tomli`가 필요합니다. 파일 훅과 서버 cron 예약은 SSH에서만 사용합니다. 예약에는 `crontab`, `flock`과 Python 3.8 이상이 필요합니다.

큰 글을 SSH로 자주 수정한다면 [inn-agent](./inn-agent/README.md)를 블로그 실행 폴더에 두고 **연결 관리 → 사이트 → inn-agent로 변경분 저장 및 검색**을 켜세요. 상태바에 `inn-agent`가 나타나면 같은 글을 다시 열 때 SHA-256을 확인하고 저장할 때 변경 구간만 보냅니다. 기본값은 일반 SFTP입니다.

[서버 연결과 글 작성](./docs/guide/WORKSPACES.md) · [설치와 실행](./docs/guide/GETTING_STARTED.md) · [편집기 구조와 테스트](./docs/internal/WORKSPACES.md)

Windows에서 두 엔진을 비교하려면 [INN 로컬 테스트 패키지](https://git.dongkim.dev/blog/innk/-/blob/master/tools/local_preview/template/README.md)의 `start.cmd`를 실행하세요. 처음에는 innk가 열립니다. 테스트용 `INN.local.exe`도 연결 추가와 관리를 지원합니다. 목록과 최근 연결은 실행 파일 옆 `INN.local.client.json`에 저장합니다. 추가한 SSH 서버에 저장하면 실제 원격 파일이 변경됩니다.

![INN에서 여러 글을 탭으로 열어 편집하는 화면](./docs/static/guide-workbench.png)

## DOCS
### Guide — 사용자 가이드

| Document | Description |
|----------|-------------|
| [GETTING_STARTED.md](./docs/guide/GETTING_STARTED.md) | 빌드, 설치, 실행 방법과 Windows 디버그 아이콘 |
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

[innk 방문 통계](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b74.md)는 왼쪽 막대그래프를 눌러 엽니다. 처음에는 최근 7일의 고유 IP와 조회 수를 표시합니다. 선택한 사이트에 Python 3과 sqlite3 모듈이 필요합니다. `visits = true`와 사이트 내부 `database`를 지정하세요. `visit_details = true`로 켠 뒤 재시작하면 이후 방문의 IP와 경로를 서버에 만료 없이 저장합니다. 원격 서버에서 집계한 결과와 현재 페이지를 받아 표시합니다.

[방문 지도](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b75.md)에서 휠로 확대·축소하고 드래그로 이동할 수 있습니다. 서버에 [DB-IP City Lite](https://db-ip.com/db/download/ip-to-city-lite) MMDB를 직접 설치하고 `geoip_db`와 `visit_map_auto = true`를 지정하면 서버가 자기 외부 IP로 위치를 추정합니다. 지도 아래 **도착 위치**에서 연결별로 좌표를 보정하거나 자동 위치로 복원할 수 있습니다. IP Geolocation by [DB-IP](https://db-ip.com/) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
