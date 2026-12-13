# 아키텍처 설계 (`sticky-memo`)

> 상태: **초안 합의 완료 · 프로토타입 구현 중**

## 1. 목표와 제약

- **제품 형태**: Windows Sticky Notes 스타일의 멀티 윈도우 플로팅 스티키 메모 앱 (개별 스티키 창 + 전체 목록·검색 허브 창)
- **편집 경험**: 마크다운 원문 편집 + 인터랙티브 체크리스트 토글/미리보기, Windows 한글 IME 호환
- **데이터 신뢰성**: 타이핑·창 위치·색상·항상 위 상태의 실시간 자동저장, 크래시 복구, 한글 부분 검색
- **개발 워크플로**: macOS에서 일상 개발·UI 실행·단위/통합 테스트를 수행하고, GitHub Actions `windows-latest` 및 Windows 실기에서 네이티브 빌드·검증·패키징 수행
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
| `sticky-memo-domain` | `Note`·`NoteId`(UUID v7)·`StickyColor`·`WindowBounds`·`MonitorRect`, 체크리스트 파싱/토글, 멀티모니터 화면 밖 좌표 클램핑 | OS API, SQL, 파일 I/O, GPUI 타입, `unsafe` |
| `sticky-memo-storage` | `NoteRepository` 트레이트, SQLite WAL/busy_timeout/마이그레이션/FTS5 trigram 검색, `%LOCALAPPDATA%` vs 포터블 경로 해석, `.md` 내보내기 | UI 상태, Win32 FFI, `unsafe` |
| `sticky-memo-platform` | `PlatformServices`·`PlatformEvent` 채널, 트레이(`tray-icon`), 글로벌 단축키(`global-hotkey`), 창별 `HWND_TOPMOST`, 단일 인스턴스, 자동 실행(`HKCU\Run`), 모니터 작업영역 조회 | SQL, GPUI 뷰 렌더 로직 (Win32 FFI만 제한적 `unsafe`) |
| `sticky-memo-app` | `AppStore`(`Entity<AppStore>`), 허브 창(`NoteHubView`), 개별 스티키 창(`StickyNoteView`), 멀티 윈도우 동기화, 디바운스 저장, 트레이/핫키 이벤트 브리지 | 직접 SQL 작성, 직접 Win32 FFI, `unsafe` |

## 3. 멀티 윈도우 상태 동기화 흐름

GPUI는 하나의 프로세스 안에서 여러 OS 창을 띄우고 단일 공유 `Entity<AppStore>`를 구독(`cx.observe`)할 수 있습니다.

```mermaid
sequenceDiagram
    participant Tray as Platform(Tray/Hotkey)
    participant Store as Entity<AppStore>
    participant DB as SqliteNoteRepository
    participant Hub as NoteHubView (허브 창)
    participant Sticky as StickyNoteView (스티키 창 N)

    Sticky->>Store: update_body(note_id, markdown)
    Store->>DB: save_note (디바운스/즉시 반영)
    Store-->>Hub: cx.notify() (목록 미리보기·정렬 갱신)
    Store-->>Sticky: cx.notify() (열린 창 상태 일관성 유지)

    Tray->>Store: PlatformEvent::NewNote (채널 브리지)
    Store->>DB: create_note(default bounds, color)
    Store->>Sticky: gpui_kit::open_window(StickyNoteView)
```

- **단일 진실 공급원(Single Source of Truth)**: SQLite DB가 영구 저장 정본이고, 런타임 메모리 캐시와 열린 창 레지스트리(`HashMap<NoteId, AnyWindowHandle>`)는 `Entity<AppStore>`가 단독 소유합니다.
- **중복 창 방지**: 이미 열린 `NoteId`를 허브에서 다시 클릭하면 새 창을 만들지 않고 기존 `AnyWindowHandle`을 활성화(`activate_window`)합니다.
- **멀티모니터 복구**: 저장된 `WindowBounds`로 스티키 창을 복원하기 직전에 `platform::active_monitors()`와 `domain::window::clamp_bounds_to_monitors(...)`를 통과시켜 분리된 모니터 좌표에 창이 숨는 문제를 방지합니다.

