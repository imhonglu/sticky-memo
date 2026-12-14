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
| `sticky-memo-domain` | 값 모델(`Note`, `NoteId`(UUID v7), `StickyColor`, `WindowBounds`, `MonitorRect`), 체크리스트 파싱/토글, 다중 모니터 화면 밖 좌표 클램핑 | OS API, SQL, 파일 I/O, GPUI 타입, `unsafe` |
| `sticky-memo-storage` | `NoteRepository` 트레이트, SQLite WAL과 `busy_timeout`, `user_version` 마이그레이션, FTS5 trigram 검색, 설치형·포터블 경로 해석, `.md` 내보내기 | UI 상태, Win32 FFI, `unsafe` |
| `sticky-memo-platform` | `DesktopBridge`(트레이 `tray-icon`, 전역 단축키 `global-hotkey`, `PlatformEvent`), `AutoStart`/`OsAutoStart`(`HKCU\Run`), `SingleInstanceGuard`, `active_monitors`, `set_window_always_on_top`(`HWND_TOPMOST`) | SQL, GPUI 뷰 렌더 로직 (Win32 FFI만 제한적 `unsafe`) |
| `sticky-memo-app` | `AppStore`(`Entity<AppStore>`), 허브 창(`NoteHubView`), 스티키 창(`StickyNoteView`), 멀티 윈도우 동기화, 디바운스 자동 저장, 120ms 플랫폼 이벤트 폴링 브리지 | 직접 SQL 작성, 직접 Win32 FFI, `unsafe` |

## 3. 멀티 윈도우 상태 동기화 흐름

GPUI는 하나의 프로세스 안에서 여러 OS 창을 띄우고 단일 공유 `Entity<AppStore>`를 구독(`cx.observe`)할 수 있습니다.

```mermaid
sequenceDiagram
    participant Bridge as DesktopBridge (트레이/전역 단축키)
    participant Store as Entity<AppStore>
    participant DB as SqliteNoteRepository
    participant Hub as NoteHubView (허브 창)
    participant Sticky as StickyNoteView (스티키 창 N)

    Sticky->>Store: save_editor(note_id, body, bounds) (본문 300ms · 좌표 250ms 디바운스)
    Store->>DB: NoteRepository::update(id, patch, now)
    Store-->>Hub: cx.notify() (목록 미리보기·정렬 갱신)
    Store-->>Sticky: cx.notify() (열린 창 상태 일관성 유지)

    Store->>Bridge: poll_platform_events (120ms 타이머)
    Bridge-->>Store: PlatformEvent::NewNote
    Store->>DB: NoteRepository::create(note) (AppStore::create_and_open_note, 좌표 100+24n)
    Store->>Sticky: open_sticky_window → gpui_kit::open_window(StickyNoteView)
```

- **단일 진실 공급원(Single Source of Truth)**: SQLite DB가 영구 저장 정본이고, 런타임 메모리 캐시와 열린 창 레지스트리는 `Entity<AppStore>`가 단독 소유합니다.
- **자동 저장**: 스티키 창은 본문 변경을 300ms, 창 이동·크기 변경을 250ms 디바운스 후 저장합니다. 창 닫기, 앱 종료, 미리보기 전환, 메모 삭제 시에는 대기 중인 타이머를 취소하고 최신 내용을 즉시 동기 저장(flush)하며, 저장에 실패하면 창과 편집 내용을 유지합니다. 색상과 항상 위에 표시 변경은 즉시 저장합니다.
- **새 메모 배치**: `AppStore::create_and_open_note`는 열려 있거나 생성 중인 스티키 창 수 `n`(10개 주기)에 따라 `(100 + 24n, 100 + 24n)` 위치에 새 메모를 엽니다.
- **플랫폼 이벤트 브리지**: 앱은 120ms 주기로 `DesktopBridge` 이벤트를 폴링합니다. 트레이의 `ShowHub`는 허브 창을 열거나 앞으로 가져오고, 전역 단축키의 `ToggleHub`는 허브 창을 열거나 닫습니다.
- **중복 창 방지**: 이미 열린 `NoteId`를 허브 창에서 다시 클릭하면 새 창을 만들지 않고 기존 `AnyWindowHandle`을 활성화(`activate_window`)합니다.
- **다중 모니터 복원**: 저장된 `WindowBounds`로 스티키 창을 복원하기 직전에 GPUI `cx.displays()`의 논리 좌표 영역으로 `sticky_memo_domain::clamp_bounds_to_monitors`를 적용하고, 창이 속한 디스플레이를 `WindowOptions.display_id`로 지정합니다. 디스플레이 목록이 비어 있으면 `sticky_memo_platform::active_monitors()`로 폴백합니다.

## 4. SQLite 스키마 설계 (WAL + FTS5 trigram)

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
WHEN old.body IS NOT new.body OR old.rowid != new.rowid ...;  -- 본문 변경 시에만 재색인
PRAGMA user_version = 1;
```

- **한글 부분 검색 전략**: 검색어를 trim한 뒤 NUL을 포함하지 않는 3자 이상이면 FTS5 `trigram` 구문 검색으로 후보를 좁힙니다(`"회의록"`, `"프로젝트"`). 1~2자 검색어(`"일"`, `"메모"`)나 NUL을 포함한 검색어는 Rust의 Unicode 소문자 변환(`to_lowercase`) 후 부분 일치로 필터링합니다. SQL·FTS 구문 문자는 모두 리터럴로 취급합니다.
- **트리거 동기화**: `notes_ai`, `notes_ad`, `notes_au` 트리거가 `notes_fts` 외부 콘텐츠 색인을 자동 동기화합니다. 메타데이터만 바뀐 `UPDATE`는 재색인하지 않습니다.
- **소프트 삭제(휴지통)**: `deleted_at` 컬럼과 `NoteRepository::restore`/`purge`로 복구·영구 삭제를 지원합니다. 저장소 계층 구현은 완료했으며 앱 UI는 아직 연결하지 않았습니다.
- **`.md` 내보내기**: `export_notes_to_dir`는 임시 파일에 먼저 쓴 뒤 `hard_link`로 원자적으로 게시하고, 이름이 겹치면 접미사를 붙입니다. 저장소 계층 구현은 완료했으며 앱 UI는 아직 연결하지 않았습니다.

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
