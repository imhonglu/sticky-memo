#![warn(missing_docs)]
#![forbid(unsafe_code)]

//! `SQLite` 메모 저장소와 데이터 경로 결정, 마크다운 내보내기 기능을 제공합니다.
//!
//! [`resolve_data_paths`]로 결정한 경로에서 [`SqliteNoteRepository::open`]으로 저장소를 열고
//! [`NoteRepository`]로 메모를, [`ColorPresetRepository`]로 사용자 지정 색상 프리셋을,
//! [`SettingsRepository`]로 앱 설정을 관리합니다.
//! [`export_notes_to_dir`]로 메모를 `.md` 파일로 내보냅니다.
//! [`save_unsaved_recovery`]로 저장에 실패한 변경을 기록하고 [`apply_unsaved_recovery`]로 복구합니다.
//! [`save_note_attachment`]로 이미지 첨부 파일을 저장하고 [`resolve_local_note_attachment_path`]로 표시할 파일을 찾습니다.

mod attachments;
mod error;
mod export;
mod migrations;
mod paths;
mod recovery;
mod repository;
mod sqlite;
#[cfg(test)]
mod test_temp_dir;

pub use attachments::{
    ATTACHMENT_URI_PREFIX, AttachmentError, AttachmentFormat, MAX_ATTACHMENT_BYTES,
    delete_note_attachment, purge_note_attachments, resolve_local_note_attachment_path,
    resolve_note_attachment_path, save_note_attachment,
};
pub use error::StorageError;
pub use export::{export_note_markdown, export_notes_to_dir};
pub use paths::{AppDataPaths, StorageMode, resolve_data_paths};
pub use recovery::{
    RecoveryReport, UnsavedNoteRecovery, apply_unsaved_recovery, save_unsaved_recovery,
};
pub use repository::{ColorPresetRepository, NoteRepository, SettingsRepository};
pub use sqlite::SqliteNoteRepository;
