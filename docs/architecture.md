# 아키텍처 설계 (`sticky-memo`)

> 상태: **초안 합의 완료, 프로토타입 구현 중**

## 1. 목표와 제약

- **제품 형태**: Windows Sticky Notes 스타일의 멀티 윈도우 플로팅 스티키 메모 앱 (개별 스티키 창 + 전체 목록·검색 허브 창)
- **편집 경험**: 마크다운 원문 편집 + 인터랙티브 체크리스트 토글/미리보기, Windows 한글 IME 호환
- **데이터 신뢰성**: 아래 상태의 자동 저장과 크래시 복구, 한글 부분 검색
  - 본문, 창 위치·크기
  - 색상, 항상 위에 표시 상태, 열림 상태
- **개발 워크플로**: macOS에서 일상 개발, UI 실행, 단위 테스트를 수행하고, GitHub Actions `windows-latest`와 `macos-latest`에서 동일한 `mise run check`를 실행하며, Windows 실기에서 네이티브 동작 검증과 패키징 수행
- **안전성과 유지보수**: Rust 입문자도 실수하기 어려운 컴파일 타임 경계(단방향 크레이트, `unsafe` 격리, `unwrap`/`panic` 차단)

## 2. 4-Crate 워크스페이스 의존 그래프

```mermaid
flowchart TD
    App["sticky-memo-app<br/>(GPUI · gpui-kit 멀티 윈도우 UI)"]
    Storage["sticky-memo-storage<br/>(SQLite WAL · FTS5 trigram · .md Export)"]
    Platform["sticky-memo-platform<br/>(Win32 FFI · Tray · Hotkey · macOS Dev)"]
    Domain["sticky-memo-domain<br/>(Note · StickyColor · Checklist · Bounds)"]

    App --> Storage
    App --> Platform
    App --> Domain
    Storage --> Domain
    Platform --> Domain
```

### 책임 소유권

| 크레이트 | 소유 책임 | 금지 경계 |
| --- | --- | --- |
| `sticky-memo-domain` | 값 모델(`Note`, `NoteId`(UUID v7), `StickyColor`, `WindowBounds`, `MonitorRect`), 메모 상태 전이 조건, 체크리스트 집계·토글, 창 좌표 보정·모니터 선택 | 화면 표현 정책, OS API, SQL, 파일 I/O, GPUI 타입, `unsafe` |
| `sticky-memo-storage` | `NoteRepository` 트레이트, SQLite WAL과 `busy_timeout`, `user_version` 마이그레이션, FTS5 trigram 검색, 설치형·포터블 경로 해석, `.md` 내보내기 | UI 상태, Win32 FFI, `unsafe` |
| `sticky-memo-platform` | `DesktopBridge`(트레이 `tray-icon`, 전역 단축키 `global-hotkey`, `PlatformEvent`), `AutoStart`/`OsAutoStart`(`HKCU\Run`), `SingleInstanceGuard`, `active_monitors`, `set_window_always_on_top`(`HWND_TOPMOST`) | SQL, GPUI 뷰 렌더 로직 (Win32 FFI만 제한적 `unsafe`) |
| `sticky-memo-app` | `AppStore`(`Entity<AppStore>`), 허브 창(`NoteHubView`), 스티키 창(`StickyNoteView`), 색상·스타일, 멀티 윈도우 동기화, 디바운스 자동 저장, 120ms 플랫폼 이벤트 폴링 브리지 | 직접 SQL 작성, 직접 Win32 FFI, `unsafe` |

### 도메인과 화면 표현

`crates/domain/src`에서 `note_id.rs`는 식별자, `note.rs`는 메모와 수정·삭제·복원 가능 조건, `error.rs`는 도메인 오류를 정의합니다. `markdown.rs`는 코드 블록을 제외하고 GFM 체크리스트를 집계하거나 토글합니다. `window.rs`는 주어진 작업 영역을 기준으로 창 좌표를 보정하고 대상 모니터를 선택합니다.

