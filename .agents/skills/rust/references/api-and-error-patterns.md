# Rust API·오류·안전 패턴 참고

공개 크레이트 계약, 오류 열거형, `unsafe` FFI RAII 래퍼, 테스트 임시 자원 정리를 구현할 때 참조합니다.

## 공개 타입과 변환 설계

- **수동 `Debug`**: 외부 핸들이 `Debug`를 구현하지 않아 파생할 수 없으면 민감 정보나 원시 포인터를 과도하게 노출하지 않는 수동 `fmt::Debug`를 구현합니다.
- **호출자 유연성**: 읽기 전용 매개변수는 `&Path`·`&str`을, 소유 저장이 필요한 매개변수는 `impl Into<String>` 등을 일관되게 선택합니다.
- **표준·크레이트 변환 우선**: 원시 오류나 식별자를 수동 문자열 포맷으로 바꾸기 전에 `From`·`TryFrom`·`AsRef`(예: `io::Error::from(win_err)`, `ElementId::from(uuid)`) 구현을 먼저 확인합니다.

## 오류 처리 경계 (`thiserror` vs `anyhow`)

- **라이브러리 크레이트**: 호출자가 분기하거나 원인을 보존할 수 있도록 `thiserror::Error` 열거형과 `#[from]` 변환을 정의합니다.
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
- **앱·프레임워크 경계**: 앱 조립·부팅 경로와 프레임워크 메서드가 `anyhow::Result`를 요구하는 경계에서는 `anyhow`와 `.context(...)`를 허용하고, UI 내부의 복구 가능한 실패는 구조화된 오류 종류와 `tracing::error!`로 처리합니다.
- **패닉 경계**: 외부 입력, 파일 I/O, OS API, DB 조회 실패는 모두 `Result`로 반환합니다.

## `unsafe` FFI 경계와 RAII 수명 관리

- 표준 라이브러리나 의존 크레이트(`windows::core::Owned`, `std::fs::File` 등)가 소유권과 자동 해제를 보장하는 RAII 타입을 제공하면 우선 사용합니다.
- 크레이트 기본 RAII가 없는 원시 핸들(레지스트리 키, 뮤텍스, 테스트용 임시 창 등)은 전용 래퍼 구조체로 감싸 `Drop`에서 결정적으로 해제합니다.
- `unsafe extern "system" fn`처럼 함수 자체가 `unsafe`인 경우, 함수 바깥에 `#[expect(unsafe_code, reason = "...")]`를 두고 내부 `unsafe {}` 블록에는 중복 `#[expect(unsafe_code)]` 대신 `// SAFETY:` 주석만 남겨 `unfulfilled_lint_expectations`를 방지합니다.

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

테스트 말미의 직접 삭제 호출은 중간 단언 실패 시 건너뛸 수 있습니다. `#[cfg(test)]` 전용 `Drop` 가드를 두면 정상 반환과 패닉 언와인딩 시 임시 디렉터리가 정리됩니다(`panic=abort`·강제 종료 제외).

```rust
#[cfg(test)]
struct TestTempDir(std::path::PathBuf);

#[cfg(test)]
impl Drop for TestTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
```
