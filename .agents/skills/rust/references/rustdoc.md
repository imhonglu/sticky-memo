# `rustdoc` 문법·doctest 참고

Rust 표준 툴체인에 내장된 `rustdoc`(`cargo doc` + `cargo test --doc`)과 `rustc`·Clippy 문서 린트를 활용해 신뢰할 수 있는 API 계약 문서를 유지하는 규약입니다. `[workspace.lints.rustdoc]` 설정 정본은 [워크스페이스·린트 구성](workspace-and-lints.md)을 따릅니다.

## 목차

- [주석 위치와 표준 절 순서](#주석-위치와-표준-절-순서)
- [intra-doc 링크와 문서 속성](#intra-doc-링크와-문서-속성)
- [실행 가능한 예제(doctest)와 `nextest` 주의](#실행-가능한-예제doctest와-nextest-주의)
- [문서 린트 범위와 검증 명령](#문서-린트-범위와-검증-명령)
- [TSDoc 대응 요약](#tsdoc-대응-요약)
- [완전한 작성 예제](#완전한-작성-예제)
- [참고](#참고)

## 주석 위치와 표준 절 순서

- **모듈·크레이트 요약(`//!`)**: `src/lib.rs`와 책임이 독립된 모듈 상단에 역할과 경계를 1~2문장으로 요약합니다.
- **공개 항목(`///`)**: 외부에 공개된 타입, 트레이트, 함수, 메서드, 구조체 필드, 열거형 변형 바로 위에 목적을 1문장으로 요약합니다(`missing_docs` 대응).
- **표준 절 순서 (RFC 505 / RFC 1574)**: 요약 첫 문장 → 상세 동작·불변식 → 아래 표준 절 순서로 작성합니다.

| 표준 절 | 필수 대상 | 적을 내용 |
| --- | --- | --- |
| `# Examples` | 핵심 도메인·라이브러리 공개 API | 대표 사용례와 기대 결과를 단언으로 검증하는 실행 가능한 Rust 코드 블록(단일 예제라도 복수형 `# Examples` 사용) |
| `# Errors` | `Result`를 반환하는 공개 함수·메서드 | `Err` 변형별 발생 조건을 intra-doc 링크(예: ``[`RangeError::OutOfBounds`]``)와 함께 명시 |
| `# Panics` | 패닉 가능성이 있는 공개 함수 | 패닉이 발생하는 전제 조건을 명시(가능하면 `Result` 반환으로 대체) |
| `# Safety` | `unsafe fn` | 호출자가 미정의 동작(UB)을 피하기 위해 보장해야 할 모든 전제 조건 |

코드에서 자명한 필드명·타입 반복("id를 반환합니다")은 피하고, 단위(논리/물리 좌표·밀리초·UTF-8 바이트 오프셋), 경계값, 상태 전이 조건, 실패 후 보존 상태를 적습니다.

## intra-doc 링크와 문서 속성

- **항목 참조**: 같은 스코프의 항목은 ``[`Note`]``, 메서드는 ``[`NoteRepository::update`]``, 열거형 변형은 ``[`Color::Yellow`]``처럼 백틱과 대괄호로 감쌉니다.
- **이름 모호성 해소**: 같은 이름의 매크로·함수·타입이 겹치면 ``[`fn@foo`]``, ``[`struct@Foo`]``, ``[`mod@theme`]``처럼 네임스페이스 접두어를 붙입니다.
- **검색 별칭(`#[doc(alias = "...")]`)**: 사용자가 검색할 만한 기술 용어·OS API명(`#[doc(alias = "FTS5")]`, `#[doc(alias = "HWND_TOPMOST")]`)이 있는 핵심 공개 항목에만 선별적으로 부여합니다.
- **접근 제어와 문서 노출 구분**: `#[doc(hidden)]`은 HTML 문서에서만 숨길 뿐 외부 호출을 차단하지 않습니다. 접근 차단은 `pub(crate)` 등 Rust 가시성으로 처리하고, `#[doc(hidden)]`은 매크로 확장 보조 항목 등 불가피한 경우에만 사용합니다.
- **재수출 인라인**: 비공개 모듈의 항목을 `pub use`로 재수출하면 `rustdoc`이 기본적으로 인라인하므로 일괄 `#[doc(inline)]`은 불필요합니다. 공개 모듈에서 재수출한 항목을 루트에 펼칠 때만 선별 사용합니다.
- **코드 식별자 백틱(`clippy::doc_markdown`)**: 주석 문장 안의 `snake_case`, `UpperCamelCase`, 경로(`crate::foo`), OS 상수(`HWND_TOPMOST`)는 백틱으로 감쌉니다. 고유명사 예외는 `clippy.toml`의 `doc-valid-idents`에 등록합니다.

## 실행 가능한 예제(doctest)와 `nextest` 주의

`rustdoc`은 `///`와 `//!` 안의 기본 코드 블록(```` ``` ```` 또는 ```` ```rust ````)을 자동으로 컴파일하고 실행합니다.

- **준비 코드 숨기기 (`# `)**: 줄 앞에 `# `을 붙이면 HTML 문서에서는 숨겨지지만 doctest 실행 시에는 포함됩니다. 오류 전파 예제에서는 마지막 줄에 `# Ok::<(), MyError>(())`를 숨겨 `?`를 사용할 수 있습니다.
- **코드 펜스 속성**:

| 속성 | 동작 | 사용 시점 |
| --- | --- | --- |
| 기본(무속성) / `rust` | 컴파일 + 실행 | 순수 도메인·인메모리 저장소·순수 경로 계산 등 부작용 없는 모든 예제(권장 기본값) |
| `rust,no_run` | 컴파일만 검증, 실행 생략 | OS 창 생성, Win32 FFI, 파일시스템/레지스트리 변경처럼 실제 부작용이 있는 예제 |
| `rust,should_panic` | 패닉 발생을 기대 | `# Panics` 절의 패닉 계약 검증 |
| `rust,compile_fail` | 컴파일 실패를 기대 | 타입 안전성·소유권 차단 불변식 검증 |
| `text` / `sql` / `toml` | doctest 제외 | Rust 코드가 아닌 다이어그램·SQL·설정 블록 |

- **`no_run` 남용 금지**: 파일시스템·OS 부작용이 없는 순수 호출은 `no_run`을 붙이지 않고 실제 `assert_eq!` 단언으로 실행 검증합니다.
- **`cargo nextest` 한계 주의**: `cargo nextest`는 설계상 doctest를 실행하지 않습니다. 워크스페이스에 `# Examples` doctest가 있으면 **`cargo nextest run`과 별도로 `cargo test --locked --workspace --doc`을 CI와 로컬 검증 태스크에 반드시 함께 연결**합니다.
- **바이너리 크레이트 제약**: `rustdoc` doctest는 라이브러리 크레이트(`src/lib.rs`)에서만 실행됩니다. 실행 가능한 예제는 라이브러리 크레이트에 둡니다.

## 문서 린트 범위와 검증 명령

- `missing_docs`는 크레이트 외부에서 도달 가능한 공개(`pub`) 항목만 검사하며 비공개·`pub(crate)` 내부 뷰나 상수에는 적용되지 않습니다. 라이브러리 크레이트(`src/lib.rs`) 상단에 `#![warn(missing_docs)]`를 선언해 공개 API 계약을 검증합니다.
- `[workspace.lints.rustdoc]`(`broken_intra_doc_links`, `private_intra_doc_links`, `bare_urls`, `redundant_explicit_links`, `missing_crate_level_docs`, `private_doc_tests`, `unescaped_backticks`)과 Clippy `pedantic` 문서 린트 구성은 [워크스페이스·린트 구성](workspace-and-lints.md)을 따릅니다.

```sh
# 1. 공개 API 문서 빌드 및 경고 차단 (깨진 링크·잘못된 URL·missing_docs 포함)
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps

# 2. 라이브러리 크레이트 doctest 실행 (cargo nextest가 실행하지 않는 영역)
cargo test --locked --workspace --doc

# 3. 필요 시 크레이트 내부(pub(crate)) 문서 링크까지 점검
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --document-private-items
```

## TSDoc 대응 요약

| TSDoc (TypeScript) | `rustdoc` (Rust 내장) | 핵심 차이 |
| --- | --- | --- |
| `@packageDocumentation` / `/** */` | `//!` / `///` | CommonMark 전체 지원, `include_str!` 연동 가능 |
| `{@link Symbol}` | ``[`Symbol`]``, ``[`Type::method`]`` | `cargo doc` 빌드 시 깨진 링크를 컴파일러 수준으로 검출 |
| `@param` / `@returns` | 요약·본문에 자연 서술 | 타입 시그니처 반복 대신 단위·제약·불변식 설명 |
| `@throws` / `@example` | `# Errors`·`# Panics` / `# Examples` | Clippy 누락 검출과 실제 컴파일·실행되는 doctest 제공 |
| `@deprecated` / `@internal` | `#[deprecated]` / `pub(crate)` | 가시성으로 접근 제어(`#[doc(hidden)]`은 문서 숨김 전용) |

## 완전한 작성 예제

````rust
use std::ops::Range;

/// 지정한 범위가 유효하지 않을 때 반환하는 오류입니다.
#[derive(Debug, PartialEq, Eq)]
pub enum RangeError {
    /// 범위가 문자열 길이를 벗어나거나 UTF-8 문자 경계가 아닙니다.
    OutOfBounds,
    /// 지정한 범위가 기대한 체크박스 토큰이 아닙니다.
    NotACheckbox,
}

/// 지정한 UTF-8 바이트 범위(`range`)의 체크박스 상태를 반전한 새 문자열을 반환합니다.
///
/// 대상 범위의 `[ ]`를 `[x]`로, `[x]` 또는 `[X]`를 `[ ]`로 바꿉니다.
///
/// # Examples
///
/// ```
/// # use std::ops::Range;
/// # #[derive(Debug, PartialEq, Eq)]
/// # enum RangeError { OutOfBounds, NotACheckbox }
/// # fn toggle_checkbox(body: &str, range: Range<usize>) -> Result<String, RangeError> {
/// #     let token = body.get(range.clone()).ok_or(RangeError::OutOfBounds)?;
/// #     let replacement = match token {
/// #         "[ ]" => "[x]",
/// #         "[x]" | "[X]" => "[ ]",
/// #         _ => return Err(RangeError::NotACheckbox),
/// #     };
/// #     let mut out = String::with_capacity(body.len());
/// #     out.push_str(&body[..range.start]);
/// #     out.push_str(replacement);
/// #     out.push_str(&body[range.end..]);
/// #     Ok(out)
/// # }
/// let body = "- [ ] 우유 사기\n";
/// let updated = toggle_checkbox(body, 2..5)?;
/// assert_eq!(updated, "- [x] 우유 사기\n");
/// assert_eq!(toggle_checkbox(body, 0..3), Err(RangeError::NotACheckbox));
/// # Ok::<(), RangeError>(())
/// ```
///
/// # Errors
///
/// - `range`가 `body` 길이를 벗어나거나 UTF-8 문자 경계가 아니면 [`RangeError::OutOfBounds`]를 반환합니다.
/// - `range`가 `[ ]`, `[x]`, `[X]` 토큰이 아니면 [`RangeError::NotACheckbox`]를 반환합니다.
pub fn toggle_checkbox(body: &str, range: Range<usize>) -> Result<String, RangeError> {
    let token = body.get(range.clone()).ok_or(RangeError::OutOfBounds)?;
    let replacement = match token {
        "[ ]" => "[x]",
        "[x]" | "[X]" => "[ ]",
        _ => return Err(RangeError::NotACheckbox),
    };
    let mut out = String::with_capacity(body.len());
    out.push_str(&body[..range.start]);
    out.push_str(replacement);
    out.push_str(&body[range.end..]);
    Ok(out)
}
````

## 참고

- [The Rustdoc Book — Documentation tests](https://doc.rust-lang.org/rustdoc/write-documentation/documentation-tests.html)
- [The Rustdoc Book — Lints](https://doc.rust-lang.org/rustdoc/lints.html)
- [Rust API Guidelines — Documentation (`C-LINK`, `C-FAILURE`, `C-EXAMPLE`)](https://rust-lang.github.io/api-guidelines/documentation.html)
- [Clippy Documentation Lints](https://rust-lang.github.io/rust-clippy/master/index.html#doc_markdown)
- [cargo-nextest — Doctests](https://nexte.st/docs/features/doctests/)
