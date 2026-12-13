use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{ChecklistStats, DomainError, StickyColor, WindowBounds, markdown};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NoteId(Uuid);

impl NoteId {
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl Default for NoteId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for NoteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for NoteId {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(value)
            .map(Self)
            .map_err(|_| DomainError::InvalidNoteId(value.to_owned()))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub body: String,
    pub color: StickyColor,
    pub always_on_top: bool,
    pub is_open: bool,
    pub bounds: WindowBounds,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub deleted_at: Option<OffsetDateTime>,
}

impl Note {
    pub fn new(body: impl Into<String>, color: StickyColor, now: OffsetDateTime) -> Self {
        Self {
            id: NoteId::new(),
            body: body.into(),
            color,
            always_on_top: false,
            is_open: true,
            bounds: WindowBounds::default(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }
    }

    pub fn title(&self) -> String {
        markdown::derive_title(&self.body)
    }

    /// 목록 미리보기는 최대 120자로 제한한다.
    pub fn preview(&self) -> String {
        markdown::derive_preview(&self.body, 120)
    }

    pub fn checklist_stats(&self) -> ChecklistStats {
        markdown::checklist_stats(&self.body)
    }

    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoteFilter {
    pub search: String,
    pub include_deleted: bool,
    pub only_open: bool,
    pub color: Option<StickyColor>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotePatch {
    pub body: Option<String>,
    pub color: Option<StickyColor>,
    pub always_on_top: Option<bool>,
    pub is_open: Option<bool>,
    pub bounds: Option<WindowBounds>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_round_trip_as_v7() {
        let id = NoteId::new();
        assert_eq!(id.as_uuid().get_version_num(), 7);
        assert_eq!(id.to_string().parse(), Ok(id));
        assert_eq!(
            "".parse::<NoteId>(),
            Err(DomainError::InvalidNoteId(String::new()))
        );
    }

    #[test]
    fn note_uses_supplied_time_and_current_body() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut note = Note::new("# 회의\n- [x] 준비", StickyColor::Mint, now);
        assert_eq!((note.created_at, note.updated_at), (now, now));
        assert!(note.is_open && !note.always_on_top && !note.is_deleted());
        assert_eq!(note.title(), "회의");
        assert_eq!(note.checklist_stats().completed, 1);
        note.body = "제목\n내용".into();
        assert_eq!(note.preview(), "내용");
        note.deleted_at = Some(now);
        assert!(note.is_deleted());
    }
}
