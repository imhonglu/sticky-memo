# Rust · GPUI 개발 컨벤션 가이드

Rust를 처음 접하는 개발자(특히 TypeScript/JavaScript 경험자)가 `sticky-memo` 저장소의 규칙과 관용구를 빠르게 이해하고 일관되게 코드를 작성하기 위한 가이드입니다.
에이전트가 Rust 구현·리팩터링 시 따라야 할 실행 규약 정본은 [`.agents/skills/rust/SKILL.md`](../.agents/skills/rust/SKILL.md)이며, 본 문서는 공식 [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)와 [Microsoft Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/)의 핵심을 저장소 맥락으로 풀어 설명합니다.

## 1. TypeScript에서 Rust로 넘어올 때 핵심 대응표

| 개념 | TypeScript | Rust (`sticky-memo` 규칙) |
| --- | --- | --- |
| null / undefined | `T \| null \| undefined` | `Option<T>` (`Some(v)` / `None`) |
| 예외 처리 | `try { ... } catch (e)` | `Result<T, E>` + `?` 연산자 전파 |
| 라이브러리 오류 타입 | 커스텀 `Error` 서브클래스 | `thiserror::Error` 열거형 (`domain`, `storage`, `platform`) |
| 앱 최상위 오류 | 최상위 `catch` | `anyhow::Result` (`app` 바이너리 경계) |
| 인터페이스 / 다형성 | `interface NoteRepo` | `trait NoteRepository` |
| 불변 기본값 | `const` / `readonly` | 기본 불변 `let x`, 가변만 `let mut x` |
| 런타임 예외 유발 금지 | 비안전 단언 `!` 지양 | 프로덕션 코드 `unwrap()`·`expect()`·`panic!()` 금지(Clippy `deny`) |
| API 문서 주석 | TSDoc (`/** ... */`) | `rustdoc` (`///`·`//!`·`# Examples` doctest) |
| 패키지 / 모노레포 | `pnpm` workspace | Cargo workspace (`crates/*`, `resolver = "3"`) |

## 2. 크레이트 경계와 의존 방향

워크스페이스의 **4개 크레이트**는 단방향 의존 관계를 유지합니다.

```text
sticky-memo-app (GPUI 멀티 창 UI, 바이너리)
  ├── sticky-memo-storage (SQLite WAL + FTS5)
  │     └── sticky-memo-domain
  ├── sticky-memo-platform (Win32 FFI, 트레이, 단축키, macOS 개발 어댑터)
  │     └── sticky-memo-domain
  └── sticky-memo-domain (순수 모델, 마크다운, 창 좌표 규칙 — app 직접 의존)
```

- `domain`은 OS, 파일시스템, DB, GPUI에 의존하지 않습니다. `domain/src/note.rs`의 `Note`처럼 불변식을 먼저 정의합니다. `can_edit`와 `can_soft_delete`는 활성 메모에, `can_restore`는 휴지통의 메모에만 참입니다. 창의 열림 여부는 이 조건에 영향을 주지 않습니다.
- `storage`는 `NoteRepository` 계약을 구현합니다. 메모를 읽은 뒤 상태가 바뀔 수 있으므로 `storage/src/sqlite.rs`에서 쓰기 문의 `WHERE`에 삭제 상태 조건을 넣어 원자적으로 강제합니다. ID만으로 영구 삭제하는 `purge`는 예외입니다.
- `platform`은 자동 실행 계약(`AutoStart`)을 `autostart.rs`에 정의하고 Windows용 FFI를 `autostart/win32.rs`에 둡니다. 창 제어는 `window.rs`에서, 모니터 조회는 `window/monitors.rs`에서 처리합니다. 단일 인스턴스·트레이·전역 단축키는 각각 `instance.rs`, `tray.rs`, `hotkey.rs`의 구조체로 감쌉니다. Windows 전용 코드는 `#[cfg(target_os = "windows")]`로 격리하고 macOS 개발용 구현을 함께 유지합니다.
- `app`은 GPUI 창과 공유 상태를 조율합니다. 색상 식별자는 `domain`에 두고 팔레트·다크 판정·한국어 라벨은 `app/src/theme` 모듈에 둡니다. SQL이나 Win32 FFI를 직접 작성하지 않습니다.

