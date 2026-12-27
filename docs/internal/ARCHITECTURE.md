# Architecture

[현재 서버별 편집 구현](WORKSPACES.md) · [파일 열기와 설정](../guide/WORKSPACES.md) · [명령과 반환 타입](IPC_API.md)

## 1. Tech Stack

### Frontend
| Technology | Version | Role |
|-----------|---------|------|
| Svelte | 4.2.8 | Reactive UI framework |
| TypeScript | 5.0.2 | Type-safe JavaScript |
| Vite | 5.0.0 | Build tool / dev server (port 5573) |
| Tailwind CSS | 3.4.1 | Utility-first CSS |
| PostCSS | 8.4.35 | CSS processing |
| lucide-svelte | 1.x | Icon library |
| CodeMirror | 6.x | Markdown editor |
| yaml | 2.x | Source ranges for YAML property editing |
| uuid | 9.0.1 | UUID generation |

### Backend
| Technology | Version | Role |
|-----------|---------|------|
| Rust | Edition 2021 | System language |
| Tauri | 2.x | Desktop framework (Webview wrapper) |
| ssh2 | 0.9.4 | SSH/SFTP client |
| serde + serde_json | 1.x | JSON serialization |
| aes-gcm | 0.10.3 | AES-256-GCM encryption |
| sha2 | 0.10.8 | SHA-256 document revisions and key derivation |
| pulldown-cmark | 0.13 | Markdown link offsets for asset moves |
| toml + serde_yaml_ng | 0.9 + 0.10 | Site settings and innk metadata |
| base64 | 0.22.0 | Base64 encoding |
| dirs-next | 2 | Cross-platform home directory |
| indexmap | 2.10.0 | Ordered JSON maps |
| image | 0.25.0 | Image processing |
| once_cell | 1.19.0 | Lazy static initialization |
| anyhow | 1.0.80 | Error handling |
| ureq | 2.x | HTTP client (URL download) |
| typeshare | 1.x | Rust → TypeScript type generation |

---

## 2. Project Structure

### Top-Level Layout

```
im-not-notion/
├── src/                    # Frontend (Svelte + TypeScript)
├── src-tauri/              # Backend (Rust + Tauri 2.x)
├── inn-agent/              # Optional SSH helper and common protocol
├── public/                 # Static assets (SVGs)
├── plugins/                # Plugin source (local development)
├── docs/                   # Documentation
├── dist/                   # Vite build output
├── index.html              # Entry HTML
├── package.json            # Frontend dependencies & scripts
├── vite.config.ts          # Vite config (port 5573, base: '')
├── svelte.config.js        # Svelte preprocessor
├── tailwind.config.js      # Tailwind CSS
├── tsconfig.json           # TypeScript
└── postcss.config.js       # PostCSS (tailwind + autoprefixer)
```

### Frontend (`src/`)

