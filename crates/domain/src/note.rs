//! 메모의 상태와 허용되는 작업, 목록 조회 조건과 부분 변경 항목을 정의합니다.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::color_preset::NoteColor;
use crate::markdown::{self, ChecklistStats};
use crate::note_id::NoteId;
use crate::window::WindowBounds;

/// 메모 본문과 창 상태, 생성·수정·삭제 시각을 보관합니다.
///
/// 편집·삭제·복원 가능 여부는 창의 열림 상태와 무관하게 [`Self::deleted_at`]으로 판단합니다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// 본문이 바뀌거나 휴지통에서 복원한 뒤에도 같은 메모를 식별합니다.
    pub id: NoteId,
    /// [`Self::title`]과 [`Self::preview`]의 원본인 마크다운 본문을 보관합니다.
    pub body: String,
    /// 메모에 선택한 내장 색상이나 사용자 지정 프리셋 식별자를 보관합니다.
    pub color: NoteColor,
    /// 스티키 창을 다른 창보다 항상 위에 표시할지 지정합니다.
    pub always_on_top: bool,
    /// 메모의 삭제 여부와 별개로 스티키 창의 열림 상태를 기록합니다.
    pub is_open: bool,
    /// 스티키 창을 다시 열 때 복원할 위치와 크기를 [`WindowBounds`]로 보관합니다.
    pub bounds: WindowBounds,
    /// 메모를 처음 생성한 시각을 기록하며 메모를 수정해도 이 값을 유지합니다.
    pub created_at: OffsetDateTime,
    /// 생성 시 [`Self::created_at`]과 같은 시각으로 초기화하고 본문이나 창 상태 등을 수정할 때 갱신합니다.
    pub updated_at: OffsetDateTime,
    /// 휴지통으로 이동한 시각을 기록하며 새 메모와 복원한 메모에는 `None`을 사용합니다.
    pub deleted_at: Option<OffsetDateTime>,
}

impl Note {
    /// [`NoteId::new`]로 식별자를 발급하고 지정한 본문과 색상으로 열린 메모를 생성합니다.
    ///
    /// 생성·수정 시각을 모두 `now`로 설정하고 기본 창 크기와 미지정 좌표를 사용합니다.
    /// 항상 위에 표시는 꺼진 상태로 시작합니다.
    ///
    /// # Examples
    ///
    /// ```
    /// # use sticky_memo_domain::{Note, StickyColor};
    /// # let now = time::OffsetDateTime::UNIX_EPOCH;
    /// let mut note = Note::new("# 장보기", StickyColor::Mint, now);
    /// assert_eq!(note.title(), "장보기");
    /// assert!(note.is_open && !note.always_on_top);
    /// assert!(note.can_edit() && note.can_soft_delete());
    /// assert!(!note.can_restore());
    ///
    /// note.deleted_at = Some(now);
    /// assert!(!note.can_edit() && !note.can_soft_delete());
    /// assert!(note.can_restore());
    ///
    /// note.deleted_at = None;
    /// assert!(note.can_edit() && note.can_soft_delete());
    /// assert!(!note.can_restore());
    /// ```
    pub fn new(body: impl Into<String>, color: impl Into<NoteColor>, now: OffsetDateTime) -> Self {
        Self::with_id(NoteId::new(), body, color, now)
    }

    /// 주어진 `id`를 그대로 사용하고 나머지 상태는 [`Self::new`]와 같은 규칙으로 초기화합니다.
    pub fn with_id(
        id: NoteId,
        body: impl Into<String>,
        color: impl Into<NoteColor>,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            body: body.into(),
            color: color.into(),
            always_on_top: false,
            is_open: true,
            bounds: WindowBounds::default(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }
    }

    /// 본문이 비어 있거나 공백과 줄바꿈만 있으면 `true`를 반환합니다.
    pub fn is_empty(&self) -> bool {
        self.body.trim().is_empty()
    }

    /// [`crate::derive_title`] 규칙에 따라 현재 본문에서 최대 48자의 제목을 추출합니다.
    pub fn title(&self) -> String {
        markdown::derive_title(&self.body)
    }

