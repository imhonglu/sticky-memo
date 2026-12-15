# 에이전트 작업 지침

저장소 전체에 적용하는 Rust·GPUI 변경·검증 규칙입니다. 명령은 저장소 루트에서 실행하며, 최초 설치와 실행 안내는 [README.md](README.md)를 따릅니다.

## 작업 원칙

- 현재 작업 브랜치에서 요청 범위만 검증 단위로 수정하고 사용자 변경을 보존합니다.
- 기본값과 최신 안정 버전을 우선합니다. 비기본 설정·우회·버전 고정에는 목적, 유지 이유, 공식 링크를 주석이나 인접 README에 남깁니다.
- `main`에 직접 푸시하지 않으며 작업 브랜치에서 PR로 반영합니다. 비밀정보, 로컬 DB(`*.sqlite`), `.portable` 파일은 커밋하지 않습니다.
- 잠금 파일(`Cargo.lock`, `mise.lock`)은 직접 편집하지 않고 `cargo`·`mise`로 재생성합니다.
- 커밋 훅(`--no-verify`)은 우회하지 않습니다. `commit-msg` 훅은 커밋 메시지 첫 줄에 Conventional Commits 형식을 강제합니다([lefthook.yml](lefthook.yml)).
- 줄바꿈은 [.gitattributes](.gitattributes)의 `eol=lf` 규칙에 따라 운영체제와 관계없이 LF로 통일합니다.

## 명령

도구 버전과 태스크 정본은 [mise.toml](mise.toml)입니다.

| 명령 | 용도 |
| --- | --- |
| `mise install` | `mise.lock` 기준 Rust 툴체인과 품질 도구 설치 |
| `lefthook install` | Git 훅(`.git/hooks`) 연결 |
| `mise run fix` | TOML·Rust 포맷과 Clippy 자동 수정 |
| `mise run check` | `taplo` → `rustfmt` → `typos` → `clippy --locked`(`-D warnings`) → `cargo doc --locked`(`-D warnings`) → `cargo test --locked --doc` → `cargo-deny` → `cargo-nextest --locked` 전체 검증 |
| `mise run test` | `cargo-nextest`로 워크스페이스 단위·통합 테스트 실행(doctest 제외) |
| `mise run dev` | GPUI 데스크톱 앱 실행 |
| `mise run update` | 품질 도구, `mise.lock`, `Cargo.lock` 갱신(Rust 툴체인은 MSRV와 함께 별도 갱신) |

단일 크레이트만 빠르게 검증할 때는 `cargo nextest run --locked -p <패키지명>`을 사용합니다(`sticky-memo-domain`, `sticky-memo-storage`, `sticky-memo-platform`, `sticky-memo-app`).

## 저장소 구조와 의존 방향

```text
sticky-memo-app (crates/app)         GPUI(gpui-kit) 멀티 창 UI, 상태 조율, 바이너리
  ├── sticky-memo-storage            SQLite WAL + FTS5 trigram 영속성, 경로 해석, .md 내보내기
  │     └── sticky-memo-domain
  ├── sticky-memo-platform           Win32 FFI, 트레이, 단축키, 단일 인스턴스, macOS 개발 어댑터
  │     └── sticky-memo-domain
  └── sticky-memo-domain             순수 비즈니스 모델, 체크리스트 파싱, 창 좌표 클램핑(app 직접 의존)
```

- `crates/domain`은 메모 불변식과 색상 식별자를 소유하며 화면 표현 정책과 OS·파일시스템·DB·UI 의존을 두지 않습니다.
- `crates/storage`는 SQL과 영속성만 담당하고 UI·Win32를 알지 못합니다.
- `crates/platform`은 `tray`와 `hotkey`를 `DesktopBridge`로 조율하고 Windows에서 항상 위에 표시를 설정한 뒤 `WS_EX_TOPMOST`를 검증합니다. Windows 전용 코드를 `#[cfg(target_os = "windows")]`로 격리하고, macOS 개발 환경에서도 컴파일·실행되도록 비-Windows 구현을 함께 유지합니다.
- `crates/app`은 공유 상태(`app_state`), 스티키 창·편집 저장(`sticky_view`), 허브 창(`hub_view`), 화면 표현(`theme`)을 분리합니다. SQL 문자열이나 Win32 FFI를 직접 두지 않습니다.

상세 설계는 [docs/architecture.md](docs/architecture.md), 디자인 시스템은 [docs/design.md](docs/design.md), Rust 입문자 기준 작성 규칙은 [docs/conventions.md](docs/conventions.md), Windows 패키징 및 릴리스 정책은 [packaging/README.md](packaging/README.md)에 둡니다.

## 스킬 소유권

- 저장소 전용 스킬 정본은 `.agents/skills/`에 두고, Claude Code용 상대 심볼릭 링크만 `.claude/skills/`에 유지합니다.
- Rust 코드 구현·리팩터링·컨벤션 정비 단계에 들어가기 전과 컨텍스트 압축 후 재개 시 `.agents/skills/rust/SKILL.md`를 읽고 따릅니다.

## 작성·안전 규칙