## 4. SQLite 스키마 설계 (WAL + FTS5 trigram)

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;

CREATE TABLE IF NOT EXISTS notes (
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

CREATE INDEX IF NOT EXISTS idx_notes_active_updated
    ON notes (deleted_at, updated_at DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
    body,
    content='notes',
    content_rowid='rowid',
    tokenize='trigram'
);
```

- **한글 부분검색 전략**: FTS5 `trigram` 토크나이저는 3글자 이상 한글 부분 문자열(`"회의록"`, `"프로젝트"`)을 색인에서 즉시 검색합니다. 1~2글자 짧은 검색어(`"일"`, `"메모"`)나 특수문자 쿼리는 `LIKE '%...%' ESCAPE '\'`로 자동 폴백해 누락 없는 검색 경험을 보장합니다.
- **트리거 동기화**: `notes`의 `INSERT`/`UPDATE`/`DELETE` 트리거가 `notes_fts` 외부 콘텐츠 테이블을 자동 동기화합니다.
- **소프트 삭제(휴지통)**: `deleted_at` 컬럼으로 실수 삭제 시 복구 가능한 구조를 기본 내장합니다.

## 5. 아키텍처 결정 기록 (ADR)

| 결정 | 선택 | 대안 | 채택 근거 |
| --- | --- | --- | --- |
| **UI 스택** | `gpui-kit 0.13.0` | 순수 `gpui 0.3.0` | 순수 GPUI는 멀티라인 에디터·한글 IME(`EntityInputHandler`)·마크다운 렌더러·팝오버를 직접 구현해야 함. `gpui-kit`은 버전 정렬된 `gpui` + `TextareaState` + `TextView::markdown`(`TaskToggleEvent`)을 통합 제공. |
| **데이터 저장** | SQLite 단일 DB (`rusqlite` `bundled`, WAL + FTS5) | `.md` 파일 + 인덱스 하이브리드 | 스티키 메모는 파일명 없이 본문과 창 좌표·색상·열림 상태가 실시간 자동저장됨. SQLite 하나로 크래시 안전성과 한글 검색을 확보하고 `.md`는 내보내기로 분리. |
| **워크스페이스** | 4-Crate (`domain`/`storage`/`platform`/`app`) | 단일 바이너리 / 2-Crate | GPUI 컴파일 비용에서 업무·DB 테스트를 분리하고, `unsafe`를 `platform` Win32 FFI 경계로만 봉쇄. |
| **macOS 개발 빌드** | `gpui-pre-platform`의 `runtime_shaders` 피처 (macOS 타깃 전용) | 전체 Xcode 필수 요구 | Command Line Tools만 설치된 macOS에서도 `xcrun metal` 없이 `cargo build`/`mise run dev` 가능. Windows 릴리스 타깃에는 영향 없음. |
| **도구·품질 게이트** | 순수 Rust + `mise` (`nextest`, `deny`, `typos`, `taplo`, `lefthook`) | Node 기반 Husky/commitlint 혼합 | Node.js 의존성을 제거하면서도 기존 `project-template` 수준의 자동 검증·포맷·철자·공급망·Git 훅 규율을 유지. |

## 6. 알려진 제약 및 후속 검증 항목

- **Windows 실기 검증 필요**: macOS 개발 환경에서는 Win32 `HWND_TOPMOST`, `HKCU\Run`, `EnumDisplayMonitors`, Named Mutex, Microsoft 한글 IME 조합, 125%/150% DPI 배율을 직접 실행할 수 없으므로 GitHub Actions `windows-latest` 컴파일 검증과 별도로 Windows 실기 QA가 필요합니다.
- **설치형 인스톨러 스크립트**: 프로토타입에서는 포터블 `.zip` 릴리스 파이프라인까지 연결하고, `.msi`(WiX) / NSIS 스크립트와 앱 아이콘(`.ico`)은 `packaging/README.md`의 확장 지점에 따라 후속 추가합니다.
- **창 이동·리사이즈 좌표 실시간 추적**: 프로토타입은 창 생성·색상·항상 위·본문·열림 상태를 즉시 저장하며, 창 드래그 종료 시 좌표 자동 동기화는 `Window::bounds()` 관찰 훅과 함께 고도화합니다.
