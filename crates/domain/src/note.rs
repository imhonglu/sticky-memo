use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{ChecklistStats, DomainError, StickyColor, WindowBounds, markdown};

/// UUID로 메모를 식별합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NoteId(Uuid);

impl NoteId {
    /// UUID v7을 사용해 새 메모 식별자를 생성합니다.
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }

    /// 메모 식별자의 UUID 참조를 반환합니다.
    pub fn as_uuid(&self) -> &Uuid {
        &self.0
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
            .map_err(|source| DomainError::InvalidNoteId {
                value: value.to_owned(),
                source,
            })
    }
}

/// 메모 본문과 창 상태, 생성·수정·삭제 시각을 보관합니다.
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
    /// 지정한 본문과 색상으로 열린 상태의 메모를 생성합니다.
    pub fn new(body: impl Into<String>, color: StickyColor, now: OffsetDateTime) -> Self {
        Self::with_id(NoteId::new(), body, color, now)
    }

    /// 지정한 식별자와 본문, 색상, 시각으로 열린 상태의 메모를 생성합니다.
    pub fn with_id(
        id: NoteId,
        body: impl Into<String>,
        color: StickyColor,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            id,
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

    /// 현재 본문에서 메모 제목을 추출합니다.
    pub fn title(&self) -> String {
        markdown::derive_title(&self.body)
    }

    /// 목록 미리보기는 최대 120자로 제한합니다.
    pub fn preview(&self) -> String {
        markdown::derive_preview(&self.body, 120)
    }

    /// 현재 본문의 체크리스트 진행 상황을 집계합니다.
    pub fn checklist_stats(&self) -> ChecklistStats {
        markdown::checklist_stats(&self.body)
    }

    /// 메모가 삭제 상태인지 확인합니다.
    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }
}

/// 메모 목록을 조회할 때 적용할 조건을 지정합니다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct NoteFilter {
    pub search: String,
    pub include_deleted: bool,
    pub only_open: bool,
    pub color: Option<StickyColor>,
}

/// 메모에서 변경할 필드만 지정합니다.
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
    use std::error::Error;

    use super::*;

    #[test]
    fn generated_ids_round_trip_as_v7() {
        let id = NoteId::new();
        assert_eq!(id.as_uuid().get_version_num(), 7);
        assert_eq!(id.to_string().parse(), Ok(id));
    }

    #[test]
    fn invalid_note_id_preserves_input_and_uuid_error() {
        for value in ["", "잘못된 ID"] {
            let error = value.parse::<NoteId>().unwrap_err();
            let source = Uuid::parse_str(value).unwrap_err();
            assert_eq!(
                error.source().and_then(|e| e.downcast_ref::<uuid::Error>()),
                Some(&source)
            );
            assert_eq!(
                error,
                DomainError::InvalidNoteId {
                    value: value.to_owned(),
                    source,
                }
            );
        }
    }

    #[test]
    fn with_id_is_deterministic() {
        let id = NoteId(Uuid::nil());
        let now = OffsetDateTime::UNIX_EPOCH;
        let note = Note::with_id(id, "본문", StickyColor::Mint, now);
        assert_eq!(note.id, id);
        assert_eq!(note, Note::with_id(id, "본문", StickyColor::Mint, now));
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