`color.rs`는 색상 식별자와 직렬화만 담당합니다. `crates/app/src/theme.rs`가 여섯 색상의 RGB 팔레트, 다크 판정, 한국어 라벨, WCAG 대비 계산과 편집기·마크다운 스타일을 관리합니다.

허브 창과 스티키 창의 색상 토큰, 컴포넌트 상태와 대비 기준은 [디자인 시스템](design.md)에 정의합니다.

### 플랫폼 통합

- `desktop.rs`의 `DesktopBridge`는 `tray.rs`의 `TrayController`와 `hotkey.rs`의 `HotKeyController`(`HotkeyConfig`)를 각각 초기화합니다. 일부 등록에 실패해도 성공한 기능은 유지합니다. 전역 이벤트 수신기를 공유하므로 프로세스당 하나만 활성화합니다.
- `window.rs`는 모니터 작업 영역을 조회합니다. Windows에서는 항상 위에 표시를 변경할 때 `SetWindowPos` 호출 후 `WS_EX_TOPMOST` 비트가 요청과 일치하는지 확인합니다.
- `autostart.rs`는 `AutoStart` 트레이트와 `OsAutoStart` 구현을 제공합니다. `instance.rs`의 `SingleInstanceGuard`는 Windows에서 Named Mutex, 그 외 환경에서 파일 잠금으로 중복 실행을 막습니다. 비-Windows 테스트에서도 같은 경로에 별도 잠금 파일이 생기지 않도록 잠금 해제 후 파일을 남깁니다.

## 3. 멀티 윈도우 상태 동기화 흐름

### 앱 모듈 배치와 저장 계약

| `crates/app/src` 모듈 | 역할 |
| --- | --- |
| `main.rs`, `assets.rs` | 앱 초기화와 의존성 조립, 앱 아이콘과 GPUI 기본 에셋 제공 |
| `shortcuts.rs` | 로컬 액션·키 바인딩·OS별 표시 라벨을 한곳에서 정의합니다. |
| `relative_time.rs` | 현지 시각을 기준으로 상대 시간과 날짜를 표시합니다. |
| `app_state.rs`, `app_state/notes.rs` | `AppStore`는 `StoreErrorKind`로 오류를 구분합니다. `NoteCatalog`는 전체 목록과 검색 결과를 분리하고 초기 로드 실패 시 환영 메모 생성을 보류합니다. |
| `app_state/pin.rs`, `app_state/windows.rs` | `PinFailure`로 적용·복원·저장·롤백 실패를 구분합니다. `WindowRegistry`는 생성 중인 창과 열린 창, 실제 고정 상태를 추적합니다. |
| `hub_view.rs` | 허브 창에서 목록·검색 결과를 표시하고 목록 로드 실패 시 다시 불러올 수 있게 합니다. |
| `sticky_view.rs`, `sticky_view/save.rs` | 스티키 창의 편집·미리보기 전환을 조율하고 `EditorSaveState`로 저장과 닫기를 구분합니다. |
| `sticky_view/header.rs`, `sticky_view/status.rs` | 타이틀바의 버튼 영역은 `.occlude()`로 뒤쪽 드래그 영역과 분리합니다. 상태 표시줄에는 저장 상태와 오류를 표시합니다. |

#### 편집과 창 수명 주기

`base::Textarea`의 커서와 패딩은 메모별로 관리합니다. 저장할 때는 스티키 창이 변경된 본문과 좌표를 `PendingEdit`에 담아 `AppStore`로 전달합니다. 이 단방향 계약에서 편집 상태는 뷰가 소유하고, 저장에 성공한 항목만 대기 상태에서 해제합니다. 닫기는 편집 저장이 성공한 뒤 마지막 좌표와 닫힘 상태를 기록하는 별도 단계입니다.

