# 아키텍처 설계 (`sticky-memo`)

> 상태: **초안 합의 완료, 프로토타입 구현 중**

## 1. 목표와 제약

- **제품 형태**: Windows Sticky Notes 스타일의 멀티 창 플로팅 스티키 메모 앱 (개별 스티키 창 + 메모 목록과 검색을 담당하는 허브 창(`NoteHubView`))
- **편집 경험**: 마크다운 위지윅 블록 편집과 원문 편집 전환, 체크리스트 토글, Windows 한글 IME 호환
- **데이터 신뢰성**: 아래 상태의 자동 저장과 크래시 복구, 한글 부분 검색
  - 본문, 창 위치·크기
  - 색상, 상단 고정 상태, 열림 상태
- **개발 워크플로**: macOS에서 일상 개발, UI 실행, 단위 테스트를 수행하고 Windows 실기에서 네이티브 동작을 검증하고 패키징합니다.
  - GitHub Actions는 `windows-latest`에서 `mise run check`를, `macos-latest`에서 `mise run check-rust`를 실행합니다.
  - CI에서 문서 전용으로 판정한 PR에서는 `windows-latest`에서 `mise run check-docs`만 실행하고 `macos-latest` 작업을 생략합니다.
- **안전성과 유지보수**: Rust 입문자도 실수하기 어려운 컴파일 타임 경계(단방향 크레이트, `unsafe` 격리, `unwrap`/`panic` 차단)

## 2. 4개 크레이트 워크스페이스 의존 그래프

```mermaid
flowchart TD
    App["sticky-memo-app<br/>(GPUI · gpui-kit 멀티 창 UI)"]
    Storage["sticky-memo-storage<br/>(SQLite WAL · FTS5 trigram · .md Export)"]
    Platform["sticky-memo-platform<br/>(Win32 FFI · Tray · Hotkey · macOS Dev)"]
    Domain["sticky-memo-domain<br/>(Note · NoteColor · ChecklistStats · WindowBounds)"]

    App --> Storage
    App --> Platform
    App --> Domain
    Storage --> Domain
    Platform --> Domain
```

### 책임 소유권

| 크레이트 | 소유 책임 | 금지 경계 |
| --- | --- | --- |
| `sticky-memo-domain` | 값 모델(`AppSettings`, `Note`, `NoteId`(UUID v7), `NoteColor`, `StickyColor`, `CustomColorPreset`, `WindowBounds`, `MonitorRect`), 메모 상태 전이 조건, 마크다운 블록 편집·인라인 서식, 체크리스트 집계·토글, 창 좌표 보정·모니터 선택 | 화면 표현 정책, OS API, SQL, 파일 I/O, GPUI 타입, `unsafe` |
| `sticky-memo-storage` | `NoteRepository`·`SettingsRepository`·`ColorPresetRepository` 트레이트, SQLite WAL과 `busy_timeout`, `user_version` 마이그레이션, FTS5 trigram 검색, 설치형·포터블 경로 해석, `.md` 내보내기, [atomic_write.rs](../crates/storage/src/atomic_write.rs)의 복구·내보내기·첨부용 임시 파일 생성·동기화·정리 | UI 상태, Win32 FFI, `unsafe` |
| `sticky-memo-platform` | `DesktopBridge`(트레이 `tray-icon`, 전역 단축키 `global-hotkey`, `PlatformEvent`), `AutoStart`/`OsAutoStart`(`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`), `SingleInstanceGuard`, `active_monitors`, `set_window_always_on_top`(`HWND_TOPMOST`) | SQL, GPUI 뷰 렌더 로직 (Win32 FFI만 제한적 `unsafe`) |
| `sticky-memo-app` | `AppStore`(`Entity<AppStore>`), 허브 창(`NoteHubView`), 스티키 창(`StickyNoteView`), 색상·스타일, 멀티 창 동기화, 디바운스 자동 저장, 120ms 플랫폼 이벤트 폴링 브리지 | 직접 SQL 작성, 직접 Win32 FFI, `unsafe` |

### 도메인과 화면 표현

`crates/domain/src`에서 `note_id.rs`는 식별자, `note.rs`는 메모와 수정·삭제·복원 가능 조건, `error.rs`는 도메인 오류를 정의합니다. `markdown/parser.rs`는 코드 블록을 제외하고 체크박스의 위치와 상태를 판별합니다. `markdown.rs`는 이 결과를 바탕으로 GFM 체크리스트를 집계하거나 토글합니다. `window.rs`는 주어진 작업 영역을 기준으로 창 좌표를 보정하고 대상 모니터를 선택합니다.

