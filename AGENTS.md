# 에이전트 작업 지침

설치·실행은 [README](README.md), 버전·태스크는 [mise.toml](mise.toml), Windows 패키징·릴리스는 [배포 안내](packaging/README.md)를 따릅니다.

## 작업 경계

- 현재 작업 브랜치에서 사용자 변경을 보존하고 요청 범위만 수정합니다. 훅을 우회하거나 `main`에 직접 푸시하지 않고 PR로 반영합니다.
- 비밀정보, 로컬 환경 파일(`.env`, `.env.*` 중 `.env.example` 제외, `mise.local.toml`), 로컬 DB(`*.sqlite`), `.portable` 파일은 커밋하지 않습니다.
- 기본값과 최신 안정 버전을 우선합니다. 비기본 설정·우회·버전 고정은 목적, 유지 이유, 공식 링크를 주석이나 인접 README에 남깁니다.
- Rust 툴체인은 품질 도구와 별도로 [Cargo.toml](Cargo.toml)의 `rust-version`(MSRV)과 함께 갱신합니다.
- `Cargo.lock`은 Cargo, `mise.lock`은 mise, `skills-lock.json`은 스킬 동기화 도구로 재생성하고 직접 편집하지 않습니다.
- 스킬 정본은 `.agents/skills/`에 두고 `.claude/skills/`에는 상대 심볼릭 링크만 둡니다.
- [typos.toml](typos.toml)이 두 스킬 경로와 잠금 파일을 제외하므로 스킬 변경·갱신·삭제 시 철자, Markdown 형식, 링크 대상을 직접 확인하고 `skills-lock.json`의 출처·고정 커밋과 실제 설치 결과를 대조합니다.

## Rust 변경 전

- Rust 코드 구현·리팩터링·컨벤션 정비 전과 컨텍스트 압축 후 재개 시 [`.agents/skills/rust/SKILL.md`](.agents/skills/rust/SKILL.md)를 먼저 읽고 따릅니다.
- [설계](docs/architecture.md)와 [컨벤션](docs/conventions.md)에 따라 `domain`은 OS·파일시스템·DB·UI에, `storage`는 UI·Win32에 의존하지 않습니다. `app`에 SQL·Win32 FFI를 직접 두지 않습니다.
- 공개 크레이트 API·오류 열거형·직렬화 형식의 호환성을 깨기 전에 영향을 받는 호출부를 보고하고 승인을 받습니다.
- `unsafe`는 `platform`의 Win32 FFI 지점에만 `#[expect(unsafe_code, reason = "...")]`와 `// SAFETY:` 주석을 함께 붙여 허용합니다.
- Windows 전용 코드는 `#[cfg(target_os = "windows")]`로 격리하고 macOS에서도 빌드·실행할 수 있도록 비-Windows 구현을 유지합니다. 상단 고정 후 `WS_EX_TOPMOST`를 검증합니다.

## UI·디자인 규칙

- UI·마크다운 렌더링·화면 문구 변경 전 [디자인 시스템](docs/design.md)과 [UI·문서 통일 용어](docs/conventions.md#ui문서-통일-용어)를 확인합니다.
- `domain`에는 색상 식별자만, 화면 토큰은 `crates/app/src/theme` 모듈에만 둡니다. 뷰에 원시 RGB/RGBA나 중복 스타일 상수를 넣지 않습니다.
- 디자인 기준이나 토큰을 바꾸면 `theme.rs`·`theme/*.rs`, WCAG 대비 테스트, `docs/design.md`를 함께 갱신합니다.
- Windows에서 창 드래그 영역이 클릭을 가로채지 않도록 `TitleBar` 안의 모든 상호작용 버튼 그룹에 `.occlude()`를 유지합니다.
- 스티키 창은 `TitleBar::window_controls(false)`를 유지하고 `#[cfg(not(target_os = "macos"))]` 조건에서 구분선과 닫기 버튼을 함께 표시합니다.
- 스티키 창 편집기는 전역 테마를 바꾸지 않고 메모별로 `base::Textarea`·`TextareaState`·`InputEditorStyle`을 유지합니다.
- `table_head`와 `table_row_hover`를 가리지 않도록 `TextViewStyle::with_table_cell`에 불투명한 `bg`를 지정하지 않습니다.
- `window.observe_window_appearance`에서는 `theme::sync_system_appearance_if_changed`를 통해 OS 외관 모드가 바뀔 때만 `Theme::sync_system_appearance`를 호출합니다.

## 검증 및 완료 조건

- 파일 변경 후 저장소 루트에서 `mise run fix`를 실행합니다. 이 태스크는 `--allow-dirty --allow-staged`로 워크스페이스 전체를 자동 수정하므로 사용자 변경이 섞여 있으면 실행하지 않고 이번 작업 파일만 정리합니다.
- 계약·구조 변경 시 문서와 테스트를 갱신한 뒤 `mise run check` 통과를 확인합니다. UI 변경 시 `theme` 대비·스타일 테스트 결과도 확인합니다. 기존 실패와 미실행 검사를 구분해 각각의 원인을 보고합니다.
- Windows 전용 코드나 공통 GPUI 화면 변경 시 교차 Clippy 정적 검증과 Windows 실기 결과를 구분합니다. 실기 확인이 불가능하면 미검증 범위(DPI 배율, Light/Dark 전환, 한글 IME, 타이틀바 버튼 등)와 사유를 보고합니다.