- **오류 처리**: 라이브러리 크레이트(`domain`, `storage`, `platform`)는 `thiserror`로 구조화된 오류 열거형을 노출하고, 앱 경계(`app`)만 `anyhow::Result`를 사용합니다.
- **패닉·출력 금지**: 프로덕션 코드에서 `unwrap()`, `expect()`, `panic!()`, `dbg!()`를 금지합니다([Cargo.toml](Cargo.toml)의 `[workspace.lints.clippy]`). [clippy.toml](clippy.toml)에 따라 테스트 코드에서만 `expect()`, `unwrap()`, `panic!()`을 허용합니다. `dbg!()`는 테스트에서도 금지합니다. `println!()` 대신 `tracing`으로 기록하며, Cargo와 통신하는 빌드 스크립트(`crates/app/build.rs`)의 출력만 예외로 둡니다.
- **`unsafe` 경계**: `domain`, `storage`, `app`은 `#![forbid(unsafe_code)]`를 유지합니다. `platform`의 Win32 FFI 지점에만 `#[expect(unsafe_code, reason = "...")]`와 `// SAFETY:` 주석을 함께 기재해 허용합니다.
- **린트 예외·공개 계약**: `#[allow(...)]` 대신 `#[expect(..., reason = "...")]`를 사용합니다. 모든 공개 타입은 `Debug`를 구현하고(`C-DEBUG`), 라이브러리 크레이트(`domain`, `storage`, `platform`)는 `#![warn(missing_docs)]` 아래 공개 타입·함수·필드·열거형 변형에 간결한 `rustdoc`과 일관된 주석 문체(`~합니다.`)를 유지합니다.
- **macOS 개발 빌드**: 루트 [Cargo.toml](Cargo.toml)에서 활성화한 `gpui-kit`의 `gpui-pre` 피처가 `runtime_shaders`를 켜므로, 별도 직접 의존성 없이 Xcode 미설치 macOS에서도 빌드됩니다.

검사 및 릴리스 설정 정본은 [Cargo.toml](Cargo.toml), [rustfmt.toml](rustfmt.toml), [clippy.toml](clippy.toml), [deny.toml](deny.toml), [taplo.toml](taplo.toml), [typos.toml](typos.toml), [lefthook.yml](lefthook.yml), [cliff.toml](cliff.toml), [.gitattributes](.gitattributes)입니다.

## UI·디자인 규칙

- UI·색상·타이포그래피·여백·마크다운 렌더링·화면 문구를 수정하기 전에 [docs/design.md](docs/design.md)와 [UI·문서 통일 용어](docs/conventions.md#ui문서-통일-용어)를 확인합니다.
- 디자인 기준이나 토큰을 바꾸면 `crates/app/src/theme.rs`(및 `theme/*.rs`), WCAG 대비 테스트, [docs/design.md](docs/design.md)를 함께 갱신합니다.
- `crates/domain`은 색상 식별자(`StickyColor`)만 소유합니다. 화면 색상·타이포그래피·반경·여백 토큰은 `crates/app/src/theme` 모듈에만 둡니다.
- 뷰 파일에 원시 RGB/RGBA 리터럴이나 중복 스타일 상수를 넣지 않습니다.

GPUI와 Windows에서 UI 회귀를 방지하기 위해 다음 규칙을 지킵니다.

- Windows에서 창 드래그 영역이 클릭을 가로채지 않도록 `TitleBar` 안의 모든 상호작용 버튼 그룹에 `.occlude()`를 유지합니다.
- 스티키 창은 `TitleBar::window_controls(false)`를 유지하고 `#[cfg(not(target_os = "macos"))]` 조건에서 구분선과 닫기 버튼을 함께 표시합니다.
- 스티키 창 편집기는 전역 테마를 바꾸지 않고 메모별로 `base::Textarea`·`TextareaState`·`InputEditorStyle`을 유지합니다.
- `table_head`와 `table_row_hover`를 가리지 않도록 `TextViewStyle::with_table_cell`에 불투명한 `bg`를 지정하지 않습니다.
- `window.observe_window_appearance`에서는 `theme::sync_system_appearance_if_changed`를 통해 OS 외관 모드가 바뀔 때만 `Theme::sync_system_appearance`를 호출합니다.

## 검증 및 완료 조건

파일을 변경한 작업은 완료 전에 아래를 순서대로 확인합니다.

1. `mise run fix`로 포맷·자동 수정을 정리합니다.
2. 계약이나 구조가 바뀌었으면 관련 문서(`README.md`, `docs/`)와 테스트를 함께 갱신합니다.
3. `mise run check` 전체 통과를 확인합니다. UI를 변경했으면 `theme` 모듈의 대비·스타일 테스트 통과 여부도 확인합니다. CI([ci.yml](.github/workflows/ci.yml))는 `windows-latest`와 `macos-latest`에서 동일한 `mise run check`를 실행합니다.
4. Windows 전용 코드(`#[cfg(target_os = "windows")]`)나 여러 플랫폼에서 공통으로 사용하는 GPUI 화면을 변경하고 Windows 실기에서 확인하지 못했다면, 교차 Clippy 정적 검증 결과와 구분해 미검증 범위(DPI 배율, Light/Dark 전환, 한글 IME, 타이틀바 버튼 등)와 사유를 보고합니다.
