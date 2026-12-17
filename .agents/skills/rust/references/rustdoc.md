# `rustdoc` 문법·doctest 참고

`rustdoc`(`cargo doc` + `cargo test --doc`)과 문서 린트로 API 계약 문서를 유지하는 규약입니다. 워크스페이스 린트 정책은 [워크스페이스·린트 구성](workspace-and-lints.md)을 따릅니다.

## 주석 위치와 표준 절 순서

- **모듈·크레이트 요약(`//!`)**: `src/lib.rs`와 독립 모듈 상단에 역할·경계를 1~2문장으로 요약합니다.
- **공개 항목(`///`)**: 외부 공개 타입·트레이트·함수·메서드·필드·열거형 변형 바로 위에 목적을 1문장으로 요약합니다. 시그니처 반복 대신 단위(픽셀·밀리초·UTF-8 바이트 오프셋), 경계값, 상태 전이 조건, 실패 후 보존 상태를 적습니다.
- **표준 절 순서 (RFC 505 / RFC 1574)**: 요약 → 상세 불변식 → 아래 순서대로 작성합니다.

| 표준 절 | 필수 대상 | 적을 내용 |
| --- | --- | --- |
| `# Examples` | 핵심 도메인·라이브러리 공개 API | 기대 결과를 단언으로 검증하는 실행 가능한 예제(단일 예제도 복수형 `# Examples` 사용) |
| `# Errors` | `Result` 반환 공개 함수·메서드 | `Err` 변형별 발생 조건과 intra-doc 링크(예: ``[`RangeError::OutOfBounds`]``) |
| `# Panics` | 패닉 가능성이 있는 공개 함수 | 패닉 전제 조건(가능하면 `Result` 반환으로 대체) |
| `# Safety` | `unsafe fn` | 호출자가 미정의 동작(UB)을 피하기 위해 보장해야 할 모든 전제 조건 |

## intra-doc 링크와 문서 속성

- **항목 참조**: 같은 스코프 항목은 ``[`Note`]``, 메서드는 ``[`NoteRepository::update`]``, 모호한 이름은 ``[`fn@foo`]``·``[`struct@Foo`]``·``[`mod@theme`]``으로 지정합니다.
- **검색 별칭(`#[doc(alias = "...")]`)**: 검색할 만한 기술 용어·OS API명(`FTS5`, `HWND_TOPMOST` 등)이 있는 핵심 공개 항목에만 선별 부여합니다.
- **`#[doc(hidden)]`과 가시성 구분**: `#[doc(hidden)]`은 HTML 숨김 전용이며 접근 차단이 아닙니다. 접근 제어는 `pub(crate)` 등 가시성으로 처리하고, 비공개 모듈의 `pub use` 재수출은 기본 인라인되므로 일괄 `#[doc(inline)]`을 붙이지 않습니다.
- **코드 식별자 백틱(`clippy::doc_markdown`)**: 주석 본문의 `snake_case`, `UpperCamelCase`, 경로, OS 상수는 백틱으로 감싸고 고유명사 예외만 `clippy.toml`의 `doc-valid-idents`에 등록합니다.

## 실행 가능한 예제(doctest) 규칙

- **실제 공개 경로 호출**: doctest 안에서 대상 함수를 다시 구현하지 않고 실제 공개 크레이트 경로를 `use`해 호출합니다(구현 복제 시 실제 함수가 깨져도 통과하는 거짓 통과 발생).
- **준비 코드 숨기기(`# `)**: 줄 앞 `# `은 HTML에서 숨기고 doctest에는 포함합니다. `?` 오류 전파 시 마지막 줄에 `# Ok::<(), MyError>(())`를 둡니다.
- **바이너리 크레이트 제약**: doctest는 라이브러리 크레이트(`src/lib.rs`)에서만 실행됩니다.
- **내부 항목 링크 점검**: 필요 시 `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --document-private-items`로 `pub(crate)` 문서 링크까지 추가 점검합니다.

| 코드 펜스 속성 | 동작 | 사용 시점 |
| --- | --- | --- |
| 기본(무속성) / `rust` | 컴파일 + 실행 | 부작용 없는 순수 도메인·인메모리 저장소·경로 계산(권장 기본값, `no_run` 남용 금지) |
| `rust,no_run` | 컴파일만 검증 | OS 창·Win32 FFI·파일시스템/레지스트리 변경 등 실제 부작용이 있는 예제 |
| `rust,should_panic` | 패닉 기대 | `# Panics` 계약 검증 |
| `rust,compile_fail` | 컴파일 실패 기대 | 타입 안전성·소유권 차단 불변식 검증 |
| `text` / `sql` / `toml` | doctest 제외 | Rust 코드가 아닌 다이어그램·SQL·설정 블록 |

## 작성 예제

````rust
/// 지정한 UTF-8 바이트 범위(`marker_range`)의 체크박스 상태를 교체한 새 문자열을 반환합니다.
///
/// # Examples
///
/// ```
/// use sticky_memo_domain::{DomainError, apply_task_toggle};
///
/// let body = "- [ ] 우유 사기";
/// let updated = apply_task_toggle(body, 2..5, true)?;
/// assert_eq!(updated, "- [x] 우유 사기");
/// assert_eq!(
///     apply_task_toggle(body, 0..3, true),
///     Err(DomainError::InvalidTaskMarkerRange { start: 0, end: 3 }),
/// );
/// # Ok::<(), DomainError>(())
/// ```
///
/// # Errors
///
/// - 범위가 본문을 벗어나거나 UTF-8 경계·체크박스 마커와 맞지 않으면 [`DomainError::InvalidTaskMarkerRange`]를 반환합니다.
pub fn apply_task_toggle(
    body: &str,
    marker_range: std::ops::Range<usize>,
    checked: bool,
) -> Result<String, DomainError> {
    todo!("구현 생략")
}
````

## 참고

- [The Rustdoc Book — Documentation tests](https://doc.rust-lang.org/rustdoc/write-documentation/documentation-tests.html)
- [The Rustdoc Book — Lints](https://doc.rust-lang.org/rustdoc/lints.html)
- [Clippy Documentation Lints](https://rust-lang.github.io/rust-clippy/master/index.html#doc_markdown)
