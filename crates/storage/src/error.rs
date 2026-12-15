//! 메모 저장과 내보내기 과정에서 발생하는 오류를 정의합니다.

use sticky_memo_domain::{DomainError, NoteId};

/// [`crate::NoteRepository`] 작업과 경로 결정, 내보내기 과정에서 발생하는 오류를 구분합니다.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// `SQLite` 연결, 쿼리 실행 또는 열 값 읽기에 실패하면 원본 오류를 보존합니다.
    #[error("SQLite 오류: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// 저장된 메모 ID나 색상을 해석할 수 없으면 [`DomainError`]를 보존합니다.
    #[error(transparent)]
    Domain(#[from] DomainError),
    /// 경로 조회나 파일 입출력에 실패하면 운영체제의 오류를 보존합니다.
    #[error("파일 입출력 오류: {0}")]
    Io(#[from] std::io::Error),
    /// 미저장 복구 적용이 실패한 뒤 남은 복구 항목을 다시 기록하는 작업도 함께 실패했음을 보고합니다.
    #[error("복구 적용 실패({apply}) 후 남은 복구 파일 저장도 실패했습니다: {persist}")]
    RecoveryPersistFailed {
        /// 복구 항목을 저장소에 적용하지 못한 최초 오류를 보존합니다.
        #[source]
        apply: Box<Self>,
        /// 남은 복구 항목을 파일에 다시 기록하지 못한 입출력 오류를 보존합니다.
        persist: std::io::Error,
    },
    /// 시각을 `UTC`로 변환하거나 `RFC 3339` 형식으로 읽고 쓰지 못한 원인을 기록합니다.
    #[error("잘못된 시각 '{value}': {reason}")]
    InvalidTimestamp {
        /// 변환에 실패한 시각을 문자열로 보존합니다.
        value: String,
        /// 시각을 변환할 수 없는 이유를 설명합니다.
        reason: String,
    },
    /// 저장소가 지원하지 않는 스키마 버전을 보고합니다.
    #[error("지원하지 않는 스키마 버전입니다 (현재 {found}, 지원 {supported})")]
    UnsupportedSchemaVersion {
        /// 데이터베이스에서 읽은 `user_version` 값을 기록합니다.
        found: i64,
        /// 마이그레이션의 목표 스키마 버전을 기록합니다.
        supported: i64,
    },
    /// [`crate::SqliteNoteRepository::open`]이 요청한 저널 모드와 실제 모드의 차이를 보고합니다.
    #[error("저널 모드가 예상과 다릅니다 (예상 {expected}, 실제 {actual})")]
    UnexpectedJournalMode {
        /// 저장소가 요청한 저널 모드를 기록합니다.
        expected: &'static str,
        /// `SQLite`가 반환한 저널 모드를 기록합니다.
        actual: String,
    },
    /// [`crate::resolve_data_paths`]가 데이터 디렉터리를 결정할 수 없음을 보고합니다.
    #[error("데이터 디렉터리를 결정할 수 없습니다")]
    DataDirUnavailable,
    /// 변경하거나 영구 삭제할 메모가 없으면 요청한 [`NoteId`]를 보존합니다.
    #[error("메모를 찾을 수 없습니다: {0}")]
    NoteNotFound(NoteId),
    /// 휴지통에 있는 메모를 수정·재삭제하거나 휴지통 밖의 메모를 복원하려 하면 해당 [`NoteId`]를 보존합니다.
    #[error("현재 상태에서 요청한 작업을 수행할 수 없습니다: {0}")]
    InvalidNoteState(NoteId),
}
