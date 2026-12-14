---
name: rust
description: Rust의 소유권·타입 안전성과 Rust 2024 이디엄을 지키며 `.rs` 코드와 Cargo 워크스페이스를 구현하거나 리팩터링합니다. 타입·트레이트 설계(`C-COMMON-TRAITS`, `C-CONV`, `C-GETTER`), 오류 처리(`thiserror`·`anyhow`), `unsafe` FFI 경계와 `// SAFETY:` 문서화, 모듈·가시성(`pub`/`pub(crate)`), `[workspace.lints]`·Clippy·`rustdoc` 계약 작성에 사용합니다. 언어 무관 도메인 경계·디렉터리 배치 설계(`code-architecture`), README·아키텍처 문서 작성(`docs-authoring`), 테스트 시나리오 설계만 요청하는 경우(`testing`)는 대상이 아닙니다.
---

# Rust 설계·구현·컨벤션

Rust 2024 에디션, 공식 Rust API Guidelines(`C-*`), Microsoft Pragmatic Rust Guidelines(`M-*`)을 기준으로 일관된 코드를 작성합니다.
공개 API를 바꾸거나 모듈을 옮길 때는 호출부, 테스트, `rustdoc`을 함께 갱신합니다.

## 변경 전 중단점

- 공개 크레이트 API 시그니처, 오류 열거형, 직렬화 포맷의 기존 호환성을 깨뜨리는 변경이 필요하면 영향받는 호출부를 먼저 보고하고 허용 여부를 확인합니다.
- 워크스페이스의 `unsafe_code`, `unwrap_used`, `expect_used`, `panic` 차단 수준을 완화해야 하거나, `#[cfg(target_os = "...")]` 타깃 코드를 현재 호스트에서 검증할 수 없을 때는 임의로 우회하지 않고 사유와 미검증 범위를 명시합니다.

## 이름·타입·소유권

| 대상 | 규약 (`C-CASE`·`C-CONV`·`M-CONCISE-NAMES`) |
| --- | --- |
| 크레이트·모듈·함수·변수 | `snake_case` (패키지명은 `kebab-case`) |
| 타입·트레이트·열거형 변형 | `UpperCamelCase` (`ItemId`, `ThemeColor`) |
| 상수·정적 항목 | `SCREAMING_SNAKE_CASE` |
| 변환 메서드 | `as_*`(무비용 대여), `to_*`(비용·할당 동반), `into_*`(소유권 소비) |
| 게터·접미어 | `get_` 접두어 생략(단일 컬렉션·키 조회 `get(id)` 제외). 의미 없는 `Manager`/`Helper`/`Util` 접미어 지양 |

- **공개 타입 기본 트레이트 (`C-DEBUG`·`C-COMMON-TRAITS`)**: 모든 공개 타입은 `Debug`를 구현합니다. 값 모델은 의미에 맞는 `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`, `Default`를 선제 구현합니다.
- **대여 우선**: 소유권 이전이 계약의 일부가 아니면 `String`·`Vec<T>`·`PathBuf` 대신 `&str`·`&[T]`·`&Path`(또는 `impl AsRef<Path>`)를 받습니다. 차용 검사기를 피하려는 습관적 `.clone()`을 금지합니다.
- **불변식 타입화**: 원시 타입 혼동을 막기 위해 식별자 등은 Newtype(`struct ItemId(Uuid)`)으로 감싸고, 상호 배타 상태는 불리언 조합 대신 열거형으로 표현합니다.
- **가독성 공백**: 메서드 선언 사이에는 빈 줄 1줄을 유지하고, `use` 블록은 `std` → 외부 크레이트 → 워크스페이스 크레이트 → `crate::`/`super::` 순서로 그룹화합니다.

공개 API 트레이트 설계, `thiserror`/`anyhow` 오류 계층, `unsafe` FFI 래퍼 예제가 필요하면 [API·오류·안전 패턴](references/api-and-error-patterns.md)을 읽습니다.

## 모듈·가시성·오류·안전