[markdown/blocks.rs](../crates/domain/src/markdown/blocks.rs)는 `parse_blocks`로 마크다운을 `MarkdownBlock` 목록으로 분해하고 `serialize_blocks`로 다시 조립합니다. 문단의 자동 승격, 커서 위치에서의 분할과 목록 이어쓰기, 블록 시작점에서의 서식 해제와 병합을 처리합니다. 표는 줄바꿈을 정규화한 원문을 `Raw` 블록에 보관합니다.

[markdown/inline.rs](../crates/domain/src/markdown/inline.rs)의 `parse_inline`은 평문과 굵게·기울임·밑줄·취소선·인라인 코드의 UTF-8 바이트 범위를 반환합니다. `toggle_inline_format`은 굵게·기울임·밑줄 기호를 추가하거나 제거한 원문과 새 선택 범위를 반환합니다.

[settings.rs](../crates/domain/src/settings.rs)의 `AppSettings`는 모든 메모가 공유하는 본문 글꼴과 글자 크기를 담습니다. 기본값은 시스템 기본 글꼴(`None`)과 `BodyFontSize::Medium`입니다. `BodyFontSize`는 글자 크기와 행간을 네 단계로 묶고, 저장 식별자(`13`·`14`·`16`·`18`)를 파싱할 때 지원하지 않는 값이면 `ParseBodyFontSizeError`를 반환합니다.

`color.rs`는 내장 6색의 식별자 `StickyColor`를 정의합니다. [color_preset.rs](../crates/domain/src/color_preset.rs)의 `NoteColor`는 내장색(`BuiltIn`)과 사용자 지정 프리셋(`Custom`)을 구분합니다. DB와 직렬화에 내장색은 기존 소문자 키를, 프리셋은 `custom:<uuid>`를 사용합니다. 기본값은 크림색(`yellow`)입니다.

`CustomColorPreset`은 `ColorPresetId`(신규 발급 시 UUID v7), 이름, 24비트 sRGB 배경색, 표시 순서와 생성 시각을 보관합니다. 이름의 앞뒤 공백을 제거한 뒤 빈 이름, 제어 문자 포함, 32자 초과를 `ColorPresetError`로 구분합니다.

`crates/app/src/theme.rs`와 하위 `theme/` 모듈(`palette`, `oklch`, `contrast`, `buttons`, `editor`, `fonts`)이 허브 창·스티키 창의 색상·타이포그래피·여백·반경 토큰, 다크 판정, 한국어 라벨, WCAG 대비 검증, 편집기·마크다운 스타일을 관리합니다.

### 플랫폼 통합

- `desktop.rs`의 `DesktopBridge`는 `tray.rs`의 `TrayController`와 `hotkey.rs`의 `HotKeyController`(`HotkeyConfig`)를 각각 초기화합니다. 일부 등록에 실패해도 성공한 기능은 유지합니다. 전역 이벤트 수신기를 공유하므로 프로세스당 하나만 활성화합니다.
- `window/monitors.rs`는 활성 모니터의 작업 영역을 조회하고 `window.rs`는 `active_monitors`를 재수출합니다.
- `window.rs`의 `set_window_always_on_top`은 Windows에서 핸들 조회나 `SetWindowPos`가 실패하면 `PlatformError::WindowControl`을 반환합니다. 적용 후 `WS_EX_TOPMOST` 조회가 실패하면 한 번 더 조회합니다. `TopmostApplyOutcome`은 요청과 일치한 상태(`Applied`), 불일치한 실제 상태(`Mismatch`), 두 번 모두 조회에 실패한 상태(`Unverified`)를 구분합니다.
- `autostart.rs`는 `AutoStart` 트레이트와 `OsAutoStart` 구현을 제공합니다. `autostart/win32.rs`는 Win32 FFI로 `시작 시 자동 실행` 레지스트리 설정을 관리합니다.
- `instance.rs`의 `SingleInstanceGuard`는 Windows에서 Named Mutex, 그 외 환경에서 파일 잠금으로 중복 실행을 막습니다. 비-Windows 테스트에서도 같은 경로에 별도 잠금 파일이 생기지 않도록 잠금 해제 후 파일을 남깁니다.

## 3. 멀티 창 상태 동기화 흐름

