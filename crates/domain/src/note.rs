use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::color::StickyColor;
use crate::markdown::{self, ChecklistStats};
use crate::note_id::NoteId;
use crate::window::WindowBounds;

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

    /// 메모를 수정하거나 열 수 있는지 확인합니다.
    pub fn can_edit(&self) -> bool {
        !self.is_deleted()
    }

    /// 메모를 휴지통으로 이동할 수 있는지 확인합니다.
    pub fn can_soft_delete(&self) -> bool {
        !self.is_deleted()
    }

    /// 휴지통에 있는 메모를 복원할 수 있는지 확인합니다.
    pub fn can_restore(&self) -> bool {
        self.is_deleted()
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
    use super::*;

    #[test]
    fn active_note_allows_edit_and_soft_delete_even_when_closed() {
        let mut note = Note::new("", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        for is_open in [true, false] {
            note.is_open = is_open;
            assert!(note.can_edit());
            assert!(note.can_soft_delete());
            assert!(!note.can_restore());
        }
    }

    #[test]
    fn deleted_note_only_allows_restore_even_when_still_open() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut note = Note::new("", StickyColor::Mint, now);
        note.deleted_at = Some(now);
        for is_open in [false, true] {
            note.is_open = is_open;
            assert!(!note.can_edit());
            assert!(!note.can_soft_delete());
            assert!(note.can_restore());
        }
    }

    #[test]
    fn with_id_is_deterministic() {
        let id = NoteId::new();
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