```
src/
├── main.ts                 # Mounts workspace/WorkspaceHost.svelte
├── App.svelte              # One instance per opened workspace
├── stores.ts               # Svelte writable stores (global state)
├── workspace/
│   ├── WorkspaceHost.svelte, ConnectionMenu.svelte, ConnectionFields.svelte
│   ├── session.ts           # Editor state scoped to one workspace
│   ├── api.ts               # IPC via workspace ID and document revision
│   ├── serverTools.ts       # Commands bound to the opened workspace
│   ├── PathDialog.svelte    # New files, directories and moves
│   ├── contentTree.ts       # Shared per-session tree, filters and operations
│   └── Properties.svelte, frontmatter.ts      # YAML editing by source range
├── theme.ts                # Theme toggle logic (system/light/dark, localStorage)
├── shortcut.ts             # Keyboard shortcut registry (registerAction/unregisterAction)
├── app.css                 # Global styles (Tailwind directives)
├── styles.css              # Theme CSS variables (light + dark mode)
│
├── fonts/
│   ├── D2Coding-Ver1.3.2-20180524.ttf
│   └── D2CodingBold-Ver1.3.2-20180524.ttf
│
├── types/
│   ├── generated.ts            # Auto-generated from Rust (#[typeshare])
│   ├── setting.ts              # Re-exports + createDefault* helpers
│   ├── svelte-icons.d.ts       # svelte-icons type declarations
│   ├── uuid.d.ts               # uuid type declarations
│   └── vite-env.d.ts           # Vite type declarations
│
├── sidebar/
│   ├── Sidebar.svelte          # Sidebar container + navigation
│   ├── Buttons.svelte          # Control buttons (settings, terminal, server, trash, reboot)
│   ├── FileControlSection.svelte  # File browser (search + refresh + tree)
│   ├── SearchResults.svelte     # Matching lines grouped into collapsible files
│   ├── searchResults.ts         # Literal highlights and excerpts
│   ├── TreeNode.svelte         # Recursive file tree node (context menu: create/delete/rename)
│   ├── PluginPanel.svelte      # Plugin management UI
│   ├── HugoSetup.svelte        # Hugo setup wizard (새 사이트 / 기존 사이트 확인)
│   ├── SettingsPopup.svelte    # SSH, site and shortcut settings
│   ├── PluginInputPopup.svelte # Manual plugin input form
│   ├── PluginResultPopup.svelte # ShowResult result display popup
│   ├── PluginDownloadPopup.svelte # Plugin download files popup
│   ├── PluginProgressModal.svelte # Plugin progress event modal
│   ├── PluginPromptModal.svelte  # Plugin prompt (confirm/select/input)
│   ├── TerminalPane.svelte    # SSH terminal emulator
│   └── RebootPopup.svelte      # Server reboot controls
│
├── content/
│   ├── MainContent.svelte      # CodeMirror editor and preview, auto-save every 5s
│   ├── FindPanel.svelte        # CodeMirror find and replace widget
│   ├── codeFences.ts           # Shared fence boundaries and cursor-based display
│   ├── inlineImages.ts         # Shared preview and editor image ranges
│   ├── markdownEditor.ts      # CodeMirror extensions and highlighting
│   └── CharacterPalette.svelte # B64. Character picker anchored to the caret
│
├── topbar/
│   └── TopBar.svelte           # File path display, browser open, hide/show toggle
│
├── component/
│   ├── Popup.svelte            # B65. Modal frame and keyboard behavior
│   ├── ConfirmModal.svelte     # Save, discard, reload and destructive actions
│   ├── dialogs.ts              # Focus, dialog stack and context menu placement
│   └── Toast.svelte            # Toast notification (fly transition, auto-dismiss)
│
└── resource/
    ├── LogoSVG.svelte          # Logo SVG component
    └── MarkdownIcon.svelte     # Shared Markdown marker for files, tabs and paths
```

### Backend (`src-tauri/`)

