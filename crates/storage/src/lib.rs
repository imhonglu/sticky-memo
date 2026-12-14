//! SQLite 메모 저장소와 데이터 경로 결정, Markdown 내보내기 기능을 제공합니다.

#![forbid(unsafe_code)]

mod error;
mod export;
mod migrations;
mod paths;
mod sqlite;

#[cfg(test)]
use std::path::{Path, PathBuf};

use time::OffsetDateTime;

use sticky_memo_domain::{Note, NoteFilter, NoteId, NotePatch};

pub use error::StorageError;
pub use export::{export_note_markdown, export_notes_to_dir};
pub use paths::{AppDataPaths, StorageMode, resolve_data_paths};
pub use sqlite::SqliteNoteRepository;

/// 메모의 조회, 저장, 삭제 및 복원 작업을 정의합니다.
pub trait NoteRepository {
    /// 필터에 맞는 메모를 최근 수정 순으로 반환합니다.
    ///
    /// # Errors
    ///
    /// 조회 또는 저장된 값의 변환에 실패하면 [`StorageError`]를 반환합니다.
    fn list(&self, filter: &NoteFilter) -> Result<Vec<Note>, StorageError>;

    /// ID로 메모를 조회하고 일치하는 메모가 없으면 `None`을 반환합니다.
    ///
    /// # Errors
    ///
    /// 조회 또는 저장된 값의 변환에 실패하면 [`StorageError`]를 반환합니다.
    fn get(&self, id: NoteId) -> Result<Option<Note>, StorageError>;

    /// 새 메모를 저장하고 저장된 메모를 반환합니다.
    ///
    /// # Errors
    ///
    /// ID가 중복되거나 메모를 저장하지 못하면 [`StorageError`]를 반환합니다.
    fn create(&self, note: &Note) -> Result<Note, StorageError>;

    /// 지정한 필드와 수정 시각을 갱신하고 변경된 메모를 반환합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없거나 변경 사항의 저장 또는 조회에 실패하면 [`StorageError`]를 반환합니다.
    fn update(
        &self,
        id: NoteId,
        patch: &NotePatch,
        now: OffsetDateTime,
    ) -> Result<Note, StorageError>;

    /// 메모를 닫고 휴지통으로 이동합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없거나 삭제 상태를 저장하지 못하면 [`StorageError`]를 반환합니다.
    fn soft_delete(&self, id: NoteId, now: OffsetDateTime) -> Result<(), StorageError>;

    /// 휴지통에서 메모를 복원하고 열린 상태로 반환합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없거나 복원 또는 조회에 실패하면 [`StorageError`]를 반환합니다.
    fn restore(&self, id: NoteId, now: OffsetDateTime) -> Result<Note, StorageError>;

    /// 메모를 영구 삭제합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없거나 삭제에 실패하면 [`StorageError`]를 반환합니다.
    fn purge(&self, id: NoteId) -> Result<(), StorageError>;
}

#[cfg(test)]
#[derive(Debug)]
pub(crate) struct TestTempDir(PathBuf);

#[cfg(test)]
impl TestTempDir {
    pub(crate) fn new() -> Self {
        let path = std::env::temp_dir().join(format!("sticky-memo-{}", NoteId::new()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
impl Drop for TestTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
