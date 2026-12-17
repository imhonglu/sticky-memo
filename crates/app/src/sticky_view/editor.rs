//! 블록 편집과 마크다운 원문 편집 사이의 본문, 선택 범위와 저장을 관리합니다.

use std::rc::Rc;

use gpui_kit::{
    App, AppContext as _, Context, Edges, Entity, Subscription, Window,
    base::input::{Copy, Cut, InputEvent, Paste, SelectAll, TextareaState},
    component::native_menu::NativeMenu,
    px,
};

use sticky_memo_domain::{InlineFormat, MarkdownBlock, serialize_blocks, toggle_inline_format};

use super::{StickyNoteView, save::preview_target, status::ActionError};
use crate::theme::layout;

fn blocks_are_empty(blocks: &[MarkdownBlock]) -> bool {
    blocks.iter().all(|block| match block {
        MarkdownBlock::Paragraph { text } | MarkdownBlock::Raw { markdown: text } => {
            text.trim().is_empty()
        }
        // 내용이 없어도 마크다운 기호가 남습니다.
        MarkdownBlock::Heading { .. }
        | MarkdownBlock::Checklist { .. }
        | MarkdownBlock::BulletList { .. }
        | MarkdownBlock::OrderedList { .. }
        | MarkdownBlock::Blockquote { .. }
        | MarkdownBlock::CodeBlock { .. }
        | MarkdownBlock::Divider
        | MarkdownBlock::Image { .. } => false,
    })
}

/// 두 편집기에서 동일한 네이티브 메뉴와 클립보드 동작을 제공합니다.
pub(super) fn textarea(window: &mut Window, cx: &mut Context<'_, TextareaState>) -> TextareaState {
    let mut editor = TextareaState::new(window, cx);
    editor.on_context_menu(Rc::new(|_, capabilities, position, window, cx| {
        let editable = !capabilities.is_disabled() && !capabilities.is_readonly();
        let copyable = capabilities.is_copyable();
        NativeMenu::new()
            .menu_with_disabled("잘라내기", !editable || !copyable, Box::new(Cut))
            .menu_with_disabled("복사", !copyable, Box::new(Copy))
            .menu_with_disabled("붙여넣기", !editable, Box::new(Paste))
            .separator()
            .menu("전체 선택", Box::new(SelectAll))
            .show(position, window, cx);
    }));
    editor
}

impl StickyNoteView {
    pub(super) fn new_editor(
        body: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> (Entity<TextareaState>, Subscription) {
        let editor = cx.new(|cx| {
            let mut editor = textarea(window, cx);
            editor.set_editor_paddings(Edges {
                top: px(layout::STICKY_BODY_Y),
                right: px(layout::STICKY_BODY_X),
                bottom: px(layout::STICKY_BODY_Y),
                left: px(layout::STICKY_BODY_X),
            });
            editor.placeholder("메모를 입력하세요").default_value(body)
        });
        let edits = cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
            if this.raw_mode && matches!(event, InputEvent::Change) {
                this.schedule_body_save(cx);
            }
        });
        (editor, edits)
    }

    pub(super) fn current_body(&self, cx: &App) -> String {
        // 편집 없이 모드를 왕복할 때는 도메인이 정규화하는 목록 기호와 펜스도 보존합니다.
        if self.raw_mode || !self.wysiwyg.edited {
            self.editor.read(cx).text().to_string()
        } else {
            serialize_blocks(&self.wysiwyg.blocks)
        }
    }

    pub(super) fn is_body_empty(&self, cx: &App) -> bool {
        if self.raw_mode || !self.wysiwyg.edited {
            let text = self.editor.read(cx).text();
            // ropey의 chunks()는 여러 청크를 순회할 때 커서 스택을 할당할 수 있다.
            let mut offset = 0;
            while offset < text.len() {
                let (chunk, start) = text.chunk(offset);
                if !chunk.trim().is_empty() {
                    return false;
                }
                offset = start + chunk.len();
            }
            true
        } else {
            blocks_are_empty(&self.wysiwyg.blocks)
        }
    }

    pub(super) fn active_input(&self) -> &Entity<TextareaState> {
        if self.raw_mode {
            &self.editor
        } else {
            &self.wysiwyg.block_input
        }
    }

    pub(super) fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.active_input().read(cx).is_composing() {
            return;
        }
        let state = self.save_state;
        let Some(raw_mode) = preview_target(self.raw_mode, &state, |scope| {
            self.body_task = None;
            self.flush(scope, cx)
        }) else {
            return;
        };
        let body = self.current_body(cx);
        if raw_mode {
            self.editor.update(cx, |editor, cx| {
                if editor.value().as_ref() != body {
                    editor.set_value(body, window, cx);
                }
                editor.focus(window, cx);
            });
        } else {
            self.wysiwyg.load(&body, window, cx);
        }
        if matches!(self.action_error, Some(ActionError::Task(_))) {
            self.action_error = None;
        }
        self.raw_mode = raw_mode;
        cx.notify();
    }

    pub(super) fn apply_inline_format(
        &mut self,
        format: InlineFormat,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let input = self.active_input().read(cx);
        if input.is_composing() {
            return;
        }
        let (value, selection) =
            toggle_inline_format(&input.value(), input.selected_range(), format);
        self.active_input().update(cx, |input, cx| {
            input.replace_all(value, window, cx);
            input.set_selected_range(selection, cx);
            input.focus(window, cx);
        });
        // 원문은 replace_all의 Change 구독에서 저장합니다. 블록은 서식 기호를
        // 새 문단 접두어로 해석하지 않도록 직접 반영하고 지연된 Change를 건너뜁니다.
        if !self.raw_mode {
            self.wysiwyg.syncing = true;
            self.sync_block_text(cx);
            cx.defer_in(window, |this, _, _| this.wysiwyg.syncing = false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_emptiness_matches_trimmed_markdown() {
        let paragraph = |text: &str| MarkdownBlock::Paragraph { text: text.into() };
        for blocks in [
            vec![],
            vec![paragraph("")],
            vec![paragraph(" \t\u{3000}")],
            vec![paragraph(" 본문 ")],
            vec![paragraph(""), paragraph(""), paragraph("")],
            vec![paragraph(" "), paragraph("본문"), paragraph("")],
            vec![MarkdownBlock::Raw {
                markdown: " \n\t".into(),
            }],
            vec![MarkdownBlock::Raw {
                markdown: "| 열 |\n| --- |\n| 값 |".into(),
            }],
            vec![MarkdownBlock::Heading {
                level: 1,
                text: String::new(),
            }],
            vec![MarkdownBlock::Checklist {
                checked: false,
                text: String::new(),
            }],
            vec![MarkdownBlock::BulletList {
                text: String::new(),
            }],
            vec![MarkdownBlock::OrderedList {
                number: 1,
                text: String::new(),
            }],
            vec![MarkdownBlock::Blockquote {
                text: String::new(),
            }],
            vec![MarkdownBlock::CodeBlock {
                lang: String::new(),
                code: String::new(),
            }],
            vec![MarkdownBlock::Divider],
            vec![MarkdownBlock::Image {
                alt: String::new(),
                src: "sticky-attachment://photo.png".into(),
            }],
        ] {
            assert_eq!(
                blocks_are_empty(&blocks),
                serialize_blocks(&blocks).trim().is_empty(),
                "{blocks:?}"
            );
        }
    }
}