    /// [`crate::derive_preview`]로 제목 다음의 본문을 최대 120자로 요약합니다.
    pub fn preview(&self) -> String {
        markdown::derive_preview(&self.body, 120)
    }

    /// [`crate::checklist_stats`]로 현재 본문에서 코드 블록을 제외한 항목의 진행 상황을 집계합니다.
    pub fn checklist_stats(&self) -> ChecklistStats {
        markdown::checklist_stats(&self.body)
    }

    /// [`Self::deleted_at`]에 삭제 시각이 기록되어 있으면 `true`를 반환합니다.
    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// 창이 닫혀 있어도 휴지통에 없는 메모라면 편집과 열기를 허용합니다.
    pub fn can_edit(&self) -> bool {
        !self.is_deleted()
    }

    /// 아직 휴지통으로 이동하지 않은 메모에만 삭제를 허용합니다.
    pub fn can_soft_delete(&self) -> bool {
        !self.is_deleted()
    }

    /// [`Self::deleted_at`]에 삭제 시각이 남아 있을 때만 복원을 허용합니다.
    pub fn can_restore(&self) -> bool {
        self.is_deleted()
    }
}

/// 메모 목록을 조회할 때 함께 적용할 조건을 지정하며 기본적으로 휴지통의 메모만 제외합니다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct NoteFilter {
    /// 검색어의 앞뒤 공백을 제거한 뒤 검색어와 본문을 모두 [`str::to_lowercase()`]로
    /// 변환해 부분 일치 여부를 확인합니다. 전체 유니코드 케이스 폴딩은 적용하지 않습니다.
    /// 공백을 제거한 검색어가 비어 있으면 모든 본문과 일치합니다.
    pub search: String,
    /// `true`이면 휴지통에 있는 메모도 조회 대상에 포함합니다.
    pub include_deleted: bool,
    /// `true`이면 [`Note::is_open`]이 참인 메모로 결과를 제한합니다.
    pub only_open: bool,
    /// 지정한 색상의 메모만 조회하며 `None`이면 모든 색상을 허용합니다.
    pub color: Option<NoteColor>,
}

/// [`Note`]에서 변경할 필드만 지정하며 `None`인 필드는 기존 값을 유지합니다.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotePatch {
    /// 마크다운 본문 전체를 교체하며 빈 문자열을 지정하면 내용을 지웁니다.
    pub body: Option<String>,
    /// 기존 색상을 대체할 내장 색상이나 사용자 지정 프리셋을 지정합니다.
    pub color: Option<NoteColor>,
    /// `Some(false)`를 지정하면 항상 위에 표시를 해제합니다.
    pub always_on_top: Option<bool>,
    /// `Some(false)`를 지정하면 메모를 휴지통으로 이동하지 않고 창만 닫습니다.
    pub is_open: Option<bool>,
    /// 창 위치와 크기를 함께 교체하며 [`WindowBounds`] 안의 `None` 좌표는 기존 좌표를 지웁니다.
    pub bounds: Option<WindowBounds>,
}

#[cfg(test)]
mod tests {
    use std::fmt;

    use super::*;
    use crate::{ColorPresetId, StickyColor};

    #[test]
    fn custom_note_color_serializes_as_preset_reference() {
        let id = ColorPresetId::new();
        let now = OffsetDateTime::UNIX_EPOCH;
        let note = Note::new("본문", id, now);
        assert_eq!(note.color, NoteColor::Custom(id));
        assert_eq!(note, Note::with_id(note.id, "본문", note.color, now));
        let serialized = fmt::from_fn(|f| note.color.serialize(f)).to_string();
        assert_eq!(serialized, format!("custom:{id}"));
    }

    #[test]
    fn empty_note_ignores_whitespace_and_line_breaks() {
        let mut note = Note::new("", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        assert!(note.is_empty());
        note.body = " \t\r\n　".into();
        assert!(note.is_empty());
        note.body = " \n본문\t".into();
        assert!(!note.is_empty());
    }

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
