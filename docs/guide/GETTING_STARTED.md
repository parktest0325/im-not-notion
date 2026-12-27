# Getting Started

## 첫 실행

편집기가 바로 열립니다. 처음에는 왼쪽 위 **연결 선택 → 연결 추가**를 누르세요. SSH 서버는 **사이트 설정**에서 서버 종류와 폴더를 지정합니다. 로컬은 **로컬 폴더**에서 블로그 루트나 Markdown 폴더를 선택합니다. 다음 실행부터 마지막으로 연 항목에 자동으로 연결합니다. [연결, 검색과 파일 관리](WORKSPACES.md)

왼쪽 위 파일 아이콘을 누르면 탐색기를 접거나 펼칠 수 있습니다. 왼쪽 아래 모니터·해·달 아이콘으로 [편집기 테마](WORKSPACES.md#편집기-테마와-화면)를 바꿉니다.

## 사전 요구사항

| Tool | 용도 | 설치 |
|------|------|------|
| **Rust** (stable) | Backend 빌드 | [rustup.rs](https://rustup.rs/) |
| **Node.js** (18+) | Frontend 빌드 | [nodejs.org](https://nodejs.org/) |

---

## 개발 환경 실행

### macOS / Linux

```bash
# 1. Rust 설치
curl --proto '=https' --tlsv1.2 https://sh.rustup.rs -sSf | sh
. "$HOME/.cargo/env"

# 2. Node.js 설치 (https://nodejs.org/)

# 3. 의존성 설치 + 개발 서버 실행
npm install
npm run tauri dev
```

### Windows

Windows 10 이상에서 MSVC 도구 체인을 사용합니다. 저장소 루트나 `src-tauri`에서 빌드하면 [Cargo 설정](../../.cargo/config.toml)이 SSH용 ECDH 지원을 켭니다. 대상별 `CFLAGS`를 직접 지정했다면 `/DLIBSSH2_ECDSA_WINCNG`도 포함하세요. [연결 검사](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b85.md)

```powershell
# 1. Rust 설치: https://rustup.rs/ 에서 rustup-init.exe 다운로드 후 실행
# 2. Node.js 설치: https://nodejs.org/ 에서 LTS 버전 설치

# 3. 의존성 설치 + 개발 서버 실행
npm install
npm run tauri dev
```

개발 서버와 Tauri 창이 함께 열립니다. Vite 포트는 `5573`입니다.

### Windows 디버그 독립 실행과 아이콘

디버그 빌드는 INN 로고 오른쪽 아래에 **빨간 몬스터**가 붙습니다. 릴리스 빌드는 기존 흑백 아이콘을 유지합니다. 로컬 테스트 패키지의 `INN.local.exe`도 복사한 앱의 아이콘을 유지합니다.

개발 서버 없이 실행할 디버그 파일은 아래 명령으로 만듭니다.

```powershell
npm run build:debug
.\src-tauri\target\standalone-debug\im_not_notion.exe
```

바로가기를 `src-tauri\target\standalone-debug\im_not_notion.exe`에 연결하세요. 이 파일은 옆의 `current.txt`를 읽어 `payloads\<빌드 ID>\im_not_notion.exe`를 실행하는 고정 런처입니다. 런처만 다른 폴더에 복사하면 앱을 찾을 수 없습니다.

- 앱을 켜 둔 채 `npm run build:debug`를 실행해도 현재 창과 편집 내용은 그대로입니다. 작업을 저장하고 창을 닫은 다음 같은 바로가기를 열면 새 버전이 적용됩니다.
- 현재 버전과 직전 버전을 보관합니다. 더 오래된 버전이 실행 중이면 종료한 뒤 다음 빌드가 성공할 때 정리합니다.
- 예전 단일 실행 파일을 처음 교체할 때 파일 잠금 오류가 나면 기존 창을 한 번 닫고 다시 빌드하세요. 이후에는 창을 닫지 않아도 됩니다.
- `cargo test`와 `npm run tauri dev`가 사용하는 `target\debug`의 앱은 `localhost:5573`을 찾을 수 있습니다. 개발 서버 없이 쓰려면 위의 고정 런처를 사용하세요.

[아이콘 미리보기와 검증 방법](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b76.md)

---

## 프로덕션 빌드

```bash
npm run tauri build
```

빌드 결과물:
- **macOS**: `src-tauri/target/release/bundle/dmg/`
- **Windows**: `src-tauri/target/release/bundle/msi/` 또는 `nsis/`
- **Linux**: `src-tauri/target/release/bundle/deb/` 또는 `appimage/`

---

## 설치 & 실행

### Windows

릴리즈 파일(`.msi` 또는 `.exe`)을 다운로드하여 설치하거나, 위 빌드 명령으로 직접 빌드.

### macOS

이 앱은 서명되지 않은 앱이므로 처음 실행 시 아래 명령이 필요합니다:

```bash
xattr -d com.apple.quarantine /path/to/im-not-notion.app
```

---

## 개발 스크립트

| 명령 | 설명 |
|------|------|
| `npm run tauri dev` | 개발 서버 (hot reload) |
| `npm run tauri build` | 프로덕션 빌드 |
| `npm run build` | Frontend만 빌드 (Vite) |
| `npm run typeshare` | Rust 타입 → TypeScript 자동 생성 (`src/types/generated.ts`) |
| `cargo check --locked --manifest-path src-tauri/Cargo.toml` | Backend 타입 체크 |
| `npm run check` · `npm test` | Svelte 검사와 글 속성 테스트 |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | 공통 편집기와 기존 설정의 회귀 검사 |
| `python tests/loopback_sftp.py` | 임시 SFTP 서버에서 파일 교체와 서버 전환 확인 |
| `npm run tauri build -- --no-bundle` | 설치 패키지 없이 릴리스 실행 파일 빌드 |
| `npm run build:debug` | Windows에서 앱을 켜 둔 채 디버그 버전을 빌드하고 다음 실행에 적용 |
| `npm run icon:debug` | 로고나 폴더 원본을 바꾼 뒤 디버그 아이콘 재생성 |

[검증 환경과 별도 통합 테스트](../internal/WORKSPACES.md)를 참고하세요. SFTP 테스트는 Python과 `paramiko`를 사용하며 Windows 창 아이콘 테스트에는 `playwright`도 필요합니다. 타입 재생성에는 `typeshare-cli`가 필요합니다.

---

## 다음 단계

- 서버 초기 세팅: [SERVER_SETUP.md](./SERVER_SETUP.md)
- 전체 아키텍처: [../internal/ARCHITECTURE.md](../internal/ARCHITECTURE.md)