> **왜 크레이트를 나누는가?**
> `gpui-kit`은 그래픽·UI 의존성이 커서 첫 컴파일과 재링크 비용이 큽니다. `domain`, `storage`, `platform`을 분리하면 업무 로직과 SQLite 검색 테스트(`cargo nextest run -p sticky-memo-domain -p sticky-memo-storage`)가 GPUI를 다시 빌드하지 않고 수 초 안에 끝납니다.

## 3. 오류 처리와 `unsafe` 규칙

### 오류 처리

- **라이브러리 크레이트(`domain`, `storage`, `platform`)**: 호출자가 분기할 수 있는 도메인별 `Error` 열거형을 `thiserror`로 정의합니다.
- **앱 크레이트(`app`)**: 부팅·조립 경계에서 `anyhow::Result`로 문맥(`.context(...)`)을 붙여 수집하고 `tracing::error!`로 기록합니다.
- **금지 항목**: 프로덕션 코드에서 `.unwrap()`, `.expect()`, `panic!()`, `dbg!()`는 워크스페이스 Clippy 규칙(`deny`)으로 차단합니다. 표준 출력용 `println!()`도 쓰지 않고 `tracing`으로 기록합니다.
  - 예외: 테스트 코드(`#[cfg(test)]`)는 `clippy.toml`에서 `expect`/`unwrap`/`panic`을 허용합니다.
  - 예외: Cargo 빌드 스크립트(`crates/app/build.rs`)는 Cargo와 통신하기 위한 출력을 사용할 수 있습니다.

### `unsafe` 경계

- `domain`, `storage`, `app`은 크레이트 루트에 `#![forbid(unsafe_code)]`를 선언해 어떤 `unsafe`도 원천 차단합니다.
- `platform`만 워크스페이스 `unsafe_code = "deny"` 아래에서 Win32 FFI 호출 지점에 한해 `#[expect(unsafe_code, reason = "...")]`와 `// SAFETY: ...` 주석을 필수 기재해 제한적으로 허용합니다.

## 4. Lint·예외 표기 규칙 (Rust 2024)

- 루트 `Cargo.toml`의 `[workspace.lints]`를 모든 멤버 크레이트가 `[lints] workspace = true`로 상속합니다.
- 경고를 숨겨야 하는 정당한 사유가 있을 때는 `#[allow(...)]` 대신 **`#[expect(..., reason = "구체적 이유")]`**를 사용합니다. 원인이 사라져 더 이상 경고가 발생하지 않으면 컴파일러가 불필요한 `#[expect]`를 알려 주어 죽은 예외가 쌓이지 않습니다.

## 5. 파일·모듈·네이밍·문서 주석 일관성 규칙

- **크레이트 디렉터리**: `crates/domain` (패키지명 `sticky-memo-domain`, Rust import `sticky_memo_domain`)
- **Rust 파일·모듈명**: 언어 표준에 따라 `snake_case`를 사용합니다 (`app_state.rs`, `hub_view.rs`).
- **문서·설정 디렉터리**: 저장소 일반 관례에 따라 `kebab-case`를 사용합니다.
- **문서 파일명**: 일반 문서는 `kebab-case`를 사용하고, 관례적 정본 파일(`README.md`, `AGENTS.md`, `SKILL.md`)만 대문자 이름을 유지합니다.
- **모듈 선언 방식**: Rust 2018/2024 현대 스타일인 `<name>.rs` + `<name>/<역할>.rs` 구조를 우선하며 불필요한 `mod.rs` 중첩을 피합니다.
  - 변경 이유가 다른 독립 책임이 2개 이상 섞여 탐색·테스트가 어려워지면(경험적으로 프로덕션 코드 200~250줄 이상 참고) 타입 정의와 공개 API는 `<name>.rs`에 두고 역할별 구현은 `<name>/<역할>.rs`로 분리합니다. 짧은 단일 흐름은 과도하게 나누지 않습니다([모듈 세분화 참고](../.agents/skills/rust/references/module-layout.md)).