```
src-tauri/
├── Cargo.toml              # Rust dependencies
├── tauri.conf.json         # Tauri app config (window 1024x768, bundle settings)
├── build.rs                # Tauri build script
├── icons/                  # App icons
│
└── src/
    ├── main.rs             # Entry: Tauri builder + IPC handler registration
    ├── lib.rs              # Shared editor library
    ├── sftp_file.rs        # Checked remote replacement for posts and site settings
    ├── workspace/
    │   ├── mod.rs           # Opened site, reads, edits and revision checks
    │   ├── profile.rs       # BlogEngine, WorkspaceCapabilities and PostField
    │   ├── profile/         # markdown.rs, hugo.rs and innk.rs
    │   ├── store.rs         # Common checks, storage and agent selection
    │   ├── store/           # local.rs and sftp.rs implement Storage
    │   └── agent.rs         # Optional SSH protocol for B53
    │
    ├── commands/           # Tauri IPC command handlers (frontend에서 invoke)
    │   ├── mod.rs
    │   ├── config_command.rs   # Settings dialog and server connections
    │   ├── workspace_command.rs # Workspace ID, revision checks, file operations
    │   ├── file_command.rs     # Hugo hidden paths, pasted images, plugin downloads
    │   ├── transfer_command.rs # Remote explorer
    │   ├── ssh_command.rs      # restart_server, check_server
    │   ├── setup_command.rs    # check_prerequisites ~ install_theme (10 commands)
    │   ├── pty_command.rs      # start/write/resize/stop PTY
    │   └── plugin_command.rs   # list/install/uninstall/enable/disable/run plugins + cron
    │
    ├── services/           # Business logic layer
    │   ├── mod.rs
    │   ├── config_service.rs   # Config load/save (local + remote SFTP)
    │   ├── workspace_service.rs # Saved server ID to opened site
    │   ├── ssh_service.rs      # SSH session singleton (Mutex), channel/SFTP operations
    │   ├── tree_service.rs     # ContentTree, Folders and Sections
    │   ├── file_service.rs     # Registered Hugo operations and post-save hooks
    │   ├── setup_service.rs    # Hugo installation, site creation, theme install
    │   ├── pty_service.rs      # PTY session management over SSH
    │   └── plugin_service.rs   # Plugin discovery, execution, hooks, cron
    │
    ├── types/              # Data structures
    │   ├── mod.rs
    │   ├── plugin.rs           # PluginManifest, Trigger, HookEvent, PluginAction
    │   └── config/
    │       ├── mod.rs
    │       ├── app_config.rs       # AppConfig (frontend-facing unified config)
    │       ├── client_config.rs    # ClientConfig (local ~/.inn_config.json)
    │       ├── server_config.rs    # ServerConfig (remote site directory, defaults to home)
    │       ├── server_entry.rs     # ServerEntry (multi-server management)
    │       ├── ssh_config.rs       # SshConfig (host, port, username, encrypted password)
    │       └── cms_config.rs       # SiteEngine, CmsConfig, HugoConfig, InnkConfig
    │
    └── utils/              # Utility modules
        ├── mod.rs
        ├── crypto.rs           # AES-256-GCM encryption (device UUID key derivation)
        └── error.rs            # IntoInvokeError trait
```

---

## 3. Architecture Overview

```text
Tauri webview
  WorkspaceHost → workspace_sites → chooseConnection
  └─ ConnectionMenu → workspace_open_server(serverId)
                     ├─ SSH → SFTP 홈의 사이트 설정
                     └─ 폴더 → TOML 판별 또는 일반 Markdown
                                ↓
  App / CodeMirror ↔ workspace_command ↔ Workspace
                                             ├─ profile  글 규칙
                                             ├─ store    로컬 파일 또는 SFTP
                                             └─ assets   이미지와 글 이동
```

각 사이트는 자기 파일을 읽어 렌더링한다. 앱이 열려 있지 않아도 Hugo와 innk를 실행할 수 있다. 두 엔진 간의 자동 변환이나 글 동기화는 수행하지 않는다.

## 4. Component Hierarchy

```text
WorkspaceHost
├── SettingsPopup
│   └── HugoSetup  (Hugo 사이트 설정)
└── App            (열린 작업 ID로 구분)
    ├── Sidebar
    │   ├── ConnectionMenu, Buttons
    │   └── FileControlSection → TreeNode, SearchResults, PathDialog
    ├── TopBar → TabBar
    ├── MainContent → CodeMirror, FindPanel, Properties, CharacterPalette, ConfirmModal
    └── StatusBar, Toast
```

## 5. Data Flow

### 5.1 앱 시작과 설정

`workspace_sites`는 연결 이름, ID, 최근 사용 여부를 돌려준다. 서버에 접속할 때 `connect_saved_server`가 해당 연결의 `remote_site_dir`에서 `.inn_server_config.json`을 읽는다. 폴더를 생략하면 SFTP 홈을 사용한다. `workspace_open_server`는 `OpenedWorkspace`에 사이트 정보와 사용 가능한 사이트 주소, 실행 폴더, 단축키와 필요한 경우 Hugo 도구 설정을 담는다. `save_servers`는 PC의 등록 목록, `save_config`는 활성 서버의 사이트 설정을 갱신한다.

### 5.2 파일 목록

`contentTree`가 작업별로 목록·펼침 상태·진행 중 요청을 관리한다. `workspace_list`는 [ContentTree](../../src-tauri/src/services/tree_service.rs)에 위임한다. 일반 폴더는 펼친 위치만 읽고 등록한 SSH Hugo는 공개 섹션과 숨김 폴더를 병합한다. 셸을 사용할 수 없으면 SFTP로 섹션과 검색 결과를 읽는다.

### 5.3 파일 편집과 저장

