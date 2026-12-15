//! 메모 창의 편집기와 미리보기, 저장 타이머를 조율합니다.

mod header;
mod save;
mod status;

use std::{fmt, rc::Rc, time::Duration};

use gpui_kit::component::{native_menu::NativeMenu, text::TaskToggleEvent};
use gpui_kit::{
    App, Context, Edges, Entity, EntityId, FocusHandle, IntoElement, Render, SharedString,
    Subscription, Task, Window,
    base::{
        TextView,
        input::{Copy, Cut, InputEvent, Paste, SelectAll, Textarea, TextareaState},
    },
    div,
    prelude::*,
    px,
};

use sticky_memo_domain::{
    MIN_STICKY_HEIGHT, MIN_STICKY_WIDTH, NoteId, StickyColor, WindowBounds, apply_task_toggle,
};

pub(crate) use self::save::PendingEdit;
use self::{
    save::{EditorSaveState, SaveScope, preview_target},
    status::ActionError,
};
use crate::{
    NewStickyNote, ToggleAlwaysOnTop, TogglePreview,
    app_state::AppStore,
    theme::{self, spacing, sticky_editor_style, sticky_markdown_style, sticky_theme, typography},
};

/// 개별 메모의 편집과 마크다운 미리보기를 담당합니다.
pub(crate) struct StickyNoteView {
    store: Entity<AppStore>,
    note_id: NoteId,
    editor: Entity<TextareaState>,
    focus: FocusHandle,
    preview_body: Option<SharedString>,
    save_state: EditorSaveState,
    body_task: Option<Task<()>>,
    bounds_task: Option<Task<()>>,
    action_error: Option<ActionError>,
    _subscriptions: Vec<Subscription>,
}

/// 최소화 등으로 표시되지 않는 창은 마지막 유효 좌표를 유지합니다.
fn current_bounds(window: &Window) -> Option<WindowBounds> {
    window
        .is_visible()
        .then(|| window.window_bounds())
        .and_then(bounds_for_save)
}

fn bounds_for_save(state: gpui_kit::WindowBounds) -> Option<WindowBounds> {
    // 최대화와 전체 화면에서도 GPUI가 보관한 일반 창의 복원 좌표를 사용합니다.
    let bounds = state.get_bounds();
    let x = f32::from(bounds.origin.x);
    let y = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if ![x, y, width, height].into_iter().all(f32::is_finite)
        || width < MIN_STICKY_WIDTH
        || height < MIN_STICKY_HEIGHT
    {
        return None;
    }
    Some(WindowBounds {
        x: Some(x),
        y: Some(y),
        width,
        height,
    })
}