- **내장 API 우선·가짜 래퍼 및 잔재 지양**: 표준 라이브러리와 이미 도입된 크레이트의 내장 API를 우선하고, 불변식·오류 변환·캡슐화·FFI 격리 없이 호출만 전달하는 단순 래퍼를 만들지 않습니다. 리팩터링 후에는 이전 모듈 경로, 중복 상수·문구, 문자열 기반 상태 판별 잔재를 함께 정리합니다.
- **타입·함수 공개 범위**: 외부 크레이트에 노출할 계약만 `pub`으로 두고, 크레이트 내부 공유는 `pub(crate)`, 부모 모듈과 그 하위 모듈 공유는 `pub(super)`로 제한합니다. 현재 모듈과 하위 모듈 전용 도우미는 비공개(기본)로 유지합니다.
- **공개 타입 기본 트레이트 (`C-DEBUG`, `C-COMMON-TRAITS`)**: 모든 공개 타입은 `Debug`를 구현합니다(외부 핸들 등으로 파생이 불가능하면 수동 `fmt::Debug` 구현). 값 모델은 `Clone`, `PartialEq`, `Eq`, `Default` 등을 선제 구현합니다.
- **변환·게터 명명 (`C-CONV`, `C-GETTER`)**: 무비용 대여는 `as_*`, 할당 변환은 `to_*`, 소유권 이동은 `into_*`를 쓰며, 일반 속성 게터에는 `get_` 접두어를 붙이지 않습니다.
- **`use` 정렬과 메서드 공백**: `use` 블록은 `std` → 외부 크레이트 → 워크스페이스 크레이트 → `crate::`/`super::` 순으로 그룹화하고, `impl` 블록 내 메서드 선언 사이에는 빈 줄 1줄을 유지합니다.
- **`rustdoc`과 주석 문체**: 저장소의 주석과 문서 본문은 `~합니다.` 합쇼체로 통일합니다. 라이브러리 크레이트(`domain`, `storage`, `platform`)는 `#![warn(missing_docs)]`를 선언하고, `mise run doc`·`mise run doctest`로 깨진 링크와 문서 예제를 검증합니다.
- **테스트 임시 자원 정리**: 파일·디렉터리를 생성하는 테스트는 실패 시에도 잔여물이 남지 않도록 `Drop` 가드(RAII)로 자동 정리합니다.
  - 비-Windows 환경의 `crates/platform/src/instance.rs` 테스트는 가드를 해제해도 잠금 파일을 남깁니다. 파일을 지우면 기존 파일을 연 프로세스와 같은 경로에 새 파일을 만든 프로세스가 서로 다른 파일을 잠가 중복 실행을 막지 못할 수 있습니다.

### TSDoc과 `rustdoc` 문서화 가이드

TSDoc의 `/** ... */`에 해당하는 `rustdoc` 주석은 설명할 대상에 따라 구분합니다.

- 크레이트 루트(`src/lib.rs`)와 주요 모듈 상단에는 `//!`로 역할을 요약합니다.
- 공개 타입·트레이트·함수·메서드·구조체 필드·열거형 변형의 선언 바로 위에는 `///`로 목적을 한 문장으로 요약합니다. 관련 타입이나 오류는 ``[`Type`]`` 형식의 intra-doc 링크로 연결합니다.

요약과 상세 설명 뒤에는 해당하는 표준 절을 다음 순서로 작성합니다.

- `# Examples`에는 대표 사용법과 기대 결과를 실행 가능한 예제(doctest)로 작성합니다.
- `# Errors`에는 `Result`를 반환하는 함수가 어떤 조건에서 각 `Err` 변형을 반환하는지 설명합니다.
- `# Panics`에는 패닉이 발생하는 조건을 명시합니다.
- `# Safety`에는 `unsafe fn`을 호출하는 쪽에서 보장해야 할 조건을 명시합니다.

`cargo nextest`는 doctest를 실행하지 않으므로 `# Examples`를 추가하거나 수정하면 `mise run doctest`(`cargo test --locked --workspace --doc`)로 예제를 검증합니다(`mise run check`에 포함).
세부 문법과 문서 린트 구성은 [`rustdoc` 참고](../.agents/skills/rust/references/rustdoc.md)에서 확인합니다.

### UI·문서 통일 용어

[디자인 시스템](design.md)의 화면 명세와 UI 문구에도 아래 용어를 사용합니다.

