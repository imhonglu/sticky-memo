//! SQLite 메모 저장소와 데이터 경로 결정, Markdown 내보내기 기능을 제공합니다.

#![forbid(unsafe_code)]

mod error;
mod export;
mod migrations;
mod paths;
mod repository;
mod sqlite;
mod sqlite_search;
#[cfg(test)]
mod test_temp_dir;

pub use error::StorageError;
pub use export::{export_note_markdown, export_notes_to_dir};
pub use paths::{AppDataPaths, StorageMode, resolve_data_paths};
pub use repository::NoteRepository;
pub use sqlite::SqliteNoteRepository;
#[cfg(test)]
pub(crate) use test_temp_dir::TestTempDir;
