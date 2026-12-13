# 등록된 Hugo 서버의 파일 이동과 복구

CMS-08과 B43의 서버 이동 경로를 설명한다. [글 편집 구현](WORKSPACES.md)에서 등록된 Hugo 서버를 연 경우에 이 경로를 사용한다. 로컬 Hugo, Markdown, innk는 [Workspace::move_post](../../src-tauri/src/workspace/move_post.rs)를 사용한다.

## 이동 순서

1. [move_content](../../src-tauri/src/services/file_service.rs)가 선택한 서버의 SFTP 연결과 Hugo 설정을 읽는다. 일반 콘텐츠 경로와 설정에 있는 숨김 경로를 검사한다. [find_image_dir](../../src-tauri/src/services/file_service/images.rs)는 섹션이 있는 이미지 경로부터 찾고 예전 형식도 확인한다. 비어 있는 `image_path`에는 편집기와 같은 `static`을 사용한다.
2. 이동할 글이나 폴더가 없거나 목적지가 이미 있으면 첫 이름 변경 전에 중단한다. 기존 경로만 모아 콘텐츠, 숨김, 이미지 순으로 옮긴다. 같은 부모 안에서 이름만 바꿀 때는 부모 폴더를 다시 조회하지 않는다. 다른 부모로 옮길 때는 필요한 상위 폴더를 준비한다.
3. [sync_images_on_move](../../src-tauri/src/services/file_service/images.rs)가 이동된 콘텐츠와 숨김 폴더 아래의 Markdown 파일을 각각 한 번씩 수집한다. 단일 파일 이동이면 대상 글만 사용한다. 각 글의 원문을 읽고 `rebase_images`가 현재 경로와 옛 섹션 생략 경로를 함께 고친다. 같은 문자열에 `sync_images`를 적용해 [다른 글의 이미지와 외부 참조](IMAGE_SYNC.md)도 처리한다.
4. [rewrite_images](../../src-tauri/src/workspace/links.rs)는 실제 이미지 목적지의 바이트 범위만 바꾼다. 예를 들어 `/blog/old%20name.md/x.png#center`는 글을 `blog/new #1.md`로 옮기면 `/blog/new%20%231.md/x.png#center`가 된다. 디스크에는 공백과 `#`이 그대로 남는다. 원문이 달라진 경우에만 [write_checked](../../src-tauri/src/sftp_file.rs)를 한 번 호출한다. 충돌 검사와 SFTP v3 교체에 필요한 원본 재확인은 유지한다.
5. 이동이 끝나고 SFTP 핸들을 놓은 뒤 `AfterFileMove` 훅을 호출한다.

## 실패 처리

- 첨부를 복사하거나 외부 이미지를 가져올 수 없으면 해당 링크를 원래대로 둔다. 이미 복사한 이미지가 남을 수 있다.
- 글 교체에 실패하면 그 전에 수정한 문서를 역순으로 복구한다. 수정 직후의 내용과 일치하는 문서만 원래대로 돌린다. 다른 클라이언트의 편집을 덮어쓰지 않는다.
- 이름 변경이나 글 처리에서 오류가 나면 완료된 경로 변경을 역순으로 되돌린다. 이때도 기존 파일을 덮어쓰지 않는다. 연결 종료, 동시 수정 등으로 복구가 실패하면 복구되지 않은 경로를 오류에 포함한다.
- 원격 파일 여러 개의 이동은 SFTP 요청 여러 번에 걸쳐 이루어진다. 요청 수는 이동할 글의 수, 이미지 수, 서버의 파일 교체 지원 여부에 따라 달라진다. 이동 범위 밖의 다른 글에 적힌 링크는 그대로 둔다.

## 재현

- `cargo test --locked --manifest-path src-tauri/Cargo.toml services::file_service::images`로 이름의 공백, 프래그먼트, 제목, HTML, 코드 예제와 중복 링크를 검사한다.
- `python tests/loopback_sftp.py`는 [임시 서버](../../tests/loopback_sftp.py)에서 [등록된 서버 테스트](../../src-tauri/src/services/workspace_service.rs)를 실행한다. 숨김·이미지 경로를 생략한 기존 설정으로 글과 PNG를 복사하고 이동한 뒤 경로와 첨부 바이트를 검사한다.
- 같은 테스트에서 두 글이 있는 폴더를 옮기고 두 번째 글의 저장을 거부한다. 서버가 첫 글 수정, 두 번째 글 거부, 첫 글 복구를 순서대로 관찰했는지 확인하고 연결 종료 후 두 원본, 폴더와 임시 파일도 검사한다.