GPUI는 하나의 프로세스 안에서 여러 OS 창을 띄우고 단일 공유 `Entity<AppStore>`를 구독(`cx.observe`)할 수 있습니다.

```mermaid
sequenceDiagram
    participant Bridge as DesktopBridge (트레이/전역 단축키)
    participant Store as Entity<AppStore>
    participant DB as SqliteNoteRepository
    participant Hub as NoteHubView (허브 창)
    participant Sticky as StickyNoteView (스티키 창 N)

    Sticky->>Store: PendingEdit 전달 (본문 300ms · 좌표 250ms 디바운스)
    Store->>DB: NoteRepository::update(id, patch, now)
    Store-->>Hub: cx.notify() (목록 미리보기·정렬 갱신)
    Store-->>Sticky: cx.notify() (열린 창 상태 일관성 유지)

    Store->>Bridge: poll_platform_events (120ms 타이머)
    Bridge-->>Store: PlatformEvent::NewNote
    Store->>DB: NoteRepository::create(note) (AppStore::create_and_open_note, 좌표 100+24n)
    Store->>Sticky: open_sticky_window → gpui_kit::open_window(StickyNoteView)
```

- **단일 진실 공급원(Single Source of Truth)**: SQLite DB가 영구 저장 정본이고, 런타임 메모리 캐시와 열린 창 레지스트리는 `Entity<AppStore>`가 단독 소유합니다.
- **자동 저장**: 스티키 창은 본문 변경을 300ms, 창 이동·크기 변경을 250ms 디바운스 후 저장합니다. 창 닫기, 앱 종료, 메모 삭제 시에는 대기 중인 타이머를 취소하고 최신 내용을 즉시 동기 저장(flush)하며, 저장에 실패하면 창과 편집 내용을 유지합니다. 미리보기 전환 시에는 변경된 본문만 즉시 저장합니다. 색상과 항상 위에 표시 변경은 즉시 저장합니다.
- **새 메모 배치**: `AppStore::create_and_open_note`는 열려 있거나 생성 중인 스티키 창 수 `n`(10개 주기)에 따라 `(100 + 24n, 100 + 24n)` 위치에 새 메모를 엽니다.
- **플랫폼 이벤트 브리지**: 앱은 120ms 주기로 `DesktopBridge` 이벤트를 폴링합니다. 트레이의 `ShowHub`는 허브 창을 열거나 앞으로 가져오고, 전역 단축키의 `ToggleHub`는 허브 창을 열거나 닫습니다.
- **중복 창 방지**: 이미 열린 `NoteId`를 허브 창에서 다시 클릭하면 새 창을 만들지 않고 기존 `AnyWindowHandle`을 활성화(`activate_window`)합니다.
- **다중 모니터 복원**은 `app_state/windows.rs`에서 GPUI `cx.displays()`의 논리 작업 영역을 기준으로 처리합니다. 도메인의 `clamp_bounds_to_monitors`로 좌표를 보정한 뒤 `target_monitor_index`로 모니터를 골라 `WindowOptions.display_id`를 지정합니다. 목록이 비면 `platform`의 `active_monitors()`로 작업 영역을 조회해 좌표만 보정합니다.

## 4. SQLite 스키마 설계 (WAL + FTS5 trigram)

`crates/storage/src/lib.rs`는 모듈 선언과 재수출만 담당합니다. `repository.rs`는 `NoteRepository` 계약을 정의하고 `sqlite.rs`는 연결과 트랜잭션을 관리합니다. `paths.rs`는 설치형·포터블 경로를 결정하고 `test_temp_dir.rs`는 `#[cfg(test)]`에서만 임시 디렉터리를 관리합니다.

### 연결과 마이그레이션