| 용어 | 의미 | 지양 표현 |
| --- | --- | --- |
| 허브 창 / 메모 목록 | 코드·설계에서는 허브 창(`NoteHubView`), 화면에서는 `메모 목록`, 트레이 메뉴에서는 `메모 목록 열기` | 허브, 메인 창, `NoteHub` |
| 스티키 창 | 메모 하나를 띄우는 플로팅 창(`StickyNoteView`) | `StickyNote` |
| 새 메모 | 메모 생성 동작·메뉴 이름 | 메모 추가, 새 노트 |
| 상단 고정 | 스티키 창을 다른 창 위에 유지하는 기능(필터 탭은 공간 제약으로 `고정`으로 표기) | 항상 위, 창 고정, 핀 고정 |
| 시작 시 자동 실행 | Windows 시작 시 앱을 자동으로 실행하는 설정 | 로그인 시 자동 실행, 자동 시작, 시작 프로그램 등록 |
| 자동 저장 | 디바운스 기반 본문·좌표 저장 | 자동저장, 실시간 저장 |
| 상태바 | 스티키 창 하단의 진행률·오류 표시 영역 | 상태 표시줄 |
| 마크다운 | 메모 본문 편집·미리보기와 내보내기에 사용하는 문법 | Markdown, 마크 다운 |

## 6. GPUI(`gpui-kit`) 상태 관리 멘탈 모델

React/TypeScript 경험자 기준으로 GPUI 핵심 개념을 대응하면 다음과 같습니다.

| GPUI 개념 | 역할 | 주의할 점 |
| --- | --- | --- |
| `Entity<T>` | GPUI가 소유하는 상태 핸들 (React Context + Store 참조와 유사) | `entity.read(cx)`로 읽고 `entity.update(cx, \|state, cx\| { ... cx.notify(); })`로 갱신 |
| `cx.notify()` | 해당 엔티티와 이를 구독(`cx.observe`)하는 뷰의 재렌더 예약 | 상태 변경 후 호출하지 않으면 화면이 갱신되지 않음 |
| `cx.observe(&store, ...)` | 다른 엔티티 변경 구독 (여러 스티키 창 간 실시간 동기화의 핵심) | `Vec<Subscription>` 필드에 보관해야 드롭되지 않음 |
| `InputState` + `Input` | 허브 창 검색어 입력 상태(엔티티)와 렌더 요소 | 뷰 필드에 `Entity<InputState>`로 유지해 커서·IME 조합 상태 보존 |
| `TextareaState` + `base::Textarea` | 스티키 창 멀티라인 본문 편집 상태(엔티티)와 렌더 요소 | 뷰 필드에 `Entity<TextareaState>`로 유지하고 변경 이벤트로 자동 저장 예약 |
| `Root` | 팝오버·모달·알림 오버레이를 담당하는 최상위 창 래퍼 | `gpui_kit::open_window`가 자동으로 감싸 줌 |

### Windows IME(한글 입력) 주의사항

- `InputState`와 `TextareaState`는 `EntityInputHandler`를 통해 OS IME 조합(`marked_range`)과 UTF-16 오프셋 변환을 처리합니다.
- 전역 단축키나 창 키바인딩을 추가할 때 일반 문자 입력 키가 텍스트 에디터 포커스 중에 가로채이지 않도록 항상 `Ctrl`/`Alt`/`Super` 조합 키를 사용합니다.

## 7. 테스트 전략

현재 저장소의 단위·통합 테스트는 각 `.rs` 파일 하단의 인라인 `#[cfg(test)] mod tests`를 기본으로 두며, 외부 소비자 관점의 통합 테스트가 필요할 때만 `tests/`를 추가합니다.

