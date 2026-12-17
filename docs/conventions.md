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

- `domain`은 OS, 파일시스템, DB, GPUI에 의존하지 않습니다. `crates/domain/src/note.rs`의 `Note`처럼 불변식을 먼저 정의합니다. `can_edit`와 `can_soft_delete`는 활성 메모에, `can_restore`는 휴지통의 메모에만 참입니다. 창의 열림 여부는 이 조건에 영향을 주지 않습니다. 색상 식별자와 사용자 지정 색상 프리셋의 24비트 sRGB 원본 값, 본문 크기 열거형 `BodyFontSize`도 `domain`에 둡니다.
- `storage`는 `NoteRepository` 계약을 구현합니다. 메모를 읽은 뒤 상태가 바뀔 수 있으므로 `crates/storage/src/sqlite.rs`에서 쓰기 문의 `WHERE`에 삭제 상태 조건을 넣어 원자적으로 강제합니다. ID만으로 영구 삭제하는 `purge`는 예외입니다.
- `platform`은 `시작 시 자동 실행` 계약(`AutoStart`)을 `autostart.rs`에 정의하고 Windows용 FFI를 `autostart/win32.rs`에 둡니다. 창 제어는 `window.rs`에서, 모니터 조회는 `window/monitors.rs`에서 처리합니다. 단일 인스턴스·트레이·전역 단축키는 각각 `instance.rs`, `tray.rs`, `hotkey.rs`의 구조체로 감쌉니다. Windows 전용 코드는 `#[cfg(target_os = "windows")]`로 격리하고 macOS 개발용 구현을 함께 유지합니다.
- `app`은 GPUI 창과 공유 상태를 조율합니다. 화면 팔레트·다크 판정·한국어 라벨은 `crates/app/src/theme.rs`와 `crates/app/src/theme/`에 둡니다. SQL이나 Win32 FFI를 직접 작성하지 않습니다.

> **왜 크레이트를 나누는가?**
> `gpui-kit`은 그래픽·UI 의존성이 커서 첫 컴파일과 재링크 비용이 큽니다. `domain`, `storage`, `platform`을 분리하면 업무 로직과 SQLite 검색 테스트(`cargo nextest run -p sticky-memo-domain -p sticky-memo-storage`)가 GPUI를 다시 빌드하지 않고 수 초 안에 끝납니다.

## 3. 오류 처리와 `unsafe` 규칙

### 오류 처리

