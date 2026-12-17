# Cargo 워크스페이스·린트·교차 검증 구성 참고

워크스페이스 `Cargo.toml`, `[workspace.lints]`, `clippy.toml`, `deny.toml`, 교차 OS 검증을 구성·조정할 때 참조합니다. 실제 정책 정본은 저장소 루트 설정 파일입니다.

## 워크스페이스 린트·예외 기준

- 모든 멤버 크레이트는 `[lints] workspace = true`로 루트 `[workspace.lints]`를 상속합니다.
- `pedantic`·`rust_2018_idioms` 같은 린트 그룹에는 `priority = -1`을 부여해 개별 린트 설정이 충돌 없이 우선 적용되게 합니다.
- 비기본 완화 항목에는 유지 이유와 공식 링크를 주석으로 남깁니다.
- 테스트 전용 완화(`allow-expect-in-tests`, `allow-unwrap-in-tests`, `allow-panic-in-tests` 등)는 `clippy.toml`에 분리해 프로덕션 차단을 유지합니다.
- 공개 라이브러리 크레이트(`src/lib.rs`)는 `#![warn(missing_docs)]`로 공개 항목 문서 누락을 점검하고, 통합 검증 태스크에 `cargo doc`과 `cargo test --doc`을 연결합니다.

## 의존성·공급망 위생

- 외부 크레이트 버전은 루트 `[workspace.dependencies]` 한 곳에서만 선언하고 멤버는 `<crate>.workspace = true`로 참조합니다.
- OS 전용 런타임·빌드 의존성은 `[target.'cfg(target_os = "...")'.dependencies]`·`build-dependencies`로 한정해 비대상 OS 빌드 비용과 잠금 분기를 줄입니다.
- `deny.toml`의 와일드카드 차단은 crates.io 외부 의존성을 대상으로 하며, 워크스페이스 내부 경로 의존성은 `allow-wildcard-paths = true`로 예외를 명시합니다.

## 교차 OS `#[cfg]` 정적 검증

호스트와 다른 OS 전용 코드(예: macOS에서 `#[cfg(target_os = "windows")]`)를 수정할 때는 대상 타깃 표준 라이브러리를 추가해 링커 없이 `rustc`·Clippy 정적 검증을 수행합니다.

```sh
rustup target add x86_64-pc-windows-msvc
cargo clippy --locked --target x86_64-pc-windows-msvc \
  -p sticky-memo-platform --all-targets -- -D warnings
```

- 순수 Rust·FFI 바인딩 크레이트(`sticky-memo-domain`, `sticky-memo-platform` 등)는 교차 `clippy`로 시그니처와 `#[expect]` 정합성을 정적 검증할 수 있습니다.
- `winresource` 빌드 스크립트나 타깃 OS 런타임 동작(GPUI 화면, DPI, IME, 트레이, 레지스트리)은 교차 `clippy`로 대체할 수 없으므로 대상 OS CI와 실기 검증 범위를 구분해 보고합니다.
