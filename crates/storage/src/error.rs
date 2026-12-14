use sticky_memo_domain::{DomainError, NoteId};

/// 메모 저장소, 경로 결정 및 내보내기 작업의 오류를 나타냅니다.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("SQLite 오류: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("파일 입출력 오류: {0}")]
    Io(#[from] std::io::Error),
    #[error("잘못된 시각 '{0}'")]
    InvalidTimestamp(String),
    #[error("데이터 디렉터리를 결정할 수 없습니다")]
    DataDirUnavailable,
    #[error("메모를 찾을 수 없습니다: {0}")]
    NoteNotFound(NoteId),
}