- **모듈 형식**: `foo/mod.rs` 대신 `<name>.rs` + `<name>/...` 현대 모듈 배치를 우선합니다.
- **최소 가시성**: 모듈과 내부 항목은 비공개(기본)로 두고, 크레이트 내부 공유만 `pub(crate)`, 외부 크레이트 계약만 `pub`으로 노출합니다. 크레이트 루트 `src/lib.rs`에서 공개 계약을 일관되게 재수출합니다.
- **오류와 패닉 (`M-PANIC-IS-STOP`·`M-ERRORS-CANONICAL-STRUCTS`·`M-FROM-ERROR`)**:
  - 라이브러리 크레이트는 `thiserror` 열거형과 `#[from]` 변환으로 `?` 전파를 지원합니다.
  - 바이너리 앱 진입 경계만 `anyhow::Result`로 문맥(`.context(...)`)을 덧붙입니다.
  - 프로덕션 코드에서 `unwrap()`, `expect()`, `panic!()`, `dbg!()`, `println!()`을 쓰지 않고 구조화 로깅(`tracing`)을 사용합니다(`M-LOG-NOT-PRINT`). 단, `build.rs`의 Cargo 지시 출력(`cargo:warning=` 등)은 제외합니다.
- **`unsafe`와 린트 예외 (`M-UNSAFE`)**:
  - FFI가 없는 크레이트는 `#![forbid(unsafe_code)]`를 선언합니다.
  - 불가피한 FFI 호출부에만 `#[expect(unsafe_code, reason = "구체적 사유")]`와 `// SAFETY: 불변식 근거`를 함께 남깁니다.
  - 모든 린트 예외는 `#[allow(...)]` 대신 Rust 2024 `#[expect(..., reason = "...")]`를 사용합니다.

워크스페이스 `Cargo.toml`, `[workspace.lints]`, `clippy.toml`, `deny.toml`, 교차 타깃 검증 설정을 다룰 때는 [워크스페이스·린트 구성](references/workspace-and-lints.md)을 읽습니다.

## `rustdoc`과 주석·테스트

- **문서 주석 일관성**:
  - 크레이트 루트(`src/lib.rs`)에는 역할을 요약하는 `//!` 문서 주석을 둡니다.
  - 공개 타입·트레이트·함수에는 목적을 한 문장으로 요약한 `///` 주석을 남깁니다. 실패 조건·안전 조건·비자명 계약이 있으면 `# Errors`, `# Safety` 절과 intra-doc 링크(`[Type]`)를 덧붙입니다.
  - 저장소 내 주석 문체(예: `~합니다.` 합쇼체 또는 `~한다.` 해라체)를 한 가지로 통일하고, 코드에서 자명한 구현 반복 설명은 쓰지 않습니다.
- **테스트 위생**:
  - 단위 테스트는 구현 파일 하단 `#[cfg(test)] mod tests`에, 외부 소비자 관점 통합 테스트는 `tests/`에 둡니다.
  - 임시 파일·디렉터리를 만드는 테스트는 실패 시에도 잔여물이 남지 않도록 `Drop` 가드(RAII)나 임시 디렉터리 도우미로 정리합니다.
  - 테스트 전용 `expect`/`unwrap` 예외는 `clippy.toml`로 제한 허용합니다.

## 검증과 보고

저장소의 필수 검사(포맷, 철자, `cargo clippy --workspace --all-targets -- -D warnings`, 공급망 검사, 테스트)를 실행하고, `rustdoc`을 바꿨다면 `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`로 깨진 intra-doc 링크와 문서 경고가 없는지 확인합니다.

Rust 코드·컨벤션 정비가 주 요청이면 다음 세 항목으로 보고합니다.

1. **변경 사항** — 정비한 컨벤션 영역, 크레이트별 변경 요약, 공개 계약 영향
2. **실행한 검증** — 포맷·Clippy·문서·테스트·교차 타깃 검사 명령과 결과
3. **미검증 범위** — 호스트 제약 등으로 실행하지 못한 타깃·실기 검증과 사유

일반 기능 구현에서는 대표 검사 결과에 통합하고 공개 계약 변경이나 미검증 타깃이 있을 때만 별도 표시합니다.

## 참고

- [공식 Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- [Microsoft Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/)
- [Rust 2024 Edition Guide](https://doc.rust-lang.org/edition-guide/rust-2024/)