`workspace_read`는 [엔진별 속성 목록](WORKSPACES.md), UTF-8 원문, SHA-256 지문, 숨김 여부와 현재 글의 주소를 반환한다. [탭 줄](../../src/topbar/TopBar.svelte)에 사이트 보기와 글 속성을 표시하고 저장 상태와 코드 줄 바꿈은 하단에 표시한다. CodeMirror 입력과 속성 양식은 [탭별 편집 상태](../../src/content/tabDocument.ts)를 갱신한다. 화면에는 한 편집기만 두고, 전환 시 변경분과 커서 위치, 실행 취소 기록을 해당 탭에 보관한다. [이 기기에 설정한 자동저장](WORKSPACES.md#b195--이-pc의-자동저장-간격)과 수동 저장은 `workspace_save`를 사용한다. 등록한 Hugo 사이트의 수동 저장에서만 `after_manual_save`로 이미지 동기화와 훅을 시도한다. [저장 충돌과 복구](WORKSPACES.md)에 실패 경로가 있다.

### 5.4 숨김과 공개 범위

등록한 Hugo 사이트의 `toggle_hidden_file`은 콘텐츠와 숨김 디렉터리 사이에서 파일을 옮긴다. Hugo의 `draft` 필드는 별도로 편집한다. innk는 `visibility`와 보호 설정을 Markdown에 기록한다. 접근과 목록 노출은 innk 서버가 판단한다.

## 6. State Management

### Frontend Stores (`stores.ts`)
```typescript
relativeFilePath   // 현재 선택된 파일의 상대 경로 (e.g., "posts/blog/hello.md")
selectedCursor     // 현재 활성 선택 (TreeNode highlight)
isConnected        // SSH 연결 상태
fullFilePath       // 전체 경로 (content_path 또는 hidden_path prefix 포함)
isEditingFileName  // 파일명 수정 모드 여부
draggingInfo       // Drag & Drop 상태 추적
```

`provideSession`은 작업 ID, 현재 문서, 변경 여부, 작업 진행 상태와 글 속성 패널을 한 편집기에 묶는다. 닫을 때 탭, 최근에 닫은 탭, 경로와 선택 상태를 정리한다.

### Backend Global State
```rust
// WorkspaceState is managed by Tauri. Other caches belong to the desktop process.
WorkspaceState.active: Mutex<Option<Workspace>>
APP_CONFIG: Lazy<Mutex<Option<AppConfig>>>   // In-memory config cache
SSH_CLIENT: Lazy<Mutex<Option<Session>>>     // Global SSH session
APP_HANDLE: OnceLock<AppHandle>              // Tauri app handle (for emit)
```

---

## 7. Configuration Files

| File | Location | Description |
|------|----------|-------------|
| `~/.inn_config.json` | Local machine | SSH credentials (password AES-256-GCM encrypted), multi-server entries |
| `.inn_server_config.json` | Selected SFTP directory, defaulting to home | Engine binding, selected site paths and keyboard shortcuts |

### Configuration Split

- `ClientConfig`는 로컬 접속 목록과 마지막 서버 ID를 저장한다.
- `ServerConfig`는 서버 홈의 사이트 설정과 단축키를 저장한다.
- `AppConfig`는 설정 창의 통합 타입이다. 비교용 서버 원문은 Rust에만 보관한다.
- `OpenedWorkspace`는 편집기에서 사용한다. 접속 정보나 공통 보호 해시를 포함하지 않는다.

## 8. Security

### Password Encryption
- Algorithm: AES-256-GCM
- Key derivation: SHA-256(device UUID)
  - macOS: `IOPlatformUUID` via `ioreg`
  - Windows uses the local MachineGuid
- IV: Random 12 bytes, stored as `iv:ciphertext` in base64
- Scope: Machine-locked (cannot decrypt on different device)

### Plugin Security
- [플러그인](PLUGIN.md)은 로컬에서 PC 사용자, 원격에서 SSH 계정의 권한으로 실행한다. 로컬에서는 직접 요청한 작업만 실행한다.
- JSON 프로토콜: stdin/stdout으로 데이터 교환
- base_path 외부 접근 가능 (제한 없음) → 유저 책임
