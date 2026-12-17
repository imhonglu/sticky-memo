---
name: rust
description: Rust 코드와 Cargo 워크스페이스를 구현·리팩터링합니다. 소유권·타입·트레이트, 모듈 가시성, 오류 처리, unsafe FFI, rustdoc·doctest, Cargo·Clippy 구성에 사용합니다. 언어 무관 설계, 일반 기술 문서 작성 또는 테스트 시나리오 설계만 요청하면 제외합니다.
metadata:
  tier: stack
  verified: "2026-12"
---

# Rust 설계·구현·컨벤션

- **중단점** — 공개 크레이트 API 시그니처, 오류 열거형, 직렬화 형식의 기존 호환성을 깨뜨리거나 워크스페이스 린트 차단 수준을 완화해야 하면 먼저 영향 호출부와 대안을 보고하고 승인을 받습니다. 현재 호스트에서 검증할 수 없는 `#[cfg(target_os = "...")]` 코드나 실기 동작은 우회하지 않고 미검증 범위와 사유를 명시합니다.

## 타입·소유권·모듈

- 표준 라이브러리와 기존 의존 크레이트의 내장 API(`From`/`TryFrom`, 이터레이터, 프레임워크 컴포넌트·단축키 등)를 우선합니다. 별도 의미·불변식·오류 변환·캡슐화·FFI 격리 없는 단순 위임 래퍼는 만들지 않습니다. 리팩터링 후 이전 경로, 중복 상수·문구, 문자열 재판별, 미사용 재수출을 함께 정리합니다.
- 소유권 이전이 계약이 아니면 `&str`·`&[T]`·`&Path` 대여를 우선하고 습관적 `.clone()`을 피합니다. 식별자는 Newtype으로, 상호 배타 상태는 열거형으로 표현합니다. 변환은 `as_*`(대여)·`to_*`(할당)·`into_*`(소비)로 구분하고 속성 게터에는 `get_`을 생략합니다(키 조회 `get(id)` 제외). 값 모델은 의미에 맞는 표준 트레이트를 선제 구현합니다.
- `use` 블록은 `std` → 외부 크레이트 → 워크스페이스 크레이트 → `crate::`/`super::` 순으로 정리하고, 메서드 선언 사이에는 빈 줄 1줄을 유지합니다.
- Rust 파일·모듈은 `snake_case`를 쓰고 `foo/mod.rs` 대신 `<name>.rs` + `<name>/<역할>.rs`로 나눕니다. `src/lib.rs`에는 `//!` 요약, `mod` 선언, 공개 `pub use` 재수출만 둡니다. 같은 불변식이나 OS 자원 `Drop` 경계는 과분리하지 않으며 최소 가시성(비공개 → `pub(super)` → `pub(crate)` → `pub`)을 선택합니다. 상세 배치·하위 `impl` 분리는 [모듈·파일 세분화 참고](references/module-layout.md)를 읽습니다.

## 오류·안전·문서

- 라이브러리의 분기 가능한 오류는 `thiserror` 열거형과 `#[from]`으로 표현합니다. 앱 조립·부팅과 외부 프레임워크가 요구하는 경계에서는 `anyhow`와 `.context(...)`를 허용하되, 복구 가능한 내부 오류는 구조화합니다. 프로덕션 출력은 `println!()` 대신 `tracing`을 사용합니다(`build.rs` Cargo 지시 출력 제외).
- FFI가 없는 크레이트는 `#![forbid(unsafe_code)]`를 유지합니다. 불가피한 FFI·핸들 안전 경계에만 `#[expect(unsafe_code, reason = "...")]`와 `// SAFETY:` 불변식 근거를 함께 남깁니다. 모든 린트 예외는 `#[allow(...)]` 대신 `#[expect(..., reason = "...")]`를 사용합니다. 상세 패턴과 RAII 관리는 [API·오류·안전 패턴](references/api-and-error-patterns.md)을 읽습니다.
- 공개 항목 문서(`//!`·`///`), 표준 절(`# Examples`·`# Errors`·`# Panics`·`# Safety`), intra-doc 링크와 doctest 규약은 [`rustdoc` 문법·doctest 참고](references/rustdoc.md)를 따릅니다.
- 워크스페이스 `[workspace.lints]`·`clippy.toml`·의존성 위생·교차 OS `#[cfg]` 검증 구성은 [워크스페이스·린트 구성](references/workspace-and-lints.md)을 읽습니다.

## 검증과 보고

- 저장소 필수 검사(포맷·철자·Clippy·`rustdoc`·doctest·공급망·테스트)를 실행하고 리팩터링 잔재가 남지 않았는지 확인합니다. `cargo nextest`는 doctest를 실행하지 않으므로 `# Examples`를 추가·수정하면 통합 검사에 포함되지 않은 경우 `cargo test --locked --workspace --doc`과 `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps`를 별도 확인합니다.
- 변경 요약(공개 계약 영향·제거한 잔재 포함), 실행한 검증 명령과 결과, 호스트 제약 등으로 미검증인 타깃·실기 범위를 구분해 보고합니다.
