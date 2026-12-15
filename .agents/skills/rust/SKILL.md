---
name: rust
description: Rust 2024 이디엄과 소유권·타입 안전성을 지키며 .rs 코드와 Cargo 워크스페이스를 구현·리팩터링합니다. 타입·트레이트 설계, 표준·의존 크레이트 내장 API 우선과 가짜 래퍼 제거, 책임별 모듈·파일 세분화(<name>.rs + <name>/*.rs), 오류 처리(thiserror·anyhow), unsafe FFI 경계, rustdoc·doctest 문서화와 [workspace.lints]·Clippy 구성에 사용합니다. 언어 무관 아키텍처 설계, 일반 README·사용자 가이드 작성, 테스트 시나리오 설계만 요청하는 경우는 대상이 아닙니다.
---

# Rust 설계·구현·컨벤션

Rust 2024 에디션, 공식 Rust API Guidelines(`C-*`), Microsoft Pragmatic Rust Guidelines(`M-*`)을 기준으로 코드를 작성·정비합니다.
공개 API를 바꾸거나 모듈을 분리·이동할 때는 호출부, 테스트, `rustdoc`, 관련 문서를 함께 갱신합니다.

## 변경 전 중단점

- 공개 크레이트 API 시그니처, 오류 열거형, 직렬화 포맷의 기존 호환성을 깨뜨리는 변경이 필요하면 영향받는 호출부를 먼저 보고하고 허용 여부를 확인합니다.
- 워크스페이스의 `unsafe_code`, `unwrap_used`, `expect_used`, `panic`, 문서 린트 차단 수준을 완화해야 하거나 `#[cfg(target_os = "...")]` 코드를 현재 호스트에서 검증할 수 없을 때는 임의로 우회하지 않고 사유와 미검증 범위를 명시합니다.

## 설계·구현 핵심 원칙

- **내장 API 우선·가짜 래퍼 금지**: 표준 라이브러리와 이미 도입된 의존 크레이트의 내장 API(`From`/`TryFrom`, 이터레이터, `rusqlite` PRAGMA 메서드, `time` 포맷터, 프레임워크 단축키·컴포넌트 등)를 우선합니다. 별도 의미·불변식·오류 변환·소유권·FFI 격리 경계를 제공하지 않는 단순 위임 함수나 불필요한 추상화를 만들지 않습니다. 단, 내부 필드 캡슐화를 위한 접근자나 트레이트 구현 경계는 한 줄이라도 유지합니다.
- **리팩터링 후 잔재 제거**: 모듈 분리나 리팩터링 뒤에는 기존 심볼과 호출부를 검색해 불필요한 호환 래퍼, 중복 상수·오류 문구, 타입 정보를 문자열로 바꿔 재판별하는 분기, 이전 모듈 경로, 미사용 재수출을 제거합니다. 유지해야 하는 공개 호환 계약만 사유를 남깁니다.
- **이름·타입·소유권 (`C-CASE`·`C-COMMON-TRAITS`·`C-CONV`·`C-GETTER`)**:
  - 크레이트·모듈·함수·변수는 `snake_case`(패키지명은 `kebab-case`), 타입·트레이트·열거형 변형은 `UpperCamelCase`, 상수·정적 항목은 `SCREAMING_SNAKE_CASE`를 사용합니다.
  - 변환은 `as_*`(무비용 대여)·`to_*`(할당 동반)·`into_*`(소유권 소비)로 구분하고, 속성 게터에는 `get_` 접두어를 생략합니다(키 조회 `get(id)` 제외). 의미 없는 `Manager`·`Helper`·`Util` 접미어를 피합니다.
  - 모든 공개 타입은 `Debug`를 구현하고(`C-DEBUG`), 값 모델은 의미에 맞는 `Clone`·`Copy`·`PartialEq`·`Eq`·`Hash`·`Default`를 선제 구현합니다.
  - 소유권 이전이 계약이 아니면 `&str`·`&[T]`·`&Path` 대여를 우선하고, 차용 검사기를 피하려는 습관적 `.clone()`을 금지합니다. 식별자는 Newtype으로, 상호 배타 상태는 불리언 조합 대신 열거형으로 표현합니다.
  - `use` 블록은 `std` → 외부 크레이트 → 워크스페이스 크레이트 → `crate::`/`super::` 순으로 정리하고, 메서드 선언 사이에는 빈 줄 1줄을 유지합니다.

## 모듈·파일 세분화와 가시성

단일 책임·얇은 공개 배럴 원칙을 Rust의 모듈 가시성과 `impl` 응집성에 맞춰 적용합니다.

- **현대 배치와 얇은 배럴**: `foo/mod.rs` 대신 `<name>.rs` + `<name>/<역할>.rs`를 우선합니다. 라이브러리 루트 `src/lib.rs`에는 `//!` 요약, `mod` 선언, 공개 계약 `pub use` 재수출만 둡니다.
- **응집성 기반 분리**: 변경 이유가 다른 독립 책임이 섞여 탐색·테스트가 어려워지면 분리합니다(프로덕션 200~250줄 이상은 참고 신호이며 줄 수 자체보다 응집성·변경 이유·`unsafe` 격리·독립 테스트 가능성을 우선합니다). 동일 불변식을 공유하는 짧은 흐름이나 OS 자원 RAII(`Drop`) 경계는 과분리하지 않습니다.
- **최소 가시성 사다리**: 기본 비공개(현재 모듈과 하위 모듈) → `pub(super)`(부모 모듈과 하위 모듈) → `pub(crate)`(같은 크레이트 내부) → `pub`(외부 공개 계약) 순으로 가장 좁은 범위를 선택합니다.

선언별 파일 배치표, 큰 타입의 자식 모듈 `impl` 분할 패턴, 가시성 상세와 안티패턴은 [모듈·파일 세분화 참고](references/module-layout.md)를 읽습니다.

## 오류 처리·안전·린트

- **오류·패닉 경계 (`M-PANIC-IS-STOP`·`M-ERRORS-CANONICAL-STRUCTS`·`M-FROM-ERROR`)**: 라이브러리 크레이트는 `thiserror` 열거형과 `#[from]` 변환을 사용하고, 바이너리 진입 경계만 `anyhow::Result`와 `.context(...)`를 사용합니다. 프로덕션 코드에서 `unwrap()`, `expect()`, `panic!()`, `dbg!()`, `println!()`을 쓰지 않고 `tracing`으로 기록합니다(`build.rs`의 Cargo 지시 출력 제외).
- **`unsafe`·린트 예외 (`M-UNSAFE`)**: FFI가 없는 크레이트는 `#![forbid(unsafe_code)]`를 유지합니다. 불가피한 FFI 호출부에만 `#[expect(unsafe_code, reason = "...")]`와 `// SAFETY:` 불변식 근거를 함께 남깁니다. 모든 린트 예외는 `#[allow(...)]` 대신 `#[expect(..., reason = "...")]`를 사용하며, 테스트 전용 패닉 허용은 `clippy.toml`로 제한합니다.

트레이트·오류 계층·FFI RAII 구현 패턴은 [API·오류·안전 패턴](references/api-and-error-patterns.md)을, `[workspace.lints]`·`clippy.toml`·`deny.toml`·교차 OS 검증은 [워크스페이스·린트 구성](references/workspace-and-lints.md)을 읽습니다.

## `rustdoc`과 doctest

- **공개 계약 문서화**: `src/lib.rs`와 주요 모듈 상단에 `//!` 요약을 두고, 외부에 공개된 타입·트레이트·함수·필드·열거형 변형에 한 문장 `///` 요약을 남깁니다(`missing_docs` 대응). 시그니처에서 자명한 반복은 피하고 단위·경계·실패 조건을 적습니다.
- **표준 절과 링크**: 필요 시 `# Examples` → `# Errors` → `# Panics` → `# Safety` 순으로 작성하고 관련 항목은 ``[`Type`]`` intra-doc 링크로 연결합니다. 주석 문체(예: `~합니다.`)는 저장소 전체에서 하나로 통일합니다.
- **doctest와 `nextest` 주의**: `cargo nextest`는 doctest를 실행하지 않으므로 `# Examples`를 추가·수정하면 `cargo test --locked --workspace --doc`으로 함께 검증합니다.

문서 작성 규약, 표준 절 상세, doctest 펜스 속성과 완전한 예제는 [`rustdoc` 문법·doctest 참고](references/rustdoc.md)를 읽습니다.

## 검증과 보고

저장소 필수 검사(포맷, 철자, `cargo clippy --locked --workspace --all-targets -- -D warnings`, 공급망 검사, 단위·통합 테스트)를 실행합니다. 리팩터링 후에는 잔재(미사용 래퍼·중복 상수·이전 경로·과도한 가시성)가 남지 않았는지 함께 점검합니다. `rustdoc`이나 공개 API를 바꿨으면 아래 명령으로 깨진 링크와 doctest를 검증합니다(통합 검사 태스크에 이미 포함돼 있으면 중복 실행하지 않습니다).

```sh
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
cargo test --locked --workspace --doc
```

Rust 코드·모듈 세분화·컨벤션 정비가 주 요청이면 아래 세 항목으로 보고합니다.

1. **변경 사항** — 정비한 컨벤션·모듈 분리·제거한 가짜 래퍼와 잔재, 크레이트별 요약, 공개 계약 영향
2. **실행한 검증** — 포맷·Clippy·`rustdoc`·doctest·테스트·교차 타깃 검사 명령과 결과
3. **미검증 범위** — 호스트 제약 등으로 실행하지 못한 타깃·실기 검증과 사유

일반 기능 구현에서는 대표 검사 결과에 통합하고 공개 계약 변경이나 미검증 타깃이 있을 때만 별도 표시합니다.

## 참고

- [공식 Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- [Microsoft Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/)
- [Rust 2024 Edition Guide](https://doc.rust-lang.org/edition-guide/rust-2024/)
- [The Rustdoc Book](https://doc.rust-lang.org/rustdoc/)
