# Plugin Guide

> B55, B57 · [플러그인 저장소](https://git.dongkim.dev/blog/im-not-notion-plugins/-/blob/main/README.md) · [실행 구조](../internal/PLUGIN.md)

---

## B71 원본과 설치본 비교

**폴더 읽기**를 누르면 원본과 설치본이 일치하는지 확인합니다. 앱 옆에 `plugins`가 있는 테스트 묶음은 원격에서도 그 폴더를 기본으로 선택합니다. 전송할 때 **서버에 업로드**는 설치본을, **서버에서 다운로드**는 PC 원본을 교체합니다. 원본에 없는 일반 파일은 대상에서도 지워집니다. 숨김 파일과 사용 설정은 각 위치에 남습니다. 확인 중 파일이 바뀌면 작업을 중단합니다. 다시 비교해서 방향을 정하세요.

[비교 구현](../../src-tauri/src/services/plugin_service/sync.rs) · [서버 파일 해시](../../src-tauri/src/services/plugin_service/digest.py) · [충돌과 파일 상태 검증](../../tests/windows_plugins.py)

## 1. 공통 사항

### 설치 / 관리

1. 로컬 또는 SSH로 연결한 Hugo 또는 innk 사이트에서 **플러그인**을 엽니다. PC에 받은 플러그인 저장소의 루트 경로를 입력하고 **폴더 읽기**을 누릅니다.
2. 원하는 플러그인에 **설치**을 누릅니다. 스크립트는 로컬에서 PC 사용자, 원격에서 SSH 계정의 권한으로 실행됩니다. 신뢰할 수 있는 코드인지 확인하세요.
3. 수동 실행 버튼을 누르거나 원하는 예약만 켭니다. 설치만으로 예약이 생기지는 않습니다. 연결 이름이 바뀌거나 INN을 꺼도 서버에 등록한 예약은 유지됩니다.

| 사이트 | 제공되는 작업 |
| --- | --- |
| SSH로 연결한 Hugo | 기존 Hugo 작업 9종 |
| SSH로 연결한 innk | `blog-backup`, `verify-image-link`, `deploy-theme`, `wayback` |
| 로컬 Hugo·innk | `blog-backup`, `verify-image-link`, `deploy-theme`, `wayback`의 즉시 실행 |
| 일반 Markdown 폴더 | 플러그인 미지원 |

### B57 · 로컬에서 즉시 실행하기

PC에서 Python 3을 실행할 수 있어야 합니다. 두 엔진을 모두 시험할 때는 Python 3.11 이상을 권장합니다. 테스트 패키지에 `plugins/`가 동봉된 경우 저장한 원본 경로가 없으면 이 폴더를 먼저 표시합니다. 설치와 실행은 사이트마다 따로 요청합니다.

1. **Verify Image Links → 실행**에서 글 수와 링크별 검사 결과를 봅니다.
2. **Backup Now → 실행**를 누르면 새 아카이브를 저장하고 목록을 엽니다. **Download Backups**는 기존 목록만 엽니다. 복사할 때 같은 이름의 파일은 덮어쓰지 않습니다.
3. INN 설정 파일 옆의 `INN.plugins/<엔진>-<사이트 ID>/`에 `installed/`와 `data/blog-backup/`이 있습니다. 플러그인을 제거해도 백업은 남습니다. 블로그 폴더나 설정 경로를 바꾸면 다른 사이트로 인식합니다.
4. 로컬에서는 예약 스위치가 꺼져 있으며 글을 생성·저장·이동·삭제해도 훅을 실행하지 않습니다.

### SSH 설치와 예약

`inn-agent` 사용 여부와 관계없이 동작합니다. SSH 셸과 각 스크립트의 실행 환경이 필요합니다. 예약에는 서버 계정의 crontab 사용 권한, 실행 중인 cron 서비스, `flock`과 Python 3.8 이상의 `fcntl`이 필요합니다. 예약 기능을 사용할 수 없어도 수동 실행과 훅은 이용할 수 있습니다.

업로드와 내려받기는 대상 폴더의 일반 파일을 교체합니다. 이름이 점으로 시작하는 숨김 파일과 폴더는 PC와 서버에서 각각 보존합니다. Python 캐시인 `__pycache__`는 동기화하지 않습니다.

예약 시간은 서버의 cron 설정을 따릅니다. 등록·해제할 때는 플러그인에 표시된 일정과 사이트를 확인하세요. 시간이 바뀌는 업데이트는 해당 스위치를 끄고 설치한 뒤 다시 켭니다. 비활성화하거나 제거하면 해당 플러그인의 예약을 함께 해제합니다. 표를 읽지 못하면 오류가 표시됩니다. 서버 도구와 계정 권한을 복구한 뒤 패널을 다시 열어 확인하세요.

| 동작 | 방법 |
|------|------|
| 설치 | 플러그인 → 설치 (로컬 복사 또는 서버로 SFTP 업로드) |
| 활성화/비활성화 | 플러그인 → 사용 설정 또는 사용 중지 (`.disabled` 마커) |
| 제거 | 플러그인 → 제거 → 대상 이름 확인 후 제거 |
| Cron 등록 | Cron 트리거 옆 [On/Off] 토글 → 서버 crontab에 등록/해제 |

### 서버 디렉토리

```
~/.inn_plugins/
├── git-autopush/
├── git-autosquash/
├── blog-backup/
├── verify-image-link/
├── fix-image-link/
├── deploy-theme/
├── remark42-setup/
├── goatcounter-setup/
└── wayback/
```

위는 기존 Hugo 설치 위치입니다. innk는 `~/.inn_plugins/sites.d/<사이트 ID>/<플러그인>/`에 따로 설치합니다. 각 폴더에는 `plugin.json`과 실행 파일이 있습니다. 활성화한 예약의 설명과 실행기는 `~/.inn_plugins/jobs.d/<사이트 ID>/`에 있습니다.

### 사전 요구사항

| 플러그인 | 필요 패키지 |
|----------|------------|
| git-autopush | git |
| git-autosquash | git |
| blog-backup | Hugo는 Python 3, innk는 Python 3.11 이상 또는 tomli와 sqlite3 |
| verify-image-link | python3 |
| fix-image-link | python3, requests (외부 URL 다운로드 시) |
| deploy-theme | Python 3, 해당 엔진, Git 주소를 쓸 때만 Git |
| remark42-setup | docker, curl |
| goatcounter-setup | docker, curl |
| [wayback](#wayback-4) | Python 3, 웹 수집용 monolith, Git 보관용 Git과 OpenSSH |

---

## 2. git-autopush — 자동 커밋 & 푸시

블로그 변경 사항을 자동으로 git commit + push 합니다.

### 트리거

| 트리거 | 설명 |
|--------|------|
| **Manual** — "Git Commit & Push" | 즉시 커밋 + 푸시 |
| **Cron** — `*/10 * * * *` | 10분마다 자동 실행 |

### 동작

```
1. git status --porcelain → 변경 없으면 종료
2. git add -A
3. git commit -m "[날짜] auto" (cron) 또는 "[날짜] sync" (manual)
4. git push origin HEAD
```

### 에러 처리

- **SSH 키 미등록**: 서버에 SSH 키가 있으면 공개 키를 표시하고 Git 호스팅 등록 안내. 없으면 키 생성 가이드 표시.
- **Git user 미설정**: `git config --global user.name/email` 안내 표시.
- **Remote 미설정**: `git remote add origin` 안내 표시.

---

## 3. git-autosquash — 커밋 스쿼시

날짜 범위 내 커밋들을 하나로 합칩니다.

### 트리거

| 트리거 | 설명 |
|--------|------|
| **Manual** — "Squash Commits" | From/To 날짜 지정하여 스쿼시 |
| **Cron** — `0 0 1 * *` | 매월 1일 전월 커밋 자동 스쿼시 |

### Manual 사용법

| 입력 | 형식 | 설명 |
|------|------|------|
| From | `YYYY-MM-DD` | 시작 날짜 (포함) |
| To | `YYYY-MM-DD` | 종료 날짜 (**미포함**) |

날짜 범위는 **반개구간** `[From, To)` 입니다.

```
예: From=2026-01-01, To=2026-02-01
→ 1월 1일 00:00 ~ 1월 31일 23:59 커밋만 스쿼시
→ 2월 1일 커밋은 포함되지 않음
```

### 핵심 동작

1. **Author date 기준 필터**: `git log --since/--until`(committer date 기준)이 아닌, author date로 직접 필터합니다. rebase 후에도 정확한 날짜 필터가 보장됩니다.

2. **Squash 커밋 날짜**: 새로 만들어지는 squash 커밋의 author date는 범위 내 **마지막 커밋의 author date**를 상속합니다 (현재 시간이 아님).

3. **뒤따르는 커밋 보존**: 범위 이후의 커밋이 있으면 `git rebase --committer-date-is-author-date`로 날짜를 보존하면서 rebase합니다.

4. **Initial commit 처리**: 범위 내 첫 커밋이 repo 최초 커밋(parent 없음)이면, 해당 커밋은 유지하고 나머지만 squash합니다.

### 테스트 방법

squash 후 author date가 올바른지 확인:

```bash
# author date 기준으로 전체 로그 확인
git log --format="%h %aI %s"

# 오늘 날짜로 검색 — squash 커밋이 여기 나오면 잘못된 것
git log --format="%h %aI %s" | grep "2026-02-22"

# 정상: squash 커밋의 author date는 범위 내 마지막 커밋 날짜
# 예: [2026-01-01 ~ 2026-02-01] squash → author date가 1월 중
```

### 되돌리기 (Rollback)

squash를 되돌리려면 `git reflog`에서 squash 이전 상태를 찾아 복원합니다.

```bash
# 1. reflog에서 squash 이전 상태 찾기
git reflog | head -30

# 출력 예시:
# abc1234 HEAD@{0}: rebase (finish): returning to refs/heads/master
# ...
# def5678 HEAD@{8}: rebase (pick): [2026-02-16 13:20:01] Auto commit
# 137f26e HEAD@{9}: rebase (start): checkout inn_temp_squash   ← rebase 시작점
# e6c79a4 HEAD@{10}: checkout: moving from inn_temp_squash to master
# ...
# e6c79a4 HEAD@{12}: commit: [2026-02-22 15:20:01] auto       ← ★ 이것이 squash 직전 원래 상태

# 2. "rebase (start)" 바로 위의 "checkout: moving from inn_temp_squash to master" 항목을 찾기
#    그 해시가 squash 직전 원래 HEAD

# 3. 되돌리기
git reset --hard e6c79a4

# 4. 원격에도 반영 (force push 했었다면)
git push --force-with-lease origin HEAD
```

**주의**: reflog에서 `HEAD@{N}` 번호는 상황마다 다릅니다. 반드시 해시와 설명을 확인하세요.

---

## 4. blog-backup — 블로그 백업

Hugo는 사이트를 통째로 압축합니다. innk는 실행 폴더 아래의 설정 파일, 글과 첨부, 선택한 테마, 설정에 지정한 SQLite DB를 저장합니다. DB는 SQLite 백업 API로 복사하고 무결성을 확인합니다. 백업에는 비공개 글과 설정이 포함되므로 외부에 공개하지 마세요. 서버의 환경 변수와 외부 경로는 별도로 관리합니다.

### 트리거

| 트리거 | 설명 |
|--------|------|
| **Manual** — "Backup Now" | 옵션 지정하여 즉시 백업 |
| **Cron** — `0 19 * * 0` | 매주 일요일 19:00 자동 백업 |

### Manual 옵션

| 옵션 | 기본값 | 설명 |
|------|--------|------|
| Include .git directory | true | Hugo에서만 .git 폴더 포함 여부 선택 |
| Include themes directory | true | Hugo의 themes 폴더 또는 innk의 활성 테마 포함 여부 |
| Keep recent N backups | 5 | 최근 N개만 유지 (0 = 전부 유지) |

### 백업 위치

로컬은 `INN.plugins/<엔진>-<사이트 ID>/data/blog-backup/`을 사용합니다. SSH innk는 `~/inn_backups/innk/<사이트 ID>/`에서 사이트별로 관리합니다. **Download Backups**로 기존 파일을 선택할 수 있습니다. 예약 실행은 테마를 포함하고 최근 5개를 유지합니다. 아래는 Hugo의 기존 위치입니다.

```
~/inn_backups/
├── blog_2026-02-22_190000.tar.gz
├── blog_2026-02-15_190000.tar.gz
└── ...
```

### 다운로드

백업 완료 후 `download_files` 액션이 반환되어, 앱에서 로컬로 다운로드할 수 있습니다.

---

## 5. verify-image-link — 이미지 링크 검증

글과 이미지 파일을 읽어 결과를 표시합니다. 원문은 수정하지 않습니다.

innk는 `글이름.assets/`, `index.md` 옆 파일과 `images/`를 검사합니다. `ok`, `missing`, `unsupported`, `external`로 구분합니다. 외부 HTTPS 주소를 열지 않으며 코드 예시와 일반적인 참조형 링크를 구분합니다. 로컬 Hugo도 같은 네 상태로 표시합니다. `/` 주소는 `staticDir`에서, 번들의 상대 주소는 해당 글 폴더에서 찾습니다. 아래의 다섯 가지 분류와 자동 수정 플러그인은 등록된 SSH Hugo용입니다.

### 트리거

| 트리거 | 설명 |
|--------|------|
| **Manual** — "Verify Image Links" | 전체 스캔 리포트 |

### 옵션

| 옵션 | 기본값 | 설명 |
|------|--------|------|
| Verbose | true | 전체 이미지/파일 목록도 표시 |

### 감지 항목 (5개 카테고리)

| # | 항목 | 심각도 | 설명 |
|---|------|--------|------|
| 1 | 외부참조 | [X] | 다른 글의 이미지 참조 또는 외부 URL |
| 2 | 깨진 링크 | [X] | 링크는 있지만 이미지 파일 없음 |
| 3 | 대소문자 불일치 | [!] | 참조 경로와 실제 파일의 대소문자 차이 |
| 4 | 고아 이미지/폴더 | [!] | 어디서도 참조하지 않는 이미지 (section 내) |
| 5 | 중복 파일명 | [i] | 같은 이름이 여러 폴더에 존재 |

### Section / Non-Section 구분

- **Section 이미지**: `content_paths` 하위 이미지 → 고아 삭제 대상 (fix 플러그인)
- **Non-Section 이미지**: 파비콘, 로고 등 → `[i] Non-Section Files`로 별도 표시, 삭제 대상 아님

---

## 6. fix-image-link — 이미지 링크 일괄 수정

전체 게시글의 이미지 링크 문제를 **수정**합니다.

### 트리거

| 트리거 | 설명 |
|--------|------|
| **Manual** — "Fix Image Links" | 전체 스캔 + 수정 |

### 옵션

| 옵션 | 기본값 | 설명 |
|------|--------|------|
| Dry run | false | 미리보기만 (실제 변경 없음) |
| Download external URLs | true | 외부 URL 이미지 다운로드 |
| Clean orphans | true | 고아 이미지/폴더 삭제 |

### 권장 워크플로우

```
1. verify-image-link 실행 → 문제 확인
2. fix-image-link (dry_run=true) → 변경 미리보기
3. fix-image-link (dry_run=false) → 실제 적용
4. verify-image-link 재실행 → 깨진 링크/대소문자 외 모두 해결 확인
```

### 수정 대상

| 문제 | 처리 |
|------|------|
| 외부참조 (다른 글 이미지) | 내 폴더로 복사 + 링크 수정 |
| 외부 URL (http/https) | 다운로드 + 내 폴더에 저장 + 링크 수정 |
| 고아 이미지 | 삭제 (section 내 이미지만) |
| 고아 폴더 | 삭제 (대응 md 없는 이미지 디렉토리) |

### fix로 해결되지 않는 항목

- **깨진 링크**: 원본 이미지가 어디에도 없음 → 수동 확인 필요
- **대소문자 불일치**: 어느 쪽이 맞는지 판단 필요 → 수동 수정

---

## 7. deploy-theme — Hugo·innk 테마 배포

**Deploy Theme**에서 현재 사이트의 단일 TOML 테마를 검증하고 교체합니다. 3.0.1 이상으로 설치하거나 업데이트하세요. Hugo는 테마 교체와 다음 글 저장이 겹치지 않도록 임시 파일 정리가 끝난 뒤 최소 6초 동안 진행 안내를 표시합니다. 큰 사이트는 검증 빌드 시간에 따라 늘어납니다. 배포가 끝난 뒤 Wayback을 실행하세요. 다른 프로그램에서 동시에 글을 바꾸는 것까지 막지는 않습니다.

- **테마 원본**을 비우면 설치본의 `themes/<이름>`을 씁니다. Windows 테스트 묶음은 두 엔진의 테마를 포함합니다. 별도로 저장소를 받아 설치했다면 절대 경로나 Git 주소를 넣으세요. SSH의 경로는 서버에서 읽습니다.
- **예제 글 교체**, **설정 교체**, **재정의 폴더 비우기**는 Hugo에서만 보입니다. 모두 기본으로 꺼져 있습니다. 실행하면 각각 현재 글 폴더 전체, Hugo 설정, layouts·archetypes·assets·i18n·data를 교체하거나 비웁니다.
- 일반 폴더는 백업 위치가 결과에 나옵니다. Git으로 관리 중인 테마는 변경을 먼저 보관하고 origin과 같은 주소를 사용하세요. 완료 후 이전 커밋 번호를 확인하세요.

[엔진별 검사와 복구](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b72.md) · [Windows 검증](../../tests/windows_deploy_theme.py)

---

## 8. remark42-setup — 댓글 서버 설치

[Remark42](https://remark42.com/) Docker 컨테이너 설치/관리.

### 트리거

| 트리거 | 설명 |
|---|---|
| **Manual** — "Setup Remark42" | 첫 설치 또는 재설정 |
| **Manual** — "Restart Remark42" | 컨테이너 재시작 |
| **Cron** — `0 3 * * *` | 매일 새벽 3시 DB 백업 |

---

## 9. goatcounter-setup — 방문자 분석기 설치

[GoatCounter](https://www.goatcounter.com/) Docker 컨테이너 설치/관리.

### 트리거

| 트리거 | 설명 |
|---|---|
| **Manual** — "Setup GoatCounter" | 첫 설치 (관리자 계정 생성 포함) |
| **Manual** — "Restart GoatCounter" | 컨테이너 재시작 |
| **Cron** — (매일) | CSV 백업 |

---

## Wayback 4

**플러그인 → wayback → 설치**를 누르세요. 설치본이 오래됐다면 원본 폴더를 읽고 차이를 확인한 다음 업데이트하세요. 글을 아카이브로 모아 보려면 [탐색기 섹션](WORKSPACES.md#탐색기-섹션)에 `archive`를 추가합니다.

### 웹페이지와 이미지

1. **Archive URL**에 글 주소를 입력하세요. 제목, 카테고리, 태그는 선택 사항입니다. 기본은 익명 요청입니다. 스타일과 이미지를 포함한 12 MiB 이하의 HTML을 저장합니다. 스크립트, 프레임, 비디오와 오디오는 제외합니다. Python 3과 [monolith](https://github.com/Y2Z/monolith)가 필요합니다. 테스트 버전은 2.12.0입니다.
2. 기본 실행 위치는 현재 연결한 사이트입니다. SSH 서버의 외부 연결이 제한되면 **이 PC에서 수집**을 켜세요. PC에 monolith를 설치하고 PC 원본과 서버 설치본을 일치시켜야 합니다. 지원 경로는 사용자 `.local/bin`, `.cargo/bin`, INN 설정 옆 `bin` 또는 PATH입니다. 서버에 준비할 때는 사이트 루트나 그 위의 `bin`도 사용할 수 있습니다.
3. 글에 원문과 보관본 링크가 생깁니다. innk의 기본 위치는 `content/archive/<분류>/<이름>/`입니다. `index.md`, `snapshot.html`과 `images/`가 함께 만들어집니다. **비공개도 직접 링크로 열립니다.** 링크를 알아도 읽을 수 없게 하려면 보호 속성을 켜세요. Hugo는 글 폴더의 `archive/<분류>/<이름>.md`와 정적 폴더의 `snapshot/<분류>/<이름>/`을 사용합니다. **Hugo의 정적 보관본과 이미지는 공개됩니다.**
4. INN에서 글을 선택한 뒤 **사이트 보기**로 엽니다. **원문**으로 수집한 사이트에 들어가거나 **보관본 열기**로 저장한 페이지를 볼 수 있습니다. [innk의 보관본 열기](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b188.md)는 새 탭에 저장된 HTML을 표시합니다. 기존의 **Archived snapshot**도 그대로 사용할 수 있습니다. 비공개 또는 보호 글의 보관본 권한이 만료되면 같은 브라우저에서 글을 다시 여세요.
5. **Manage Archives**에서 글과 HTML 쌍을 선택하고 삭제를 확인하세요. 수집한 원본 이미지는 함께 삭제하고 편집한 이미지와 직접 추가한 첨부는 유지합니다. 탐색기에서 innk 글 자체를 삭제하면 전용 첨부 폴더도 제거됩니다.

### 로그인 정보가 필요한 웹페이지

Wayback 4.1 이상에서 [회원 글 보관](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b184.md)을 지원합니다. 로그인 없이 읽을 수 있는 페이지는 URL만 입력하세요.

1. 브라우저에서 읽을 권한이 있는 글을 열고 개발자 도구의 **Network**에서 본문 문서 요청을 선택합니다. 비밀번호나 토큰이 붙지 않은 최종 HTTPS 주소를 **원문 URL**에 넣으세요.
2. **로그인 정보 (선택)**를 펼칩니다. 필요한 쿠키 문자열, 여러 줄 요청 헤더 또는 **Copy as cURL (bash)**를 붙여넣으세요. 로그인 정보는 이번 수집에만 사용합니다. 입력란을 접으면 입력한 값이 지워집니다. 실행이 실패하면 다시 입력하세요.
3. **추가 쿠키 호스트**는 대개 비워 둡니다. 같은 서비스의 이미지 서버에도 쿠키가 꼭 필요하면 신뢰하는 호스트 하나만 입력하세요. 원문 이외의 서버에는 인증 헤더를 전달하지 않습니다.
4. SSH 연결에서 서버 수집을 선택하면 서버의 플러그인에 요청 헤더가 전달됩니다. **이 PC에서 수집**을 켜면 원문을 로컬에서 요청하고 서버에는 보관 데이터와 로그인 사용 여부를 보냅니다. 두 경우 모두 원문 자체에 개인 정보가 들어 있을 수 있습니다.
5. **innk의 비공개 글은 주소를 알면 열립니다.** 필요하면 글 보호를 켜세요. **Hugo는 로그인 정보를 사용한 경우 공개 확인을 받습니다.** 취소하면 글과 정적 파일을 만들지 않습니다.

### Git 저장소

1. **Git 보관 설정**에 보관용 SSH 주소를 한 번 저장합니다. 예를 들어 `git@git.example.org:group/archive.git`입니다. 저장할 때는 전송하지 않습니다. 원격에서는 서버 계정의 Git, 등록한 SSH 키와 확인된 호스트 키를 사용합니다. 원본을 읽고 보관용 저장소에 쓸 수 있어야 합니다.
2. **Git 저장소 보관**에 원본 HTTPS·SSH 주소와 하위 폴더, 브랜치, 제목을 입력합니다. 예를 들어 `team/editor.git`은 `tools/editor`, `team/site.git`은 `sites/blog`로 지정할 수 있습니다. 경로를 비우면 원본의 그룹과 저장소 이름, 브랜치를 비우면 기본 브랜치를 사용합니다.
3. 확인하면 선택한 브랜치의 파일과 커밋 이력을 하나의 저장소에 폴더별로 보냅니다. 태그, 다른 브랜치, 하위 모듈의 내용과 LFS 원본은 별도로 가져오지 않습니다. **대상의 공개 범위를 먼저 확인하세요.** 첫 성공 시 `archive/git`에 메모용 글을 만듭니다. innk는 비공개, Hugo는 초안으로 시작합니다.
4. **Git 보관 관리 → 원본 → 지금 갱신** 또는 **모두 갱신**을 선택하세요. 변화가 없으면 push를 생략합니다. 원본의 삭제나 수정도 지정한 폴더 안에 반영합니다. 대상 폴더가 외부에서 바뀌었다면 전송을 중단합니다. 작성한 메모는 다시 쓰지 않습니다.
5. **Git 보관 갱신**은 처음에 꺼져 있습니다. SSH에서 켜면 서버 시각 매일 03시 17분에 실행됩니다. 컨테이너라면 재시작 후에도 cron이 실행되는지 확인하세요. 첫 전송이 실패했을 때는 수동 갱신으로 재시도하세요. **일괄 갱신 중지**는 예약과 모두 갱신에서 해당 원본을 뺍니다. **등록 해제** 후에도 보관된 Git 폴더와 글은 남습니다. 글을 삭제해도 갱신 등록은 유지됩니다.

[웹과 이미지](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b181.md) · [Git 동작과 설정 파일](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b182.md) · [PC에서 수집](https://git.dongkim.dev/blog/innk/-/blob/master/docs/implementation/b183.md) · [웹 실행 검사](../../tests/windows_wayback.py) · [Git 실행 검사](../../tests/windows_git_archive.py)
