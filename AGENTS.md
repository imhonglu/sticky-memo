- 현재 작업 브랜치에서 사용자 변경을 보존하고 요청 범위만 수정합니다. 훅 우회, `main` 직접 푸시, 버전 관리 밖 상시 운영·자동화 스크립트 임의 생성을 금지하고 PR로 반영합니다.
- 비밀정보, `.env`·`.env.*`(`.env.example` 제외), `mise.local.toml`, `*.sqlite`, `.portable`은 커밋하지 않습니다.
- 비기본 설정·우회·버전 고정의 목적·유지 이유·공식 링크를 주석이나 인접 README에 남깁니다. Rust는 품질 도구와 분리해 MSRV와 함께 갱신합니다.
- `Cargo.lock`·`mise.lock`·`skills-lock.json`은 각각 Cargo·mise·스킬 동기화 도구로만 재생성합니다.
- 위 잠금 파일과 `.agents/skills/`(정본)·`.claude/skills/`(상대 심볼릭 링크만)는 `typos`에서 제외합니다. 스킬 변경 시 양쪽 철자·Markdown·상대 링크를 직접 확인하고 공용 스킬은 설치본을 잠금 파일의 출처·고정 커밋과 대조합니다.
- Rust 변경 전과 해당 작업의 컨텍스트 압축 후 재개 시 [Rust 지침](.agents/skills/rust/SKILL.md)을 먼저 적용합니다.
- 공개 크레이트 API·오류 열거형·직렬화 형식의 호환성을 깨기 전 영향받는 호출부를 보고하고 승인을 받습니다.
- `domain`은 OS·파일시스템·DB·UI에, `storage`는 UI·Win32에 의존하지 않습니다. `app`에 SQL·Win32 FFI를 직접 두지 않습니다.
- `unsafe`는 `platform`의 Win32 FFI·핸들 안전 경계에만 `#[expect(unsafe_code, reason = "...")]`와 `// SAFETY:` 주석을 함께 붙여 허용합니다. Windows 전용 코드는 `#[cfg(target_os = "windows")]`로 격리하고 비-Windows 구현을 유지합니다. 상단 고정 후 `WS_EX_TOPMOST`를 검증합니다.
- 파일 변경 후 사용자 변경이 섞이면 `fix` 없이 이번 작업 파일만 정리하고, 그 외에는 루트에서 `mise run fix`를 실행합니다.
- 계약·구조 변경 시 문서·테스트를 갱신하고 `mise run check` 통과를 확인합니다. 기존 실패와 미실행은 원인을 구분해 보고합니다.
- Windows 전용 코드·공통 GPUI 화면 변경 시 교차 Clippy와 Windows 실기 결과를 구분하고 실기 미검증 범위와 사유를 보고합니다.

## UI·디자인 규칙

- UI·마크다운 렌더링·화면 문구 변경 전 [디자인 시스템](docs/design.md)과 [통일 용어](docs/conventions.md#ui문서-통일-용어)를 따릅니다. UI 변경 시 `theme` 대비·스타일 테스트 결과를 확인합니다.
- 디자인 기준·토큰 변경 시 `theme.rs`·`theme/*.rs`, WCAG 대비·스타일 테스트, `docs/design.md`를 함께 갱신합니다.
- 메모 색상은 `domain`에 식별자·사용자 프리셋의 24비트 sRGB 원본만 두고 팔레트·대비 보정·화면 토큰은 `app::theme`에 둡니다. 뷰에 원시 RGB/RGBA나 중복 스타일 상수를 직접 쓰지 않습니다.
- `TitleBar`의 모든 버튼 그룹에 `.occlude()`를 적용하고 스티키 창은 `.window_controls(false)`를 유지합니다. 구분선·닫기 버튼은 `#[cfg(not(target_os = "macos"))]`에서만 함께 표시합니다.
- `editor`·`block_input`의 입력 상태와 스타일은 메모별로 유지합니다. 종이색으로 전역 테마를 바꾸지 않습니다.
- 헤더와 행 호버를 가리지 않도록 `TextViewStyle::with_table_cell`에 배경색을 지정하지 않습니다.
- `window.observe_window_appearance`에서는 `theme::sync_system_appearance_if_changed`로 OS 외관 모드가 바뀔 때만 테마를 동기화합니다.