impl fmt::Debug for StickyNoteView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StickyNoteView")
            .field("note_id", &self.note_id)
            .field("preview_mode", &self.preview_body.is_some())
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
        window.set_window_title("Sticky Memo");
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
                let had_close_error = this.save_state.close_failed();
                this.save_state.mark_body_dirty();
                if had_close_error {
                    cx.notify();
                }
                this.body_task = Some(cx.spawn(async move |view, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(300))
                        .await;
                    let _ = view.update(cx, |this, cx| this.save(SaveScope::Body, cx));
                }));
            }
        });
        let changes = cx.observe(&store, |_, _, cx| cx.notify());
        let appearance = window.observe_window_appearance(theme::sync_system_appearance_if_changed);
        let moved = cx.observe_window_bounds(window, |this, window, cx| {
            if let Some(bounds) = current_bounds(window) {
                this.save_state.set_bounds(bounds);
                this.bounds_task = Some(cx.spawn(async move |view, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    let _ = view.update(cx, |this, cx| this.save(SaveScope::Bounds, cx));
                }));
            }
        });
        let closing = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            closing
                .update(cx, |this, cx| this.close(window, cx))
                .unwrap_or(true)
        });
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        Self {
            store,
            note_id,
            editor,
            focus: cx.focus_handle(),
            preview_body: None,
            save_state: EditorSaveState::default(),
            body_task: None,
            bounds_task: None,
            action_error: None,
            _subscriptions: vec![edits, changes, appearance, moved],
        }
    }

    /// 앱 종료 시에도 저장소 관찰자에게 알릴 수 있도록 엔티티 ID를 반환합니다.
    pub(crate) fn store_id(&self) -> EntityId {
        self.store.entity_id()
    }

    /// 창을 열 때 저장하지 못한 열림 상태와 보정 좌표를 재시도 대상으로 등록합니다.
    pub(crate) fn open_save_failed(&mut self, bounds: WindowBounds, cx: &mut Context<'_, Self>) {
        self.save_state.mark_open_save_failed(bounds);
        cx.notify();
    }

    fn pending_edit(&self, scope: SaveScope, cx: &App) -> Option<PendingEdit> {
        self.save_state
            .pending(scope, || self.editor.read(cx).text().to_string())
    }

    /// 두 타이머를 취소하고 아직 저장하지 않은 변경만 반환합니다.
    pub(crate) fn prepare_flush(&mut self, cx: &App) -> Option<PendingEdit> {
        self.body_task = None;
        self.bounds_task = None;
        self.pending_edit(SaveScope::All, cx)
    }

    /// 동기 저장의 결과를 해당 변경에만 반영하고 오류 표시를 갱신합니다.
    pub(crate) fn complete_save(
        &mut self,
        pending: &PendingEdit,
        saved: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.save_state.complete(pending, saved);
        cx.notify();
    }

    fn save(&mut self, scope: SaveScope, cx: &mut Context<'_, Self>) -> bool {
        let pending = match scope {
            SaveScope::All => self.prepare_flush(cx),
            SaveScope::Body | SaveScope::Bounds => self.pending_edit(scope, cx),
        };
        let Some(mut pending) = pending else {
            return true;
        };
        let saved = self.store.update(cx, |store, cx| {
            let saved = store.save_editor(self.note_id, &mut pending);
            cx.notify();
            saved
        });
        self.complete_save(&pending, saved, cx);
        saved
    }

    /// 마지막 좌표는 닫힘 상태와 함께 저장하고 실패하면 창과 편집 내용을 유지합니다.
    fn close(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> bool {
        self.body_task = None;
        self.bounds_task = None;
        let bounds = current_bounds(window).or(self.save_state.pending_bounds());
        let closed = self.save(SaveScope::Body, cx)
            && self.store.update(cx, |store, cx| {
                store.close_sticky_window(self.note_id, bounds, cx)
            });
        if !closed {
            self.save_state.mark_close_failed(bounds);
            cx.notify();
        }
        closed
    }

    fn retry_save(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.save_state.close_failed() {
            if self.close(window, cx) {
                window.remove_window();
            }
        } else {
            self.save(SaveScope::All, cx);
        }
    }

    /// 체크 상태를 편집기에도 먼저 반영해 저장 실패 시 같은 내용을 재시도합니다.
    fn toggle_task(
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
                self.save(SaveScope::Body, cx);
            }
            Err(error) => {
                self.action_error = Some(ActionError::Task(event.clone()));
                self.store.update(cx, |store, cx| store.report(error, cx));
                cx.notify();
            }
        }
    }

    fn new_note(&self, cx: &mut Context<'_, Self>) {
        self.store.update(cx, |store, cx| {
            if let Some(note) = store.note(self.note_id) {
                store.create_and_open_note(note.color, cx);
            }
        });
    }

    /// 창을 복원하거나 고정 상태를 변경하지 못하면 같은 설정으로 재시도할 수 있게 합니다.
    pub(crate) fn pin_failed(
        &mut self,
        enabled: bool,
        message: &'static str,
        cx: &mut Context<'_, Self>,
    ) {
        self.action_error = Some(ActionError::Pin { enabled, message });
        cx.notify();
    }

    fn set_pin(&mut self, enabled: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        let result = self.store.update(cx, |store, cx| {
            store.set_always_on_top(self.note_id, enabled, window, cx)
        });
        if let Err(message) = result {
            self.pin_failed(enabled, message, cx);
        } else if matches!(self.action_error, Some(ActionError::Pin { .. })) {
            self.action_error = None;
            cx.notify();
        }
    }

    fn toggle_pin(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let store = self.store.read(cx);
        if let Some(note) = store.note(self.note_id) {
            self.set_pin(!store.effective_pinned(note), window, cx);
        }
    }

    fn set_color(&mut self, color: StickyColor, cx: &mut Context<'_, Self>) -> bool {
        let saved = self
            .store
            .update(cx, |store, cx| store.update_color(self.note_id, color, cx));
        if !saved {
            self.action_error = Some(ActionError::Color(color));
        } else if matches!(self.action_error, Some(ActionError::Color(_))) {
            self.action_error = None;
        }
        cx.notify();
        saved
    }

    /// 미리보기로 전환하기 전에 편집 내용을 저장하고 입력 포커스를 이동합니다.
    fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.save_state;
        let Some(show) = preview_target(self.preview_body.is_some(), &state, |scope| {
            self.body_task = None;
            self.save(scope, cx)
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
}

impl Render for StickyNoteView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let Some(note) = store.note(self.note_id) else {
            return div();
        };
        let theme = sticky_theme(note.color);
        let stats = note.checklist_stats();
        let header = self.header(&theme, note.color, store.effective_pinned(note), cx);
        let body = div()
            .flex_1()
            .min_h_0()
            .bg(theme.background)
            .text_size(px(typography::BODY_SIZE))
            .line_height(px(typography::BODY_LINE_HEIGHT))
            .text_color(theme.text);
        let body = if let Some(preview) = &self.preview_body {
            body.id("preview-scroll")
                .px(px(spacing::STICKY_BODY_X))
                .py(px(spacing::STICKY_BODY_Y))
                .overflow_y_scroll()
                .child(
                    TextView::markdown("markdown", preview.clone())
                        .style(sticky_markdown_style(&theme))
                        .on_task_toggle(cx.listener(Self::toggle_task)),
                )
                .into_any_element()
        } else {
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
        };
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &NewStickyNote, _, cx| this.new_note(cx)))
            .on_action(
                cx.listener(|this, _: &TogglePreview, window, cx| this.toggle_preview(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ToggleAlwaysOnTop, window, cx| this.toggle_pin(window, cx)),
            )
            .bg(theme.background)
            .text_color(theme.text)
            .child(header)
            .child(body);
        self.with_status(root, &theme, stats, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, WindowBounds as GpuiBounds, point, size};

    use super::*;

    #[test]
    fn saved_bounds_use_normal_geometry_for_every_window_state() {
        let normal = Bounds::new(point(px(-840.0), px(40.0)), size(px(320.0), px(380.0)));
        for state in [
            GpuiBounds::Windowed(normal),
            GpuiBounds::Maximized(normal),
            GpuiBounds::Fullscreen(normal),
        ] {
            assert_eq!(
                bounds_for_save(state),
                Some(WindowBounds {
                    x: Some(-840.0),
                    y: Some(40.0),
                    width: 320.0,
                    height: 380.0,
                })
            );
        }
    }

    #[test]
    fn invalid_bounds_cannot_replace_saved_geometry() {
        for (x, width, height) in [
            (0.0, 0.0, 0.0),
            (0.0, 320.0, 10.0),
            (0.0, f32::INFINITY, 360.0),
            (f32::NAN, 320.0, 360.0),
        ] {
            let bounds = Bounds::new(point(px(x), px(20.0)), size(px(width), px(height)));
            assert_eq!(bounds_for_save(GpuiBounds::Windowed(bounds)), None);
        }
    }
}
