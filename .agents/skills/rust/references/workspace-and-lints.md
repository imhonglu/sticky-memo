# Cargo 워크스페이스·린트·교차 검증 구성 참고

워크스페이스 `Cargo.toml`, `[workspace.lints]`, `clippy.toml`, `deny.toml`, 교차 OS 타깃 검증을 구성하거나 조정할 때 참조합니다.

## `[workspace.lints]` 기본 기준 (Rust 2024)

실제 저장소 정책의 정본은 루트 `Cargo.toml`이며, 아래는 Rust 2024 워크스페이스의 대표 기본 패턴입니다.

```toml
[workspace.lints.rust]
unsafe_code = "deny"
unsafe_op_in_unsafe_fn = "deny"
missing_debug_implementations = "warn"
unreachable_pub = "warn"
redundant_imports = "warn"
unused_qualifications = "warn"
rust_2018_idioms = { level = "warn", priority = -1 }

[workspace.lints.clippy]
pedantic = { level = "warn", priority = -1 }
undocumented_unsafe_blocks = "deny"
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
dbg_macro = "deny"
todo = "warn"

[workspace.lints.rustdoc]
broken_intra_doc_links = "deny"
private_intra_doc_links = "warn"
bare_urls = "warn"
redundant_explicit_links = "warn"
missing_crate_level_docs = "warn"
private_doc_tests = "warn"
unescaped_backticks = "warn"
```

- 모든 멤버 크레이트는 `[lints] workspace = true`로 공통 정책을 상속합니다.
- `pedantic`·`rust_2018_idioms` 같은 그룹에는 `priority = -1`을 부여해 개별 린트 설정이 충돌 없이 우선 적용되도록 합니다.
- 비기본 완화 항목(예: `module_name_repetitions = "allow"`)에는 유지 이유와 공식 링크를 주석으로 남깁니다.
- 테스트 전용 완화(`allow-expect-in-tests`, `allow-unwrap-in-tests`, `allow-panic-in-tests`, 선택적으로 `allow-indexing-slicing-in-tests` 등)는 `clippy.toml`에 분리해 프로덕션 코드 차단을 유지합니다.
- 공개 라이브러리 크레이트(`src/lib.rs`)는 `#![warn(missing_docs)]`로 공개 타입·함수·필드·열거형 변형의 문서 누락을 차단합니다.
- `cargo nextest`는 doctest를 실행하지 않으므로 통합 검증 태스크(`mise run check` 등)에 `cargo test --locked --workspace --doc`을 함께 포함합니다. 문서 작성 규약은 [`rustdoc` 참고](rustdoc.md)를 따릅니다.

## 의존성·공급망 위생

- 외부 크레이트 버전은 루트 `[workspace.dependencies]` 한 곳에서만 선언하고 멤버 크레이트는 `<crate>.workspace = true`로 참조합니다.
- OS 전용 런타임 의존성(`windows` 등)은 `[target.'cfg(target_os = "windows")'.dependencies]`로, OS 전용 빌드 스크립트 의존성(`winresource` 등)은 `[target.'cfg(target_os = "windows")'.build-dependencies]`로 한정해 비대상 OS 빌드 비용과 불필요한 잠금 분기를 줄입니다.
- `cargo-deny` v2 정책(`deny.toml`)에서 `[bans] wildcards = "deny"`와 `allow-wildcard-paths = true`를 함께 써서 crates.io 와일드카드는 차단하되 워크스페이스 내부 경로 의존성은 허용합니다.

## 교차 OS `#[cfg]` 정적 검증

호스트와 다른 OS 전용 코드(예: macOS에서 `#[cfg(target_os = "windows")]`)를 수정할 때는 대상 타깃 표준 라이브러리를 추가해 링커 없이 `rustc`·Clippy 정적 검증을 수행합니다.

```sh
rustup target add x86_64-pc-windows-msvc
cargo clippy --locked --target x86_64-pc-windows-msvc -p <플랫폼-크레이트> -- -D warnings
```

- 순수 Rust·FFI 바인딩 크레이트는 교차 `clippy`로 시그니처와 `#[expect]` 정합성을 바로 검증할 수 있습니다.
- C 네이티브 빌드 스크립트나 타깃 OS 런타임 동작(IME, DPI, 트레이, 레지스트리 등)은 교차 `clippy`로 대체할 수 없으므로 CI(대상 OS 러너)와 실기 검증 범위를 구분해 보고합니다.