라이브러리는 호출자가 오류별로 대응할 수 있도록 `thiserror` 열거형을 사용합니다. 앱 진입점에서는 `anyhow::Result`에 `.context(...)`로 실패한 작업을 덧붙입니다. 세부 규칙은 [Rust 스킬의 오류 처리·안전·린트](../.agents/skills/rust/SKILL.md#오류-처리안전린트)를 따릅니다.

테스트에서는 `clippy.toml`이 `expect`·`unwrap`·`panic`을 허용합니다. `crates/app/build.rs`는 Cargo 지시문을 표준 출력으로 전달할 수 있습니다.

### `unsafe` 경계

`unsafe`는 `platform`의 Win32 FFI 호출 지점에서만 허용합니다. 창 제어 코드는 `crates/platform/src/window.rs`에서 확인합니다.

## 4. Lint·예외 표기 규칙 (Rust 2024)

모든 크레이트가 루트 `Cargo.toml`의 `[workspace.lints]`를 상속합니다. 예외에 `#[expect(..., reason = "구체적 이유")]`를 쓰면 원래 경고가 사라졌을 때 컴파일러가 불필요한 예외를 알려 줍니다.

## 5. 파일·모듈·네이밍·문서 주석 일관성 규칙

`crates/domain`의 Cargo 패키지명은 `sticky-memo-domain`이며 Rust 코드에서는 `sticky_memo_domain`으로 가져옵니다. `crates/app/src/theme.rs`와 `theme/fonts.rs`는 모듈과 역할별 구현을 나눈 예입니다. 명명과 가시성은 [Rust 스킬](../.agents/skills/rust/SKILL.md)을 따릅니다.

문서·설정 디렉터리와 일반 문서 파일명에는 `kebab-case`를 사용합니다. `README.md`·`AGENTS.md`·`SKILL.md`는 대문자를 유지합니다. 주석과 문서 본문은 `~합니다.` 합쇼체로 통일합니다.

테스트 임시 자원은 `Drop` 가드로 정리합니다. 다만 비-Windows 환경의 `crates/platform/src/instance.rs` 테스트는 잠금 해제 후 파일을 남깁니다. 파일을 지우면 두 프로세스가 같은 경로에서 서로 다른 파일을 잠가 중복 실행을 허용할 수 있습니다.

### TSDoc과 `rustdoc` 문서화 가이드

TSDoc의 `/** ... */`에 해당하는 주석으로 모듈 설명에는 `//!`, 개별 선언에는 `///`를 사용합니다. [문서 주석과 예제 작성 규칙](../.agents/skills/rust/SKILL.md#rustdoc과-doctest)을 따릅니다. `cargo nextest`는 문서 예제를 실행하지 않으므로 `mise run doctest`로 검증합니다.

### UI·문서 통일 용어

[디자인 시스템](design.md)의 화면 명세와 UI 문구에도 아래 용어를 사용합니다.

| 용어 | 의미 | 지양 표현 |
| --- | --- | --- |
| 허브 창 / 메모 목록 | 코드·설계에서는 허브 창(`NoteHubView`), 화면에서는 `메모 목록`, 트레이 메뉴에서는 `메모 목록 열기` | 허브, 메인 창, `NoteHub` |
| 스티키 창 | 메모 하나를 띄우는 플로팅 창(`StickyNoteView`) | `StickyNote` |
| 새 메모 | 메모 생성 동작·메뉴 이름 | 메모 추가, 새 노트 |
| 상단 고정 | 스티키 창을 다른 창 위에 유지하는 기능(필터 탭은 공간 제약으로 `고정`으로 표기) | 항상 위, 창 고정, 핀 고정 |
| 시작 시 자동 실행 | Windows 시작 시 앱을 자동으로 실행하는 설정 | 자동 실행, 로그인 시 자동 실행, 자동 시작, 시작 프로그램 등록 |
| 자동 저장 | 디바운스 기반 본문·좌표 저장 | 자동저장, 실시간 저장 |
| 상태바 | 스티키 창 하단의 진행률·오류 표시 영역 | 상태 표시줄 |
| 마크다운 | 메모 본문 편집·블록 표시와 내보내기에 사용하는 문법 | Markdown, 마크 다운 |
| 위지윅 | 활성 블록을 편집하고 나머지 블록에 서식을 적용해 표시하는 모드 | 편집 모드를 뜻하는 미리보기 |
| 원문 | 마크다운 기호를 포함한 본문 전체를 편집하는 모드 | 소스 모드 |
| 서식 바 | 스티키 창 하단의 인라인 서식·글꼴·크기·원문 전환 영역 | 서식 툴바 |
| 사용자 지정 색상 프리셋 | 여러 메모에서 재사용할 수 있도록 이름과 배경색을 저장한 항목 | 커스텀 색상 |

## 6. GPUI(`gpui-kit`) 상태 관리 멘탈 모델

React/TypeScript 경험자 기준으로 GPUI 핵심 개념을 대응하면 다음과 같습니다.

| GPUI 개념 | 역할 | 주의할 점 |
| --- | --- | --- |
| `Entity<T>` | GPUI가 소유하는 상태를 참조합니다. | `entity.read(cx)`로 읽고 `entity.update(cx, \|state, cx\| { ... cx.notify(); })`로 갱신합니다. |
| `cx.notify()` | 엔티티와 구독 뷰의 재렌더링을 예약합니다. | 화면에 반영할 상태를 변경한 뒤 호출합니다. |
| `cx.observe(&store, ...)` | 공유 상태의 변경을 구독해 여러 스티키 창을 동기화합니다. | 구독을 유지하려면 반환값을 `Vec<Subscription>` 필드에 보관합니다. |
| `InputState` + `Input` | 허브 창 검색어 입력을 처리합니다. | 커서와 IME 조합 상태를 보존하도록 뷰에 `Entity<InputState>`를 유지합니다. |
| `TextareaState` + `base::Textarea` | 스티키 창의 여러 줄 본문 편집을 처리합니다. | 원문 편집기(`editor`)와 위지윅 활성 블록 입력기(`block_input`)에 각각 `Entity<TextareaState>`를 유지하고 변경 이벤트로 자동 저장을 예약합니다. |
| `Root` | 창 최상위에서 팝오버·모달·알림 오버레이를 관리합니다. | `gpui_kit::open_window`가 창 콘텐츠를 `Root`로 자동으로 감쌉니다. |

### Windows IME(한글 입력) 주의사항

- `InputState`와 `TextareaState`는 `EntityInputHandler`를 통해 OS IME 조합(`marked_range`)과 UTF-16 오프셋 변환을 처리합니다.
- 전역 단축키나 창 키바인딩을 추가할 때 일반 문자 입력 키가 텍스트 에디터 포커스 중에 가로채이지 않도록 항상 `Ctrl`/`Alt`/`Super` 조합 키를 사용합니다.

## 7. 테스트 전략

현재 저장소의 단위·통합 테스트는 각 `.rs` 파일 하단의 인라인 `#[cfg(test)] mod tests`를 기본으로 두며, 외부 소비자 관점의 통합 테스트가 필요할 때만 `tests/`를 추가합니다.

| 계층 | 위치 | 검증 도구 | 목적 |
| --- | --- | --- | --- |
| 도메인 단위 테스트 | `crates/domain/src/**/*.rs` | `cargo nextest run` | 메모 상태 전이 조건, 마크다운 블록 편집·인라인 서식 전환, 체크리스트 파싱/토글, 다중 모니터 좌표 클램핑 |
| 저장소 테스트 | `crates/storage/src/{sqlite,sqlite/row,migrations,paths,export,recovery,attachments}.rs` | `cargo nextest run` | 인메모리/임시 파일 SQLite 마이그레이션, WAL, 상태별 쓰기 조건, 한글·Unicode·NUL 검색, 경로 해석, `.md` 내보내기, 미저장 변경 복구, 첨부 이미지 저장·경로 검증·삭제 |
| 플랫폼 계약 테스트 | `crates/platform/src/**/*.rs` | `cargo nextest run` | 단일 인스턴스, 브리지 이벤트, 아이콘, 단축키 파싱, `시작 시 자동 실행` 명령 조합, 모니터 폴백 |
| Win32 실통합 테스트 3건 | [`crates/platform/src/window.rs`](../crates/platform/src/window.rs), [`window/monitors.rs`](../crates/platform/src/window/monitors.rs) | Windows CI의 `cargo nextest run` | 상단 고정 설정·해제 후 `WS_EX_TOPMOST`, 폐기된 창 핸들의 오류 처리, 모니터 작업 영역 |
| 앱 상태 테스트 | `crates/app/src/app_state.rs`, `app_state/*.rs` | `cargo nextest run` | 다중 모니터 창 복원, 저장·복구 흐름 |
| GPUI 헤드리스 UI 통합 테스트 15건 | [`crates/app/src/ui_tests/`](../crates/app/src/ui_tests/) | `cargo nextest run` | 편집·자동 저장, 한글 조합 중 입력 보호, 이미지 첨부, 삭제·복원, 설정 변경 |
| 화면 스타일 테스트 | `crates/app/src/theme.rs`, `crates/app/src/theme/*.rs` | `cargo nextest run` | WCAG 색상 대비, 팔레트, 마크다운 스타일 |
| 편집·저장 상태 테스트 | `crates/app/src/sticky_view/save.rs` | `cargo nextest run` | 본문·좌표 저장 실패와 재시도, 닫기 및 위지윅·원문 전환 조건 |
| 빌드·스모크 | 로컬 macOS `mise run dev` + CI `windows-latest`, `macos-latest` | Windows `mise run check`, macOS `mise run check-rust` | GPUI 컴파일, 린트, 라이선스, 양쪽 OS 타깃 회귀 검증 |
| Windows 실앱 스모크 | [`.github/workflows/windows-smoke.yml`](../.github/workflows/windows-smoke.yml) | `windows-latest`의 [`scripts/windows-smoke.ps1`](../scripts/windows-smoke.ps1) | `.portable` 자동 감지·표시 창, SQLite WAL·환영 메모·필수 테이블, Light/Dark 허브 창 휘도 비교, 클립보드 이미지와 본문 저장 확인 |

헤드리스 UI 통합 테스트는 GPUI `TestAppContext`로 스티키 창을 조작하고 별도 SQLite 연결로 저장 결과를 확인합니다. Windows CI에서는 Win32 실통합 테스트가 실제 창 핸들과 모니터 작업 영역을 사용합니다.

[`ci.yml`](../.github/workflows/ci.yml)의 `scope` 잡이 PR의 변경 범위를 판정합니다. 허용 목록에 있는 문서·스킬·템플릿만 변경한 PR에서는 `Check (macos-latest)`를 생략하고 `windows-latest`에서 `mise run check-docs`만 실행합니다.

그 외 PR과 `main` 푸시, 수동 실행, 범위 판정 실패 시에는 전체 검사를 수행합니다. `windows-latest`는 `mise run check`로 공통 검사(`taplo`·`rustfmt`·`typos`·[양쪽 타깃](../deny.toml)의 `cargo-deny`)를 한 번 실행한 뒤 Windows용 Rust 검사를 수행합니다. `macos-latest`는 `mise run check-rust`만 실행합니다.

`main` 푸시 시 `windows-latest`는 일반 디버그 빌드도 실행해 `windows-smoke.yml`과 공유하는 `workspace-dev` 캐시에 일반 앱 의존성까지 저장합니다.

Windows App Smoke는 `crates/**`, 루트 `Cargo.toml`·`Cargo.lock`·`mise.toml`·`mise.lock` 또는 스모크 워크플로·스크립트를 변경하는 PR에서 실행합니다. `windows-smoke.yml`은 공유 캐시를 읽기 전용(`save-if: false`)으로 사용합니다. 필수 CI와 분리하며 수동으로도 실행할 수 있습니다.

실행 파일 옆에 `.portable` 마커를 만들고 명령줄 옵션 없이 앱을 시작해 포터블 모드 자동 감지를 확인합니다. 검증 중 앱이 종료되거나 `data/sticky-memo.sqlite` 검증에 실패하면 실행이 실패합니다. Light와 Dark 모드에서 각각 검정 이외의 픽셀이 있는 허브 창 PNG를 저장합니다. Dark 캡처를 시작한 지 3초가 되기 전에 허브 창 평균 휘도가 Light보다 20 이상 낮아져야 합니다. 두 휘도와 감소량은 `smoke-summary.json`의 `themeLuminance`에 기록합니다.

같은 파일의 `clipboardPaste.status`는 붙여넣기 검사 전까지 `not_run`이며 검사 결과는 다음과 같이 기록합니다.

- `verified`는 `Ctrl+V` 전송 후 3초가 되기 전에 새 이미지 파일과 SQLite 본문 저장을 모두 확인한 경우입니다. 파일 크기가 0보다 크고, 부모 디렉터리명과 ID가 같은 활성 메모의 본문에 `![이미지](sticky-attachment://<파일명>)` 전체가 있어야 합니다.
- `skipped_non_interactive`는 클립보드에서 `CF_DIB`를 읽을 수 없거나 표시 중인 스티키 창에 포커스를 설정할 수 없어 키 입력을 생략한 경우입니다. 사유를 함께 기록합니다.
- `failed`는 스티키 창이 사라지거나 제한 시간 안에 파일과 본문을 모두 확인하지 못하는 등 검사 중 오류가 발생한 경우입니다. 사유를 기록하고 스모크 실행도 실패로 처리합니다.

아티팩트 검토와 Windows 실기 확인은 [릴리스 체크리스트](../packaging/README.md#4-windows-릴리스-전-필수-체크리스트)를 따릅니다.

## 8. 일상 개발 명령

모든 명령은 저장소 루트에서 실행합니다. 도구 버전과 태스크 정의 정본은 [mise.toml](../mise.toml)입니다.

`mise run fix`는 워크스페이스 전체를 자동 수정하므로 사용자 변경이 섞여 있으면 실행하지 않고 이번 작업 파일만 정리합니다.

```sh
mise run fix           # TOML·Rust 포맷과 Clippy 경고를 자동 수정합니다.
mise run check         # check-common과 check-rust를 순서대로 실행합니다.
mise run check-common  # taplo, rustfmt, typos, cargo deny --locked check를 실행합니다.
mise run check-rust    # 현재 OS에서 Clippy, rustdoc, doctest, nextest를 실행합니다.
mise run check-docs    # taplo와 typos로 TOML 포맷과 철자만 검사합니다.
mise run test          # doctest를 제외한 단위·통합 테스트를 실행합니다.
mise run dev           # GPUI 데스크톱 앱을 실행합니다.
```
