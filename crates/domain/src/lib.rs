//! [`Note`]의 상태 전이 조건과 마크다운 본문의 편집·요약·체크리스트 처리 규칙을 정의합니다.
//! [`clamp_bounds_to_monitors`]와 [`target_monitor_index`]로 창의 복원 위치와 대상 모니터를 결정합니다.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod color;
pub mod color_preset;
mod error;
pub mod markdown;
mod note;
mod note_id;
pub mod settings;
mod window;

pub use color::StickyColor;
pub use color_preset::{
    ColorPresetError, ColorPresetId, CustomColorPreset, MAX_COLOR_PRESET_NAME_CHARS, NoteColor,
};
pub use error::DomainError;
pub use markdown::blocks::{
    MarkdownBlock, handle_backspace_at_start, parse_blocks, serialize_blocks, split_block_on_enter,
    try_promote_paragraph,
};
pub use markdown::inline::{
    InlineFormat, InlineSpan, InlineStyle, ParsedInline, parse_inline, toggle_inline_format,
};
pub use markdown::{
    ChecklistStats, apply_task_toggle, checklist_stats, derive_preview, derive_title,
    toggle_checklist_line,
};
pub use note::{Note, NoteFilter, NotePatch};
pub use note_id::NoteId;
pub use settings::{AppSettings, BodyFontSize, ParseBodyFontSizeError};
pub use window::{
    DEFAULT_STICKY_HEIGHT, DEFAULT_STICKY_WIDTH, MIN_STICKY_HEIGHT, MIN_STICKY_WIDTH, MonitorRect,
    WindowBounds, clamp_bounds_to_monitors, target_monitor_index,
};

#[cfg(test)]
mod tests {
    use crate::color::StickyColor;
    use crate::note::Note;
    use crate::window::{WindowBounds, clamp_bounds_to_monitors};

    #[test]
    fn empty_note_can_be_restored_without_monitors() {
        let note = Note::new("", StickyColor::default(), time::OffsetDateTime::UNIX_EPOCH);
        assert_eq!(note.title(), "제목 없는 메모");
        assert_eq!(
            clamp_bounds_to_monitors(note.bounds, &[]),
            WindowBounds::default()
        );
    }
}