### 앱 모듈 배치와 저장 계약

| `crates/app/src` 모듈 | 역할 |
| --- | --- |
| `main.rs`, `assets.rs` | 앱을 초기화하고 의존성을 조립하며 앱 아이콘과 GPUI 기본 에셋을 제공합니다. |
| [theme/fonts.rs](../crates/app/src/theme/fonts.rs) | `FontCatalog`는 시스템 글꼴에서 세로쓰기용·내부용·지정된 기호 전용 글꼴과 중복 이름을 제외하고 권장·기타 목록을 구성합니다. 두 목록에서 대소문자를 구분하지 않고 부분 문자열을 검색합니다. |
| [font_list.rs](../crates/app/src/font_list.rs) | 허브 창 설정과 스티키 창 서식 바에서 글꼴 검색 결과와 현재 선택을 표시합니다. |
| [theme/oklch.rs](../crates/app/src/theme/oklch.rs), [theme/palette.rs](../crates/app/src/theme/palette.rs) | `derive_custom_sticky_theme`은 배경색에서 OKLCH 팔레트를 파생하고 대비 보정 여부와 최소 대비율을 반환합니다. `resolve_sticky_theme`과 `resolve_color_label`은 프리셋을 찾지 못하면 크림색 테마와 이름을 반환합니다. |
| `shortcuts.rs` | 원문 전환(`TogglePreview`)과 굵게·기울임·밑줄(`ToggleBold`·`ToggleItalic`·`ToggleUnderline`) 등 앱 액션을 정의합니다. 각각 Windows에서는 `Ctrl+E`·`Ctrl+B`·`Ctrl+I`·`Ctrl+U`, macOS에서는 `⌘E`·`⌘B`·`⌘I`·`⌘U`에 연결합니다. |
| `relative_time.rs` | 현지 시각을 기준으로 상대 시간과 날짜를 표시합니다. |
| `app_state.rs`, `app_state/{notes,errors,persistence,settings,colors}.rs` | `AppStore`는 `errors.rs`의 `StoreErrorKind`로 오류를 구분합니다. `persistence.rs`는 편집 저장을, `settings.rs`는 본문 설정과 자동 실행을, `colors.rs`는 메모 색상과 사용자 지정 프리셋을 관리합니다. `NoteCatalog`는 전체 목록과 검색 결과를 분리하고 초기 로드 실패 시 환영 메모 생성을 보류합니다. |
| `app_state/{pin,windows,placement,lifecycle}.rs` | `WindowRegistry`는 창별 `EffectivePinState`를 보관하고 `PinFailure`는 적용·복원·검증·저장·롤백 실패를 구분합니다. `placement.rs`·`lifecycle.rs`가 디스플레이 배치와 창 열기·복원·닫기를 처리합니다. |
| `hub_view.rs`, `hub_view/{toolbar,settings,card,feedback}.rs` | 허브 창(`NoteHubView`)에서 메모 목록의 타이틀바·검색·필터, 설정 팝오버, 메모 카드, 오류·실행 취소 배너와 빈 상태를 표시합니다. `settings.rs`는 `시작 시 자동 실행` 스위치와 단축키 요약을 담당합니다. |
| `sticky_view.rs`, `sticky_view/{editor,persistence,save}.rs` | 스티키 창의 위지윅·원문 편집 전환과 저장·닫기 수명 주기를 조율하고 `EditorSaveState`로 저장과 닫기를 구분합니다. |
| [sticky_view/wysiwyg.rs](../crates/app/src/sticky_view/wysiwyg.rs) | `WysiwygEditor`가 활성 블록에 입력기 하나를 재사용하고 나머지 블록은 서식을 적용해 표시합니다. 블록 이동과 체크박스 클릭을 처리합니다. |
| [sticky_view/attachments.rs](../crates/app/src/sticky_view/attachments.rs) | `Paste` 액션을 가로채 클립보드에 공백을 제외한 텍스트가 있으면 텍스트를 우선합니다. 그 외에는 첫 이미지가 지원 형식(PNG·JPEG·GIF·WebP·BMP·TIFF)이면 첨부 파일로 저장하고 반환된 URI를 마크다운 이미지 블록에 삽입합니다. 위지윅 모드에서는 검증된 로컬 첨부 경로의 이미지를 `img()`로 본문에 인라인으로 표시합니다. |
| [sticky_view/format_bar.rs](../crates/app/src/sticky_view/format_bar.rs) | 하단 서식 바에서 인라인 서식과 원문 전환을 편집기에 연결하고 글꼴 선택과 크기 변경을 공유 `AppStore`에 전달합니다. |
| `sticky_view/color_popover.rs` | 색상 선택 팝오버에서 내장색·프리셋 선택, 프리셋 추가·수정·삭제와 실시간 미리보기를 처리합니다. |
| `sticky_view/{header,status}.rs` | 타이틀바와 삭제 확인 팝오버를 렌더링하고 상태바에 체크리스트 진행률과 저장·작업 오류를 표시합니다. |

