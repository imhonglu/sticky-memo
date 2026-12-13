#![forbid(unsafe_code)]

pub mod error;
pub mod export;
pub mod migrations;
pub mod paths;
pub mod sqlite;

use sticky_memo_domain::{Note, NoteFilter, NoteId, NotePatch};
use time::OffsetDateTime;

pub use error::StorageError;
pub use export::{export_note_markdown, export_notes_to_dir};
pub use paths::{AppDataPaths, StorageMode, resolve_data_paths, resolve_data_paths_with};
pub use sqlite::SqliteNoteRepository;

pub trait NoteRepository {
    fn list(&self, filter: &NoteFilter) -> Result<Vec<Note>, StorageError>;
    fn get(&self, id: NoteId) -> Result<Option<Note>, StorageError>;
    fn create(&self, note: &Note) -> Result<Note, StorageError>;
    fn update(
        &self,
        id: NoteId,
        patch: &NotePatch,
        now: OffsetDateTime,
    ) -> Result<Note, StorageError>;
    fn soft_delete(&self, id: NoteId, now: OffsetDateTime) -> Result<(), StorageError>;
    fn restore(&self, id: NoteId, now: OffsetDateTime) -> Result<Note, StorageError>;
    fn purge(&self, id: NoteId) -> Result<(), StorageError>;
}

#[cfg(test)]
fn temp_dir() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("sticky-memo-{}", NoteId::new()));
    std::fs::create_dir(&path).unwrap();
    path
}