| 계층 | 위치 | 검증 도구 | 목적 |
| --- | --- | --- | --- |
| 도메인 단위 테스트 | `crates/domain/src/**/*.rs` | `cargo nextest run` | 메모 상태 전이 조건, 체크리스트 파싱/토글, 다중 모니터 좌표 클램핑 |
| 저장소 테스트 | `crates/storage/src/{sqlite,sqlite/row,migrations,paths,export,recovery}.rs` | `cargo nextest run` | 인메모리/임시 파일 SQLite 마이그레이션, WAL, 상태별 쓰기 조건, 한글·Unicode·NUL 검색, 경로 해석, `.md` 내보내기, 미저장 변경 복구 |
| 플랫폼 계약 테스트 | `crates/platform/src/**/*.rs` | `cargo nextest run` | 단일 인스턴스, 브리지 이벤트, 아이콘, 단축키 파싱, 자동 실행 명령 조합, 모니터 폴백 |
| Win32 실통합 테스트 3건 | [`crates/platform/src/window.rs`](../crates/platform/src/window.rs), [`window/monitors.rs`](../crates/platform/src/window/monitors.rs) | Windows CI의 `cargo nextest run` | 상단 고정 설정·해제 후 `WS_EX_TOPMOST`, 폐기된 창 핸들의 오류 처리, 모니터 작업 영역 |
| 앱 상태 테스트 | `crates/app/src/app_state.rs`, `app_state/*.rs` | `cargo nextest run` | 다중 모니터 창 복원, 저장·복구 흐름 |
| GPUI 헤드리스 UI 통합 테스트 15건 | [`crates/app/src/ui_tests/`](../crates/app/src/ui_tests/) | `cargo nextest run` | 편집·자동 저장, 한글 조합 중 입력 보호, 이미지 첨부, 삭제·복원, 설정 변경 |
| 화면 스타일 테스트 | `crates/app/src/theme/*.rs` | `cargo nextest run` | WCAG 색상 대비, 팔레트, 마크다운 스타일 |
| 편집·저장 상태 테스트 | `crates/app/src/sticky_view/save.rs` | `cargo nextest run` | 본문·좌표 저장 실패와 재시도, 닫기 및 미리보기 전환 조건 |
| 빌드·스모크 | 로컬 macOS `mise run dev` + CI `windows-latest`, `macos-latest` | `mise run check` | GPUI 컴파일, 린트, 라이선스, 양쪽 OS 타깃 회귀 검증 |
| Windows 실앱 스모크 | [`.github/workflows/windows-smoke.yml`](../.github/workflows/windows-smoke.yml) | `windows-latest`의 [`scripts/windows-smoke.ps1`](../scripts/windows-smoke.ps1) | 포터블 앱 기동·표시 창, SQLite WAL·환영 메모·필수 테이블, Light/Dark 스크린샷, 클립보드 이미지 붙여넣기 시도 |

헤드리스 UI 통합 테스트는 GPUI `TestAppContext`로 스티키 창을 조작하고 별도 SQLite 연결로 저장 결과를 확인합니다. Windows CI에서는 Win32 실통합 테스트가 실제 창 핸들과 모니터 작업 영역을 사용합니다.

Windows App Smoke는 `crates/**`, 루트 `Cargo.toml`·`Cargo.lock` 또는 스모크 워크플로·스크립트를 변경하는 PR에서 실행합니다. 필수 CI와 분리하며 수동으로도 실행할 수 있습니다. 앱이 검증 중 종료되거나 DB 검증에 실패하면 해당 실행은 실패합니다. Light와 Dark 모드에서 각각 검정 이외의 픽셀이 있는 PNG를 1개 이상 저장해야 합니다.

클립보드 붙여넣기는 새 첨부 파일이 생성되면 `verified`, 확인할 수 없으면 `skipped_non_interactive`와 사유를 `smoke-summary.json`에 기록합니다. 아티팩트 검토와 Windows 실기 확인은 [릴리스 체크리스트](../packaging/README.md#4-windows-릴리스-전-필수-체크리스트)를 따릅니다.

## 8. 일상 개발 명령

모든 명령은 저장소 루트에서 실행합니다. 도구 버전과 태스크 정의 정본은 [mise.toml](../mise.toml)입니다.

```sh
mise run fix    # TOML·Rust 포맷 + Clippy 자동 수정
mise run check  # taplo → rustfmt → typos → clippy --locked → cargo doc --locked → cargo test --locked --doc → cargo-deny → cargo-nextest --locked
mise run test   # 단위·통합 테스트만 빠르게 실행(doctest 제외)
mise run dev    # GPUI 데스크톱 앱 실행
```
