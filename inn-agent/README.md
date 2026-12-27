# inn-agent

INN에서 원격 블로그 글을 다시 열 때 SHA-256을 확인하고, 저장할 때 수정한 구간만 전달합니다. Hugo와 innk에서 편집기 검색을 처리합니다. 등록된 Hugo 사이트에서는 섹션 목록 수집과 기존 이미지 복사도 맡습니다.

[편집기에서 연결하기](../docs/guide/WORKSPACES.md) · [동작과 IPC](../docs/internal/WORKSPACES.md) · [B53 구현과 검증](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b53.md)

## 설치와 제거

1. 블로그가 있는 Linux 서버와 같은 CPU용 `inn-agent`를 준비합니다. 소스에서 빌드하려면 Rust 1.89 이상으로 저장소 루트에서 `cargo build --locked --release --manifest-path inn-agent/Cargo.toml`을 실행합니다. 실행 파일은 `inn-agent/target/release/inn-agent`입니다. 서버에는 실행 파일 하나만 필요합니다.
2. INN **연결 관리 → 사이트**에 지정한 실행 폴더 바로 아래에 둡니다. `base_path`가 `/srv/blog`라면 `/srv/blog/inn-agent`입니다. `config.toml` 또는 `hugo.toml`이 보통 같은 곳에 있습니다. 글 폴더나 웹으로 배포하는 `public`·`static`에 넣지 마세요. 블로그 저장소에서 바이너리를 관리하지 않으면 해당 저장소의 `.gitignore`에 `/inn-agent`를 추가합니다.
3. 직접 빌드하거나 확인한 실행 파일에 SSH 계정의 실행 권한을 주고 `/srv/blog/inn-agent --version`으로 확인합니다. 같은 계정이 글을 읽고 해당 폴더의 파일을 교체할 수 있어야 합니다.
4. **사이트 → inn-agent로 변경분 저장 및 검색 → 저장 후 연결**을 선택합니다. 상태바에 `inn-agent`가 표시되면 적용된 것입니다. 마우스를 올리면 위치를 확인할 수 있습니다. **SFTP**라면 경로, 실행 권한, CPU, 버전과 SSH 명령 실행 허용 여부를 확인합니다.
5. 사용을 중단할 때는 설정을 해제하고 다시 연결합니다. 다른 편집자도 사용하지 않으면 해당 실행 파일만 삭제하면 됩니다. 서비스, 수신 포트, 예약 작업, 서버 캐시가 없습니다. 실행 파일을 인수 없이 실행하면 역할과 제거 방법이 표시됩니다.

설정은 SFTP 홈의 `.inn_server_config.json` 안 `cms_config.use_agent`에 기록되며 기본값은 `false`입니다. 같은 홈을 쓰는 INN 연결은 이 설정을 공유합니다. 자동 업로드나 자동 업데이트는 하지 않습니다. 작업 중 파일을 삭제하거나 교체했다면 다시 연결하세요.

## 프로토콜 1

INN은 기존 SSH 연결에서 블로그의 절대경로로 `inn-agent --stdio`를 실행합니다. 프로세스는 표준 입력에서 UTF-8 JSON 요청 하나를 EOF까지 읽고 표준 출력으로 JSON 하나를 쓴 뒤 종료합니다. 루트는 실행 파일의 부모 폴더입니다. 문서 경로와 검색어는 JSON 안에만 들어갑니다. 요청과 응답 각각 64MiB까지 지원합니다.

