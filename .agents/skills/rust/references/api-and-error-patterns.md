# Rust API·오류·안전 패턴 참고

공개 크레이트 계약을 설계하거나 오류 열거형, `unsafe` FFI 래퍼, RAII 정리를 작성할 때 참조하는 패턴 모음입니다.

## 목차

- [공개 타입과 트레이트 설계 (C-COMMON-TRAITS, C-CONV)](#공개-타입과-트레이트-설계-c-common-traits-c-conv)
- [오류 처리 경계 (`thiserror` vs `anyhow`)](#오류-처리-경계-thiserror-vs-anyhow)
- [`unsafe` FFI 경계와 RAII 수명 관리 (`M-UNSAFE`)](#unsafe-ffi-경계와-raii-수명-관리-m-unsafe)
- [테스트 임시 자원 RAII 정리](#테스트-임시-자원-raii-정리)
- [`rustdoc` 참고](rustdoc.md)

## 공개 타입과 트레이트 설계 (C-COMMON-TRAITS, C-CONV)

- **모든 공개 타입은 `Debug`를 구현합니다 (`C-DEBUG`).**
  - 외부 핸들이 `Debug`를 구현하지 않아 파생할 수 없다면, 민감 정보나 원시 포인터를 과도하게 노출하지 않는 수동 `fmt::Debug`를 구현합니다.
- **변환 메서드 접두어를 비용과 소유권에 맞춥니다 (`C-CONV`).**
  - `as_str(&self) -> &str`: 무비용 대여
  - `to_markdown(&self) -> String`: 할당·직렬화 동반
  - `into_inner(self) -> Inner`: 소유권 이동
- **게터에 `get_`을 붙이지 않습니다 (`C-GETTER`).**
  - 필드·속성 접근은 `items(&self)`, `title(&self)`, `is_active(self)`처럼 명사·술어로 짓습니다.
  - 키·인덱스로 단일 항목을 조회하는 리포지토리/컬렉션 메서드(`get(&self, id) -> Result<Option<T>, E>`)만 `get`을 사용합니다.
- **호출자 유연성**: 읽기 전용 경로·문자열 매개변수는 `&Path`, `&str`, `impl Into<String>`(소유 저장 시)을 일관되게 선택합니다.
- **표준·크레이트 변환 우선**: 원시 오류나 식별자를 수동 문자열 포맷으로 바꾸기 전에 `From`·`TryFrom`·`AsRef` 등 기존 구현(예: `io::Error::from(win_err)`, `ElementId::from(uuid)`)이 있는지 먼저 확인합니다.

## 오류 처리 경계 (`thiserror` vs `anyhow`)

- **라이브러리 크레이트**: 호출자가 분기하거나 문맥을 보존할 수 있도록 `thiserror::Error` 열거형을 정의하고 하위 오류는 `#[from]`으로 변환합니다(`M-FROM-ERROR`).
  ```rust
  use thiserror::Error;

  #[derive(Debug, Error)]
  pub enum RepoError {
      #[error("데이터베이스 오류: {0}")]
      Db(#[from] rusqlite::Error),
      #[error("항목을 찾을 수 없습니다: {0}")]
      NotFound(ItemId),
  }
  ```
- **바이너리 앱 경계**: 최상위 실행 경로에서만 `anyhow::Result`와 `.context("...")`를 사용하고, UI 내부 복구 가능 실패는 구조화된 오류 종류와 `tracing::error!`로 처리합니다.
- **패닉 경계 (`M-PANIC-IS-STOP`)**: 외부 입력, 파일 I/O, OS API, DB 조회 실패는 모두 `Result`로 반환합니다.

## `unsafe` FFI 경계와 RAII 수명 관리 (`M-UNSAFE`)

- **기존 RAII 타입 우선**: 표준 라이브러리나 이미 사용 중인 의존 크레이트(`windows::core::Owned`, `std::fs::File` 등)가 소유권과 자동 해제를 보장하는 타입을 제공하면 우선 사용합니다.
- OS FFI 호출은 전용 플랫폼 크레이트나 `#[cfg(target_os = "...")]` 모듈로 격리합니다.
- 크레이트 기본 RAII가 없는 원시 핸들(레지스트리 키, 뮤텍스, 커스텀 리소스 등)은 전용 래퍼 구조체로 감싸 `Drop`에서 결정적으로 해제합니다.
- `unsafe extern "system" fn`처럼 함수 자체가 `unsafe`인 경우, 함수 바깥에 `#[expect(unsafe_code, reason = "...")]`를 두고 내부 `unsafe {}` 블록에는 중복 `#[expect(unsafe_code)]` 대신 `// SAFETY:` 주석만 기재해 `unfulfilled_lint_expectations`를 방지합니다.

```rust
struct OwnedKey(HKEY);

impl Drop for OwnedKey {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "Win32 FFI: 열린 레지스트리 키 해제")]
        // SAFETY: 성공적으로 연 유효한 HKEY만 소유하며 Drop에서 정확히 한 번 닫습니다.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
```

## 테스트 임시 자원 RAII 정리

테스트 말미에 `fs::remove_dir_all(dir)`을 직접 호출하면 중간 단언 실패 시 임시 디렉터리가 남습니다. `tempfile` 같은 의존성을 도입하지 않는 경량 크레이트에서는 `#[cfg(test)]` 전용 가드를 두면 패닉·실패 여부와 무관하게 정리됩니다.

```rust
#[cfg(test)]
pub(crate) struct TestTempDir(std::path::PathBuf);

#[cfg(test)]
impl Drop for TestTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
```

## `rustdoc` 작성

`//!`/`///` 구조, 표준 절(`# Examples`·`# Errors`·`# Panics`·`# Safety`), intra-doc 링크, doctest 작성 규칙은 [`rustdoc` 문법·doctest 참고](rustdoc.md)를 따릅니다.
