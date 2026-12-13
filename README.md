# im-not-notion

Hugo와 innk의 Markdown 글을 관리하는 Tauri 데스크톱 앱입니다. 등록된 SSH 서버에 연결하거나 로컬 사이트 폴더를 열어 같은 편집기로 글을 작성합니다. 서버마다 처음 한 번 연결할 사이트를 지정하면 다음 실행부터 최근 서버의 글 규칙을 적용합니다.

[서버 연결과 글 작성](./docs/guide/WORKSPACES.md) · [설치와 실행](./docs/guide/GETTING_STARTED.md) · [편집기 구조와 테스트](./docs/internal/WORKSPACES.md)

Windows에서 두 엔진을 바로 비교하려면 [INN 로컬 테스트 패키지](https://git.dongkim.dev/blog/innk/-/blob/master/tools/local_preview/template/README.md)의 `start.cmd`를 실행하세요. `INN.local.exe`는 패키지의 두 테스트 폴더만 사용합니다. 개인 서버 목록과 글은 그대로 유지됩니다.

![서버에 연결한 innk의 글과 속성 편집 화면](./docs/static/guide-innk.png)

## DOCS
### Guide — 사용자 가이드

| Document | Description |
|----------|-------------|
| [GETTING_STARTED.md](./docs/guide/GETTING_STARTED.md) | 빌드, 설치, 실행 방법 |
| [WORKSPACES.md](./docs/guide/WORKSPACES.md) | 서버별 사이트 연결, 초안, 글 속성, 이미지, 이동, 충돌 복구 |
| [SERVER_SETUP.md](./docs/guide/SERVER_SETUP.md) | 기존 Hugo 서버 구성 예시 |
| [PLUGINS.md](./docs/guide/PLUGINS.md) | Hugo 플러그인 사용 가이드 (autopush, autosquash, backup, image-link) |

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