| 요청 | 입력 | 응답 |
| --- | --- | --- |
| `hello` | 없음 | `ready`와 `protocol` |
| `hash` | `path` | `revision`과 현재 SHA-256 |
| `patch` | `path, base, target, edits` | `revision`과 검증한 새 SHA-256 |
| `search` | `directory, query, tags, all, innk` | `matches`에 상대경로, 줄 번호, 일치한 줄과 숨김 여부. innk는 `draft`, `protected`와 보호된 글의 `individual` 값도 전달합니다. |
| `publications` | `directory`, 선택 값 `include_protection` | B69·B79·B83. 직계 Markdown 파일명과 `public`, `private`, `draft`, `unknown` 상태를 반환합니다. `include_protection: true`이면 `post_states` 응답에 파일별 `visibility`와 `protected`를 함께 담습니다. 보호된 글에만 `individual`을 추가합니다. 개인 비밀번호가 있으면 `true`, 공용이면 `false`입니다. 이전 에이전트의 응답에 누락된 값은 편집기가 SFTP로 머리말을 읽어 보충합니다. |
| `folder_inventory` | `directory, innk` 및 선택적인 Hugo `hidden` 경로 | `inventory.folders`와 `inventory.posts`에 선택한 폴더 아래 상대 경로별 공개 상태를 담습니다. |
| `tree` | `directory, sections, depth` | `tree`에 Hugo 파일·폴더 경로와 정렬용 `weight, date` |
| `copy_images` | `directory, post, sources` | `copied`에 원본 순서대로 복사된 이름 또는 `null` |

[B192 폴더 속성 집계](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b192.md)는 속성 창을 열 때만 요청합니다. `directory`와 `hidden`은 실행 파일이 있는 폴더 기준 상대 경로입니다. Hugo는 일반·숨김 경로의 항목을 합칩니다. innk는 하위 폴더의 `_index.md` 설정을 함께 읽습니다. 제목·본문·비밀번호 해시는 응답에 담지 않습니다. INN은 이 결과에 연결별 영역 규칙을 적용하고 직계·전체 개수를 계산합니다. 이전 도우미가 `invalid`로 응답하면 해당 연결에서는 SFTP로 집계합니다.

[B168 폴더 정렬](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b168.md)을 사용하면 `publications` 요청에 `include_protection: true`와 직계 폴더명 배열 `folders`가 함께 들어갑니다. 에이전트가 해당 폴더의 `_index.md` 머리말을 읽고 `post_states` 응답의 `folder_order`에 정렬한 폴더명만 돌려줍니다. 설정 원문과 표시 이름은 전송하지 않습니다. `folders`가 없으면 기존 응답 형식을 유지합니다. 구버전 도우미와 연결한 INN은 필요한 머리말을 SFTP로 직접 읽습니다.

`edits`의 각 항목은 `[시작, 끝, 새 문자열]`입니다. 오프셋은 BOM과 CRLF를 포함한 원본 UTF-8 바이트 기준입니다. 시작은 포함하고 끝은 제외합니다. 구간은 원본 순서대로 정렬하며 서로 겹치지 않습니다. Git 저장소나 외부 `patch` 명령은 필요하지 않습니다.

`conflict`는 원문 변경이나 삭제, `invalid`는 잘못된 변경 범위나 결과 해시, `failed`는 파일·경로 등 처리 실패를 뜻합니다. 저장 후 응답이 사라지면 반영 여부를 장담할 수 없으므로 글을 다시 열어 확인합니다. 자동으로 전체 파일을 재전송하지 않습니다.

## 재현

```sh
cargo test --locked --manifest-path inn-agent/Cargo.toml
cargo build --locked --release --manifest-path inn-agent/Cargo.toml
python3 tests/agent_binary.py inn-agent/target/release/inn-agent
python3 tests/loopback_agent.py
```

[바이너리 검사](../tests/agent_binary.py)는 Linux의 임시 폴더에서 권한·동시 저장·검색과 이미지 복사를 확인합니다. [SSH 검사](../tests/loopback_agent.py)는 Python `paramiko`로 루프백 서버를 열고 실제 실행 파일의 JSON과 SFTP 파일 전송량을 셉니다. [Windows 앱 검사](../tests/windows_agent.py)에는 INN 릴리스와 Python `playwright`도 필요합니다.