연결 시 아래 PRAGMA를 적용합니다. 파일 DB가 WAL 모드로 전환되지 않으면 열기를 거부합니다.

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
```

마이그레이션은 `PRAGMA user_version` 게이트로 실행합니다(`crates/storage/src/migrations.rs`). 현재 버전은 `CURRENT_SCHEMA_VERSION = 1`입니다. 버전 `0`이면 아래 V1 스키마를 한 트랜잭션으로 생성하고, 현재 버전이면 건너뛰며, 그 밖의 버전(미래 버전 포함)은 `StorageError::UnsupportedSchemaVersion`으로 거부해 기존 데이터를 보존합니다.

```sql
CREATE TABLE notes (
    id TEXT PRIMARY KEY NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    color TEXT NOT NULL DEFAULT 'yellow',
    always_on_top INTEGER NOT NULL DEFAULT 0,
    is_open INTEGER NOT NULL DEFAULT 1,
    pos_x REAL,
    pos_y REAL,
    width REAL NOT NULL DEFAULT 320.0,
    height REAL NOT NULL DEFAULT 360.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);
CREATE INDEX idx_notes_active_updated ON notes (deleted_at, updated_at DESC);
CREATE VIRTUAL TABLE notes_fts USING fts5(
    body, content='notes', content_rowid='rowid', tokenize='trigram'
);
-- 외부 콘텐츠 색인 동기화 트리거 3종
CREATE TRIGGER notes_ai AFTER INSERT ON notes ...;  -- 새 본문 색인 추가
CREATE TRIGGER notes_ad AFTER DELETE ON notes ...;  -- 기존 본문 색인 삭제
CREATE TRIGGER notes_au AFTER UPDATE ON notes
WHEN old.body IS NOT new.body OR old.rowid != new.rowid ...;  -- 본문 또는 rowid 변경 시 재색인
PRAGMA user_version = 1;
```

### 검색과 색인

`migrations.rs`의 `notes_ai`와 `notes_ad`는 삽입·삭제 시 외부 콘텐츠 색인을 동기화합니다. `notes_au`는 `body` 또는 `rowid`가 바뀔 때만 기존 항목을 지우고 다시 색인합니다.

`sqlite_search.rs`는 검색어의 앞뒤 공백을 제거하고 Rust의 `to_lowercase()`로 소문자로 변환합니다. 빈 검색어는 본문을 제한하지 않습니다.

1. 변환한 검색어가 3자 이상이면 FTS5 trigram 구문 검색으로 후보를 좁힙니다. NUL, 비ASCII 소문자 또는 결합 윗점(`U+0307`)이 있으면 색인에서 후보가 누락될 수 있어 이 단계를 건너뜁니다.
2. 짧은 검색어와 FTS5 후보 모두 본문을 같은 방식으로 소문자로 변환해 `contains`로 대조합니다. SQL·FTS 구문 문자와 NUL도 리터럴로 취급합니다.

### 수정·삭제·복원

`sqlite.rs`는 다음 조건을 SQL 쓰기 문에 포함해 원자적으로 검사합니다. ID가 없으면 `NoteNotFound`를 반환합니다. ID가 있지만 상태 조건이 맞지 않으면 같은 트랜잭션에서 이를 확인하고 `InvalidNoteState`를 반환합니다.

| 연산 | 허용 상태 | 결과 |
| --- | --- | --- |
| `update` | 활성 | 지정한 필드와 수정 시각을 갱신합니다. |
| `soft_delete` | 활성 | 창을 닫힌 상태로 기록하고 휴지통으로 이동합니다. |
| `restore` | 휴지통 | 삭제 시각을 지우고 열린 상태로 복원합니다. |
| `purge` | 활성 또는 휴지통 | ID만으로 영구 삭제합니다. |

활성 여부는 `deleted_at IS NULL`로 판단합니다. 창이 닫혀 있어도 활성 메모는 복원할 수 없으며, 휴지통의 메모는 수정하거나 다시 소프트 삭제할 수 없습니다.

### Markdown 내보내기

`export.rs`의 `export_notes_to_dir`는 활성 메모별로 임시 파일을 완성한 뒤 하드 링크로 최종 경로에 원자적으로 게시합니다. 하드 링크가 `ErrorKind::Unsupported`로 실패하면 최종 파일을 새로 만들어 직접 쓰므로 **쓰는 도중 일부 내용이 보일 수 있습니다**. 이름이 겹치면 접미사를 붙여 기존 파일을 보존합니다. 첫 오류에서 중단하며 이미 내보낸 파일은 유지합니다.

## 5. 아키텍처 결정 기록 (ADR)

의존성 버전 정본은 루트 [Cargo.toml](../Cargo.toml)의 `[workspace.dependencies]`이며, 도구 버전 정본은 [mise.toml](../mise.toml)입니다.

| 결정 | 선택 | 대안 | 채택 근거 |
| --- | --- | --- | --- |
| **UI 스택** | `gpui-kit` | 순수 `gpui` | 순수 GPUI는 멀티라인 에디터, 한글 IME(`EntityInputHandler`), 마크다운 렌더러, 팝오버를 직접 구현해야 함. `gpui-kit`은 버전 정렬된 `gpui`, `TextareaState`, `TextView::markdown`(`TaskToggleEvent`)을 통합 제공. |
| **데이터 저장** | SQLite 단일 DB (`rusqlite` `bundled`, WAL + FTS5) | `.md` 파일 + 인덱스 하이브리드 | 스티키 메모는 파일명 없이 본문, 창 좌표, 색상, 열림 상태가 자동 저장됨. SQLite 하나로 크래시 안전성과 한글 검색을 확보하고 `.md`는 내보내기로 분리. |
| **워크스페이스** | 4-Crate (`domain`/`storage`/`platform`/`app`) | 단일 바이너리 / 2-Crate | GPUI 컴파일 비용에서 업무·DB 테스트를 분리하고, `unsafe`를 `platform` Win32 FFI 경계로만 봉쇄. |
| **macOS 개발 빌드** | `gpui-kit`의 `gpui-pre` 피처가 활성화하는 `runtime_shaders` | 전체 Xcode 필수 요구 | Command Line Tools만 설치된 macOS에서도 `xcrun metal` 없이 `cargo build`/`mise run dev` 가능. 별도 직접 의존성 불필요. |
| **도구·품질 게이트** | 순수 Rust + `mise` (`nextest`, `deny`, `typos`, `taplo`, `lefthook`) | Node 기반 Husky/commitlint 혼합 | Node.js 없이 단일 정본 `mise.toml`로 포맷, 철자, 린트, 공급망 검사, Git 훅(Conventional Commits 포함)을 로컬과 CI에서 동일하게 재현. |

## 6. 알려진 제약 및 후속 과제

- **휴지통·내보내기 UI**: 소프트 삭제 복구·영구 삭제와 `.md` 내보내기는 저장소 계층에만 구현되어 있으며, 허브 창 진입점을 후속 추가합니다.
- **Windows 실기 검증 필요**: macOS 개발 환경에서는 아래 항목을 직접 실행할 수 없으므로 GitHub Actions `windows-latest` 검증과 별도로 Windows 실기 QA가 필요합니다.
  - Win32 `HWND_TOPMOST`, `HKCU\Run`, `EnumDisplayMonitors`, Named Mutex
  - Microsoft 한글 IME 조합
  - 125%/150% DPI 배율
- **설치형 인스톨러와 앱 아이콘**: 현재는 포터블 `.zip` 아티팩트 생성까지 연결했으며, `.msi`(WiX) / NSIS 스크립트와 앱 아이콘(`.ico`)은 [packaging/README.md](../packaging/README.md#3-설치형-인스톨러-msi--nsis-exe-후속-단계-확장-지점)의 확장 지점에 따라 후속 추가합니다.
- **릴리스 게시**: 포터블 ZIP은 GitHub Actions 아티팩트로만 업로드하며 GitHub Release 자동 게시는 후속 과제입니다.