GPUI·Windows UI 회귀 방지 규칙은 [에이전트 작업 지침](../AGENTS.md#ui디자인-규칙)을, 시각 기준과 색상 토큰은 [디자인 시스템](design.md)을 따릅니다.

#### 본문 설정 저장

[AppStore](../crates/app/src/app_state.rs)는 초기화할 때 `SettingsRepository::load_settings`로 본문 설정을 읽습니다. 조회에 실패하면 기본값을 유지하고 `StoreErrorKind::Settings` 오류를 기록합니다.

[settings.rs](../crates/app/src/app_state/settings.rs)의 `set_body_font_family`와 `set_body_font_size`는 글꼴 이름을 정규화한 뒤 값이 바뀐 경우에만 `save_settings`를 호출합니다. 저장에 성공하면 공유 설정을 갱신하고 실패하면 직전 값을 유지하며 오류를 기록합니다. 두 메서드는 결과를 구독 중인 뷰에 `cx.notify()`로 알립니다.

#### 사용자 지정 색상 프리셋 수명 주기

`AppStore`는 초기화할 때 `list_color_presets`로 공유 목록을 읽습니다. 조회에 실패하면 빈 목록을 유지하고 `StoreErrorKind::ColorPresets` 오류를 기록합니다.

[colors.rs](../crates/app/src/app_state/colors.rs)는 새 프리셋을 목록 끝에 추가하고 수정 시 ID·표시 순서·생성 시각을 유지합니다. 저장소 쓰기에 성공한 뒤 공유 목록을 갱신하고, 실패하면 기존 목록을 유지하며 오류를 기록합니다. 각 작업 결과는 `cx.notify()`로 허브 창과 스티키 창에 알립니다.

`delete_color_preset`이 오류 없이 끝나면 이미 삭제된 ID도 공유 목록에서 제거합니다. 해당 색상 필터가 선택되어 있으면 해제하고, 기본색으로 복원된 메모를 반영하기 위해 메모 목록을 다시 읽습니다.

#### 편집과 창 수명 주기

스티키 창은 위지윅 모드로 시작합니다. [editor.rs](../crates/app/src/sticky_view/editor.rs)의 `current_body`는 위지윅에서 편집한 경우에만 블록을 직렬화합니다. 편집 없이 모드를 오가면 원문 입력기의 내용을 그대로 사용해 목록 기호와 코드 펜스를 보존합니다.

`toggle_preview`는 한글 IME 조합 중이거나 변경된 본문을 저장하지 못하면 현재 모드를 유지합니다. 원문 모드로 전환할 때는 최신 본문으로 원문 입력기를 갱신하고, 위지윅으로 돌아올 때는 원문을 다시 파싱해 블록을 구성합니다. 두 모드 모두 서식 버튼과 단축키는 `apply_inline_format`을 통해 활성 입력기의 텍스트와 선택 범위를 갱신합니다.

스티키 창은 메모 제목에 맞춰 OS 창 제목을 `<메모 제목> - Sticky Memo`로 갱신합니다. 저장할 때는 스티키 창이 변경된 본문과 좌표를 `PendingEdit`에 담아 `AppStore`로 전달합니다. 이 단방향 계약에서 편집 상태는 뷰가 소유하고, 저장에 성공한 항목만 대기 상태에서 해제합니다. 내용이 있는 메모의 창 닫기는 편집 저장이 성공한 뒤 마지막 좌표와 닫힘 상태를 기록하는 별도 단계입니다.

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
    Store-->>Hub: cx.notify() (카드 본문 요약·정렬 갱신)
    Store-->>Sticky: cx.notify() (열린 창 상태 일관성 유지)

    Store->>Bridge: poll_platform_events (120ms 타이머)
    Bridge-->>Store: PlatformEvent::NewNote
    Store->>DB: NoteRepository::create(note) (AppStore::create_and_open_note, 좌표 100+24n)
    Store->>Sticky: open_sticky_window → gpui_kit::open_window(StickyNoteView)
```

- **단일 진실 공급원(Single Source of Truth)**: SQLite DB가 영구 저장 정본이고, 런타임 메모리 캐시와 열린 창 레지스트리는 `Entity<AppStore>`가 단독 소유합니다.
- **자동 저장**: 스티키 창은 본문 변경을 300ms, 창 이동·크기 변경을 250ms 디바운스 후 저장합니다. 편집 모드를 전환할 때는 변경된 본문만 즉시 저장합니다. 체크박스 토글과 이미지 삽입·삭제 시에도 본문을 즉시 저장합니다. 이미지 카드를 삭제할 때는 저장에 성공하고 저장된 본문이 현재 본문과 일치하며 해당 URI 참조가 남아 있지 않을 때만 첨부 파일을 삭제합니다. 색상 변경은 즉시 저장합니다.
- **상단 고정** 설정은 요청과 일치하는 상태를 확인한 뒤에만 변경값을 DB에 저장합니다. 불일치하면 확인한 실제 값을 표시합니다. 적용·복원·롤백 결과가 `EffectivePinState::Unverified`이면 마지막 확인값은 화면에만 사용하고, 다음 요청이 표시값과 같아도 OS에 다시 적용하고 검증합니다.
- **삭제**를 누르면 스티키 창에서는 내용이 있는 메모에만 확인 팝오버를 엽니다. 삭제를 진행할 때는 열린 편집기의 대기 중인 변경을 먼저 저장합니다. 저장에 실패하면 삭제를 중단하고 창과 편집 내용을 유지합니다. 내용이 있는 메모는 휴지통으로 보냅니다.
- **빈 메모**(`body.trim().is_empty()`)는 확인 팝오버 없이 즉시 영구 삭제합니다. 빈 메모의 스티키 창을 닫을 때도 본문을 저장하지 않고 영구 삭제합니다. 영구 삭제한 메모는 실행 취소 대상(`last_deleted`)에 추가하지 않으며 기존에 다른 메모가 대상이면 그대로 유지합니다.
- 휴지통으로 이동한 직후 메모 목록에서 **실행 취소**를 누르면 `AppStore::restore_last_deleted`가 마지막으로 휴지통에 보낸 메모의 ID로 `NoteCatalog::restore`를 호출합니다. 복원에 성공하면 실행 취소 대상을 지우고 스티키 창을 다시 엽니다. 배너의 `닫기`를 누르면 복원 없이 실행 취소 대상을 지웁니다.
- **대화형 앱 종료**: 트레이의 `PlatformEvent::Quit`과 macOS의 `Cmd+Q`·앱 메뉴 종료 액션(`QuitApp`)은 모두 `AppStore::request_quit`으로 연결합니다. `flush_all_interactive`는 열린 스티키 창마다 저장을 시도합니다. 실패한 메모가 있으면 개수와 ID를 기록하고 해당 창 하나를 활성화한 뒤 종료를 중단합니다. 모든 저장이 성공한 경우에만 `cx.quit()`을 호출합니다.
- **OS·GPUI 앱 종료**: 종료를 취소할 수 없는 `on_app_quit` 단계에서는 `AppStore::flush_all_for_quit`이 각 창의 기준 본문, 편집한 본문과 좌표를 확보한 뒤 저장을 시도합니다. 창을 활성화하지 않고 실패한 항목만 모아 DB와 같은 디렉터리의 `unsaved-recovery.json`에 원자적으로 백업합니다. 종료 콜백이 실행되지 않는 프로세스 강제 종료나 전원 차단에는 이 백업이 동작하지 않습니다.
- **시작 시 자동 복구**: DB를 연 직후 `AppStore`가 목록을 읽기 전에 `apply_unsaved_recovery`를 호출합니다. 원본에 적용한 수, 별도 복구본 수와 손상 파일 격리 여부를 경고로 기록합니다. 복구에 실패하면 오류를 기록하고 앱 시작을 계속합니다.
- **새 메모 배치**: `AppStore::create_and_open_note`는 열려 있거나 생성 중인 스티키 창 수 `n`(10개 주기)에 따라 `(100 + 24n, 100 + 24n)` 위치에 새 메모를 엽니다.
- **플랫폼 이벤트 브리지**: 앱은 120ms 주기로 `DesktopBridge` 이벤트를 폴링합니다. 트레이 아이콘을 우클릭하면 `새 메모`·`메모 목록 열기`·`종료` 메뉴가 나타납니다. 아이콘을 좌클릭하거나 `메모 목록 열기`를 선택하면 `ShowHub`가 허브 창을 열거나 앞으로 가져옵니다. 전역 단축키의 `ToggleHub`는 허브 창을 열거나 닫습니다.
- **중복 창 방지**: 이미 열린 `NoteId`를 허브 창에서 다시 클릭하면 새 창을 만들지 않고 기존 `AnyWindowHandle`을 활성화(`activate_window`)합니다.
- **다중 모니터 복원**은 `app_state/placement.rs`에서 GPUI `cx.displays()`의 논리 작업 영역을 기준으로 처리합니다. 도메인의 `clamp_bounds_to_monitors`로 좌표를 보정한 뒤 `target_monitor_index`로 모니터를 골라 `WindowOptions.display_id`를 지정합니다. 목록이 비면 `platform`의 `active_monitors()`로 작업 영역을 조회해 좌표만 보정합니다.

## 4. SQLite 스키마 설계 (WAL + FTS5 trigram)

`crates/storage/src/lib.rs`는 모듈 선언과 재수출만 담당합니다. `repository.rs`는 `NoteRepository`·`SettingsRepository`·`ColorPresetRepository` 계약을 정의하고 `sqlite.rs`는 연결과 트랜잭션을 관리합니다. `sqlite/row.rs`는 SQLite 행을 메모로 복원하고 저장 시각을 RFC 3339 형식으로 변환합니다. `sqlite/search.rs`는 필터와 FTS5로 검색 후보를 좁힌 뒤 메모 원문과 대조합니다. `paths.rs`는 설치형·포터블 경로를 결정하고 `test_temp_dir.rs`는 `#[cfg(test)]`에서만 임시 디렉터리를 관리합니다.

`recovery.rs`의 복구 계약에 따라 `save_unsaved_recovery`는 메모 ID별로 변경 사항을 필드 단위로 병합합니다. 새 항목에 없는 필드는 기존 미복구 값을 유지합니다. 임시 파일을 동기화한 뒤 `unsaved-recovery.json`을 원자적으로 교체합니다.

`apply_unsaved_recovery`는 기준 본문이 일치하거나 창 위치·크기만 바뀐 경우 활성 메모에 변경을 적용하고 닫힌 스티키 창을 다시 엽니다. 본문이 충돌하면 원본을 유지하고 편집 내용을 복구본에 저장합니다. 복구본에는 새 메모 ID를 부여합니다. 원본 첨부 디렉터리를 복사하지 않으므로 복구본에서 이미지가 표시되지 않을 수 있습니다.

원본이 삭제되었거나 누락된 경우 `recovery.rs`는 `!body.is_empty()`로 보존할 본문을 판정합니다. 일반 삭제 시의 `body.trim().is_empty()`와 달리 공백만 있는 본문도 보존합니다. 같은 변경에는 동일한 복구본 ID를 사용해 재시도 시 중복 생성을 방지합니다. 복구 실패 후 남은 항목을 다시 기록하는 데도 실패하면 복구 오류와 재기록 오류를 모두 보존합니다. 처리가 끝난 파일은 삭제하고 손상되었거나 지원하지 않는 버전의 파일은 격리합니다.

### 메모별 이미지 첨부 파일

[`crates/storage/src/attachments.rs`](../crates/storage/src/attachments.rs)는 이미지 데이터를 메모별 디렉터리에 저장하고 본문에서 참조할 URI를 반환합니다.

- `save_note_attachment`는 빈 데이터와 20 MiB를 초과하는 이미지를 거부합니다. 헤더의 매직 바이트로 PNG·JPEG·GIF·WebP·BMP·TIFF를 판별하고, 선언한 형식과 다르면 실제 헤더에 맞춰 확장자를 정합니다. 형식을 판별할 수 없으면 저장을 거부합니다.
- 같은 디렉터리에 임시 파일을 쓰고 동기화한 뒤 이름을 변경해 `<data_dir>/attachments/<note_id>/<uuid>.<ext>`에 원자적으로 저장합니다.
- `resolve_note_attachment_path`는 `sticky-attachment://` 뒤에 최대 128바이트의 단일 파일명만 허용합니다. 확장자 앞에는 ASCII 영숫자와 `-`·`_`만 허용하고 확장자는 `png`·`jpg`·`jpeg`·`gif`·`webp`·`bmp`·`tiff`로 제한합니다. 파일 존재 여부와 심볼릭 링크는 확인하지 않습니다.
- `delete_note_attachment`는 파일을 삭제한 뒤 메모별 디렉터리가 비면 제거를 시도합니다. `purge_note_attachments`는 해당 메모의 첨부 디렉터리와 파일을 모두 삭제하며 디렉터리가 이미 없어도 성공합니다. 앱은 메모의 DB 영구 삭제에 성공한 뒤 이 함수로 첨부 정리를 시도합니다. 정리에 실패하면 경고만 기록하고 DB 삭제 결과를 유지합니다.

### 연결과 마이그레이션

연결 시 아래 PRAGMA를 적용합니다. 파일 DB가 WAL 모드로 전환되지 않으면 열기를 거부합니다.

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
```

[migrations.rs](../crates/storage/src/migrations.rs)는 하나의 `IMMEDIATE` 트랜잭션에서 `PRAGMA user_version`을 확인하고 필요한 스키마를 적용합니다. 현재 버전은 `CURRENT_SCHEMA_VERSION = 3`입니다.

- 버전 `0`이면 V1부터, `1`이면 V2부터, `2`이면 V3만 적용한 뒤 버전을 `3`으로 기록합니다.
- V2에서 V3으로 올릴 때는 프리셋 테이블과 색인만 추가합니다. 기존 메모와 색상 키, 앱 설정, FTS5 색인과 트리거를 그대로 보존합니다.
- 버전 `3`이면 변경을 건너뜁니다. 그 밖의 버전은 데이터를 변경하지 않고 `StorageError::UnsupportedSchemaVersion`을 반환합니다.

#### V1 메모와 검색 색인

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
```

#### V2 앱 설정

```sql
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
```

[SqliteNoteRepository](../crates/storage/src/sqlite.rs)는 [SettingsRepository](../crates/storage/src/repository.rs) 트레이트를 구현합니다. `load_settings`는 두 키를 한 번에 조회하고 누락되거나 유효하지 않은 값은 항목별 기본값으로 대체합니다. `save_settings`는 두 항목을 한 트랜잭션으로 저장합니다.

| 키 | 저장 규칙 |
| --- | --- |
| `font.body_family` | 앞뒤 공백을 제거한 글꼴 이름을 저장합니다. 시스템 기본을 선택하거나 이름이 비어 있거나 제어 문자를 포함하거나 128자를 초과하면 해당 키를 삭제합니다. |
| `font.body_size` | `BodyFontSize::as_str()`이 반환하는 크기 식별자를 문자열로 저장합니다. |

#### V3 사용자 지정 색상 프리셋

```sql
CREATE TABLE IF NOT EXISTS color_presets (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    background_rgb INTEGER NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_color_presets_order
    ON color_presets (sort_order ASC, created_at ASC);
```

`SqliteNoteRepository`는 [ColorPresetRepository](../crates/storage/src/repository.rs)를 구현합니다. `list_color_presets`는 `sort_order`, `created_at`, `id` 순으로 오름차순 정렬합니다. `upsert_color_preset`은 이름과 배경색을 검증한 뒤 ID를 기준으로 프리셋을 추가하거나 교체합니다.

`delete_color_preset`은 하나의 `IMMEDIATE` 트랜잭션에서 해당 프리셋을 참조하는 모든 메모의 `notes.color`를 `custom:<uuid>`에서 `yellow`로 바꾼 뒤 프리셋 행을 삭제합니다. 휴지통의 메모도 포함하며 메모의 수정 시각은 유지합니다. 프리셋 행을 삭제하면 `true`를 반환합니다. 행이 이미 없어도 남은 참조를 기본색으로 복원하고 `false`를 반환합니다. 작업이 실패하면 두 변경을 함께 롤백합니다.

### 검색과 색인

`migrations.rs`의 `notes_ai`와 `notes_ad`는 삽입·삭제 시 외부 콘텐츠 색인을 동기화합니다. `notes_au`는 `body` 또는 `rowid`가 바뀔 때만 기존 항목을 지우고 다시 색인합니다.

`sqlite/search.rs`는 검색어의 앞뒤 공백을 제거하고 Rust의 `to_lowercase()`로 소문자로 변환합니다. 빈 검색어는 본문을 제한하지 않습니다.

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

<a name="markdown-내보내기"></a>

### 마크다운 내보내기

`export.rs`의 `export_notes_to_dir`는 활성 메모별로 임시 파일을 완성한 뒤 하드 링크로 최종 경로에 원자적으로 게시합니다. 하드 링크가 `ErrorKind::Unsupported`로 실패하면 최종 파일을 새로 만들어 직접 쓰므로 **쓰는 도중 일부 내용이 보일 수 있습니다**. 이름이 겹치면 접미사를 붙여 기존 파일을 보존합니다. 첫 오류에서 중단하며 이미 내보낸 파일은 유지합니다.

## 5. 아키텍처 결정 기록 (ADR)

의존성 버전 정본은 루트 [Cargo.toml](../Cargo.toml)의 `[workspace.dependencies]`이며, 도구 버전 정본은 [mise.toml](../mise.toml)입니다.

| 결정 | 선택 | 대안 | 채택 근거 |
| --- | --- | --- | --- |
| **UI 스택** | `gpui-kit` | 순수 `gpui` | `gpui-kit`은 호환되는 버전의 `gpui`와 함께 한글 IME를 지원하는 여러 줄 편집기(`TextareaState`), 마크다운 렌더러(`TextView::markdown`), 체크리스트 토글 이벤트(`TaskToggleEvent`), 팝오버를 제공합니다. |
| **데이터 저장** | SQLite 단일 DB (`rusqlite` `bundled`, WAL + FTS5) | `.md` 파일 + 인덱스 하이브리드 | 파일명을 지정하지 않아도 본문, 창 좌표, 색상, 열림 상태를 자동 저장합니다. SQLite로 크래시 복구와 한글 검색을 지원하고 `.md` 파일은 내보내기에 사용합니다. |
| **워크스페이스** | 4개 크레이트 (`domain`/`storage`/`platform`/`app`) | 단일 바이너리 / 2개 크레이트 | GPUI를 빌드하지 않고 도메인과 저장소를 테스트할 수 있습니다. `unsafe`는 `platform`의 Win32 FFI 경계에서만 허용합니다. |
| **macOS 개발 빌드** | `gpui-kit`의 `gpui-pre` 피처가 활성화하는 `runtime_shaders` | 전체 Xcode 필수 요구 | macOS에서 Command Line Tools만으로 `cargo build`와 `mise run dev`를 실행할 수 있습니다. `xcrun metal`이나 별도의 직접 의존성이 필요하지 않습니다. |
| **도구·품질 게이트** | 순수 Rust + `mise` (`nextest`, `deny`, `typos`, `taplo`, `lefthook`) | Node 기반 Husky/commitlint 혼합 | 로컬과 CI는 `mise.toml`에 정의한 포맷·철자·린트·공급망 검사 작업을 공유합니다. 로컬 Git 훅은 Node.js 없이 Conventional Commits 형식을 검사합니다. |

## 6. 알려진 제약 및 후속 과제

- 메모 목록에서 휴지통으로 이동한 직후 **실행 취소**를 지원합니다. 휴지통 목록 및 휴지통 메모의 수동 영구 삭제 UI, `.md` 내보내기 UI는 후속 과제입니다.
- **Windows 실기 검증**: CI와 별도로 Windows에서 `HWND_TOPMOST`, `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, `EnumDisplayMonitors`, Named Mutex 동작을 검증합니다. UI 검증은 [PR 템플릿의 Windows 실기 확인 항목](../.github/pull_request_template.md#windows-실기-확인)을 따릅니다.
- **Windows 배포** 정책에 따라 공개 저장소에 `v*` 태그를 푸시하면 [릴리스 워크플로](../.github/workflows/release.yml)가 [앱 아이콘](../packaging/icons/app.ico)을 내장한 실행 파일과 [라이선스 및 제3자 고지](../README.md#라이선스)를 포터블 ZIP에 포함합니다. GitHub Artifact Attestations로 ZIP의 빌드 출처 증명을 생성하고 GitHub Release에 ZIP과 `SHA256SUMS.txt`를 게시합니다. 후속 과제는 [설치형 인스톨러(`.msi` 또는 NSIS `.exe`)](../packaging/README.md#3-설치형-인스톨러-msi--nsis-exe-후속-단계-확장-지점)와 [공개 배포용 코드 서명](../packaging/README.md#windows-코드-서명-및-smartscreen-정책)입니다.
