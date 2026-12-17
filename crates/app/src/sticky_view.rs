//! 메모 창의 블록·원문 편집기, 저장 타이머를 조율합니다.

mod attachments;
mod color_popover;
mod editor;
mod format_bar;
mod header;
mod persistence;
mod save;
mod status;
mod wysiwyg;

use std::fmt;

use gpui_kit::{
    Entity, FocusHandle, Subscription, Task, Window,
    base::input::{Paste, Textarea, TextareaState},
    div,
    prelude::*,
    px,
};

use sticky_memo_domain::{InlineFormat, Note, NoteId, derive_title};

pub(crate) use self::save::PendingEdit;
use self::{
    format_bar::FontPicker, save::EditorSaveState, status::ActionError, wysiwyg::WysiwygEditor,
};
use crate::{
    app_state::AppStore,
    shortcuts::{
        NewStickyNote, ShowNoteList, ToggleAlwaysOnTop, ToggleBold, ToggleItalic, TogglePreview,
        ToggleUnderline,
    },
    theme::{self, sticky_editor_style, typography},
};

fn sticky_window_title(title: &str) -> String {
    format!("{title} - Sticky Memo")
}

/// 개별 메모의 블록 편집과 마크다운 원문 편집을 담당합니다.
pub(crate) struct StickyNoteView {
    store: Entity<AppStore>,
    note_id: NoteId,
    last_window_title: String,
    editor: Entity<TextareaState>,
    color_editor: color_popover::ColorEditorState,
    focus: FocusHandle,
    wysiwyg: WysiwygEditor,
    raw_mode: bool,
    font_picker: FontPicker,
    save_state: EditorSaveState,
    body_task: Option<Task<()>>,
    bounds_task: Option<Task<()>>,
    action_error: Option<ActionError>,
    _subscriptions: Vec<Subscription>,
}

impl fmt::Debug for StickyNoteView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StickyNoteView")
            .field("note_id", &self.note_id)
            .field("raw_mode", &self.raw_mode)
            .finish_non_exhaustive()
    }
}

impl StickyNoteView {
    /// 편집기 변경과 창 이동을 관찰하고 닫기 전에 본문을 저장합니다.
    pub(crate) fn new(
        store: Entity<AppStore>,
        note_id: NoteId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let note_title = store
            .read(cx)
            .note(note_id)
            .map_or_else(|| derive_title(""), Note::title);
        let title = sticky_window_title(&note_title);
        window.set_window_title(&title);
        let body = store
            .read(cx)
            .note(note_id)
            .map_or("", |note| note.body.as_str())
            .to_owned();
        let (wysiwyg, [block_edits, composition]) = WysiwygEditor::new(&body, window, cx);
        let (editor, edits) = Self::new_editor(body, window, cx);
        let (font_picker, font_changes) = FontPicker::new(window, cx);
        let color_editor = color_popover::ColorEditorState::new(window, cx);
        let changes = cx.observe(&store, |_, _, cx| cx.notify());
        let appearance = window.observe_window_appearance(theme::sync_system_appearance_if_changed);
        let moved = cx.observe_window_bounds(window, Self::schedule_bounds_save);
        let closing = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            closing
                .update(cx, |this, cx| this.close(window, cx))
                .unwrap_or(true)
        });
        Self {
            store,
            note_id,
            last_window_title: title,
            editor,
            color_editor,
            focus: cx.focus_handle(),
            wysiwyg,
            raw_mode: false,
            font_picker,
            save_state: EditorSaveState::default(),
            body_task: None,
            bounds_task: None,
            action_error: None,
            _subscriptions: vec![
                edits,
                block_edits,
                composition,
                font_changes,
                changes,
                appearance,
                moved,
            ],
        }
    }

    fn new_note(&self, cx: &mut Context<'_, Self>) {
        self.store.update(cx, |store, cx| {
            if let Some(note) = store.note(self.note_id) {
                store.create_and_open_note(note.color, cx);
            }
        });
    }

    fn open_note_list(&self, cx: &mut Context<'_, Self>) {
        self.store.update(cx, AppStore::open_or_focus_hub);
    }
}

#[cfg(test)]
impl StickyNoteView {
    pub(crate) fn blocks(&self) -> Option<&[sticky_memo_domain::MarkdownBlock]> {
        (!self.raw_mode).then_some(&self.wysiwyg.blocks)
    }

    pub(crate) fn input(&self) -> &Entity<TextareaState> {
        if self.raw_mode {
            &self.editor
        } else {
            &self.wysiwyg.block_input
        }
    }
}

impl Render for StickyNoteView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let Some(note) = store.note(self.note_id) else {
            return div();
        };
        let title = sticky_window_title(&note.title());
        if title != self.last_window_title {
            window.set_window_title(&title);
            self.last_window_title = title;
        }
        let theme = theme::resolve_sticky_theme(note.color, store.color_presets());
        let stats = note.checklist_stats();
        let header = self.header(&theme, note.color, store.effective_pinned(note), cx);
        let settings = self.store.read(cx).settings().clone();
        let scale = typography::body_scale(settings.body_font_size);
        let body = div()
            .flex_1()
            .min_h_0()
            .on_action(cx.listener(|this, _: &ToggleBold, window, cx| {
                this.apply_inline_format(InlineFormat::Bold, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleItalic, window, cx| {
                this.apply_inline_format(InlineFormat::Italic, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleUnderline, window, cx| {
                this.apply_inline_format(InlineFormat::Underline, window, cx);
            }))
            .bg(theme.background)
            .text_size(px(scale.size))
            .line_height(px(scale.line_height))
            .font_weight(scale.weight)
            .when_some(settings.body_font_family.clone(), Styled::font_family)
            .text_color(theme.text);
        let body = if self.raw_mode {
            self.editor.update(cx, |editor, _| {
                editor.set_editor_style(sticky_editor_style(&theme));
            });
            body.child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(Textarea::new(&self.editor)),
            )
            .into_any_element()
        } else {
            self.wysiwyg_body(body, &theme, settings.body_font_size, cx)
        };
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if this.try_paste_image(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|this, _: &NewStickyNote, _, cx| this.new_note(cx)))
            .on_action(cx.listener(|this, _: &ShowNoteList, _, cx| this.open_note_list(cx)))
            .on_action(
                cx.listener(|this, _: &TogglePreview, window, cx| this.toggle_preview(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ToggleAlwaysOnTop, window, cx| this.toggle_pin(window, cx)),
            )
            .bg(theme.background)
            .text_color(theme.text)
            .child(header)
            .child(body)
            .child(self.format_bar(&theme, &settings, cx));
        self.with_status(root, &theme, stats, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::sticky_window_title;

    #[test]
    fn window_title_includes_note_title_and_app_name() {
        assert_eq!(sticky_window_title("장보기"), "장보기 - Sticky Memo");
        assert_eq!(
            sticky_window_title("제목 없는 메모"),
            "제목 없는 메모 - Sticky Memo"
        );
    }
}
