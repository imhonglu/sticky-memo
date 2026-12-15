//! 스티키 창의 본문 편집기와 마크다운 미리보기 상호작용을 관리합니다.

use std::rc::Rc;

use gpui_kit::component::{native_menu::NativeMenu, text::TaskToggleEvent};
use gpui_kit::{
    AppContext as _, Context, Edges, Entity, Subscription, Window,
    base::input::{Copy, Cut, InputEvent, Paste, SelectAll, TextareaState},
    px,
};

use sticky_memo_domain::{NoteId, apply_task_toggle};

use super::{
    StickyNoteView,
    save::{SaveScope, preview_target},
    status::ActionError,
};
use crate::{app_state::AppStore, theme::spacing};

impl StickyNoteView {
    /// 메모별 편집기를 만들고 본문 변경 구독을 함께 반환합니다.
    pub(super) fn new_editor(
        store: &Entity<AppStore>,
        note_id: NoteId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> (Entity<TextareaState>, Subscription) {
        let editor = cx.new(|cx| {
            let mut editor = TextareaState::new(window, cx);
            editor.set_editor_paddings(Edges {
                top: px(spacing::STICKY_BODY_Y),
                right: px(spacing::STICKY_BODY_X),
                bottom: px(spacing::STICKY_BODY_Y),
                left: px(spacing::STICKY_BODY_X),
            });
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
            let body = store
                .read(cx)
                .note(note_id)
                .map_or("", |note| note.body.as_str());
            editor
                .placeholder("메모를 입력하세요.")
                .default_value(body)
                .soft_wrap(true)
        });
        let edits = cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
            // 미리보기의 체크박스 변경은 즉시 저장하므로 디바운스 대상에서 제외합니다.
            if matches!(event, InputEvent::Change) && this.preview_body.is_none() {
                this.schedule_body_save(cx);
            }
        });
        (editor, edits)
    }

    /// 미리보기로 전환하기 전에 편집 내용을 저장하고 입력 포커스를 이동합니다.
    pub(super) fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.save_state;
        let Some(show) = preview_target(self.preview_body.is_some(), &state, |scope| {
            self.body_task = None;
            self.flush(scope, cx)
        }) else {
            return;
        };
        if show {
            self.preview_body = Some(self.editor.read(cx).value());
            self.focus.focus(window, cx);
        } else {
            self.preview_body = None;
            // 편집 후에는 기존 체크박스의 바이트 위치를 재사용하지 않습니다.
            if matches!(self.action_error, Some(ActionError::Task(_))) {
                self.action_error = None;
            }
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        }
        cx.notify();
    }

    /// 체크 상태를 편집기에도 먼저 반영해 저장 실패 시 같은 내용을 재시도합니다.
    pub(super) fn toggle_task(
        &mut self,
        event: &TaskToggleEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(preview) = self.preview_body.as_mut() else {
            return;
        };
        match apply_task_toggle(preview, event.marker_range(), event.checked()) {
            Ok(body) => {
                *preview = body.into();
                self.editor.update(cx, |editor, cx| {
                    editor.replace_all(preview.clone(), window, cx);
                });
                if matches!(self.action_error, Some(ActionError::Task(_))) {
                    self.action_error = None;
                }
                self.save_state.mark_body_dirty();
                self.flush(SaveScope::Body, cx);
            }
            Err(error) => {
                self.action_error = Some(ActionError::Task(event.clone()));
                self.store.update(cx, |store, cx| store.report(error, cx));
                cx.notify();
            }
        }
    }
}
