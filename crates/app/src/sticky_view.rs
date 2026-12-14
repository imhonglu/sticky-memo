use std::{fmt, rc::Rc, time::Duration};

use gpui_kit::component::{
    Icon, Selectable as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    native_menu::NativeMenu,
    popover::Popover,
    text::TaskToggleEvent,
};
use gpui_kit::{
    Anchor, App, Context, Edges, Entity, FocusHandle, IntoElement, Render, SharedString,
    Subscription, Task, Window,
    assets::IconName,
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

use crate::{
    NewStickyNote, ToggleAlwaysOnTop, TogglePreview,
    app_state::{AppStore, shortcut_label},
    theme::{
        StickyThemeColors, sticky_danger_button, sticky_editor_style, sticky_icon_button,
        sticky_markdown_style, sticky_theme,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveScope {
    Body,
    Bounds,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveFailure {
    Changes,
    Close,
}

enum ActionError {
    Pin {
        enabled: bool,
        message: &'static str,
    },
    Color(StickyColor),
    Task(TaskToggleEvent),
}

impl ActionError {
    fn message(&self) -> &'static str {
        match self {
            Self::Pin { message, .. } => message,
            Self::Color(_) => "메모 색상을 저장하지 못했습니다.",
            Self::Task(_) => "체크박스를 변경하지 못했습니다.",
        }
    }
}

fn preview_target(
    previewing: bool,
    dirty: bool,
    save: impl FnOnce(SaveScope) -> bool,
) -> Option<bool> {
    (!dirty || save(SaveScope::Body)).then_some(!previewing)
}

/// 개별 메모의 편집과 마크다운 미리보기를 담당합니다.
pub(crate) struct StickyNoteView {
    store: Entity<AppStore>,
    note_id: NoteId,
    editor: Entity<TextareaState>,
    focus: FocusHandle,
    preview_body: Option<SharedString>,
    dirty: bool,
    pending_bounds: Option<WindowBounds>,
    body_task: Option<Task<()>>,
    bounds_task: Option<Task<()>>,
    failure: Option<SaveFailure>,
    action_error: Option<ActionError>,
    _subscriptions: Vec<Subscription>,
}

/// 최소화 등으로 표시되지 않는 창은 마지막 유효 좌표를 유지합니다.
fn current_bounds(window: &Window) -> Option<WindowBounds> {
    window
        .is_visible()
        .then(|| window.window_bounds())
        .and_then(restore_bounds)
}

fn restore_bounds(state: gpui_kit::WindowBounds) -> Option<WindowBounds> {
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
                top: px(12.0),
                right: px(16.0),
                bottom: px(12.0),
                left: px(16.0),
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
                this.dirty = true;
                this.body_task = Some(cx.spawn(async move |view, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(300))
                        .await;
                    let _ = view.update(cx, |this, cx| this.save(SaveScope::Body, cx));
                }));
            }
        });
        let changes = cx.observe(&store, |_, _, cx| cx.notify());
        let moved = cx.observe_window_bounds(window, |this, window, cx| {
            if let Some(bounds) = current_bounds(window) {
                this.pending_bounds = Some(bounds);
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
            dirty: false,
            pending_bounds: None,
            body_task: None,
            bounds_task: None,
            failure: None,
            action_error: None,
            _subscriptions: vec![edits, changes, moved],
        }
    }

    /// 편집기에서 시작한 저장도 종료와 삭제 시 사용하는 저장 경로로 전달합니다.
    fn save(&mut self, scope: SaveScope, cx: &mut Context<'_, Self>) -> bool {
        let store = self.store.clone();
        store.update(cx, |store, cx| {
            if scope == SaveScope::All {
                self.flush_editor(store, cx)
            } else {
                self.save_pending(store, scope, cx)
            }
        })
    }

    /// 대기 중인 두 타이머를 취소하고 최신 본문과 정상 창 좌표를 동기 저장합니다.
    pub(crate) fn flush_editor(&mut self, store: &mut AppStore, cx: &mut App) -> bool {
        self.body_task = None;
        self.bounds_task = None;
        self.save_pending(store, SaveScope::All, cx)
    }

    fn save_pending(&mut self, store: &mut AppStore, scope: SaveScope, cx: &mut App) -> bool {
        // 창 제거 직전에 전달된 이동 이벤트가 닫힘 또는 삭제 상태를 되돌리지 않도록 합니다.
        if !store.is_window_open(self.note_id) {
            return true;
        }
        let save_body = scope != SaveScope::Bounds && self.dirty;
        let body = save_body.then(|| self.editor.read(cx).text().to_string());
        let bounds = if scope == SaveScope::Body {
            None
        } else {
            self.pending_bounds
        };
        let saved = store.save_editor(self.note_id, body, bounds);
        if saved {
            if save_body {
                self.dirty = false;
            }
            if bounds.is_some() {
                self.pending_bounds = None;
            }
            if !self.dirty && self.pending_bounds.is_none() {
                self.failure = None;
            }
        } else {
            self.failure = Some(SaveFailure::Changes);
        }
        cx.notify(self.store.entity_id());
        saved
    }

    /// 마지막 좌표는 닫힘 상태와 함께 저장하고 실패하면 창과 편집 내용을 유지합니다.
    fn close(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> bool {
        let bounds = current_bounds(window).or(self.pending_bounds.take());
        let closed = self.save(SaveScope::All, cx)
            && self.store.update(cx, |store, cx| {
                store.close_sticky_window(self.note_id, bounds, cx)
            });
        if !closed {
            self.pending_bounds = bounds;
            self.failure = Some(SaveFailure::Close);
            cx.notify();
        }
        closed
    }

    fn retry_save(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.failure == Some(SaveFailure::Close) {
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
                self.dirty = true;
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

    fn retry_action(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        match self.action_error.take() {
            Some(ActionError::Pin { enabled, .. }) => self.set_pin(enabled, window, cx),
            Some(ActionError::Color(color)) => {
                self.set_color(color, cx);
            }
            Some(ActionError::Task(event)) => self.toggle_task(&event, window, cx),
            None => {}
        }
        cx.notify();
    }

    /// 미리보기로 전환하기 전에 편집 내용을 저장하고 입력 포커스를 이동합니다.
    fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(show) = preview_target(self.preview_body.is_some(), self.dirty, |scope| {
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

    fn picker(selected: StickyColor, theme: &StickyThemeColors, cx: &Context<'_, Self>) -> Popover {
        let trigger = Button::new("color")
            .small()
            .custom(sticky_icon_button(theme, false, cx))
            .compact()
            .w_6()
            .p_0()
            .tooltip("메모 색상")
            .child(
                div()
                    .size(px(14.0))
                    .rounded_full()
                    .bg(theme.swatch)
                    .border_1()
                    .border_color(theme.muted_text),
            );
        let view = cx.weak_entity();
        Popover::new("color-popover")
            .anchor(Anchor::TopRight)
            .trigger(trigger)
            .content(move |_, _, cx| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(StickyColor::ALL.map(|color| {
                        let view = view.clone();
                        let palette = sticky_theme(color);
                        div()
                            .id(color.as_str())
                            .size(px(20.0))
                            .border_1()
                            .border_color(palette.border)
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .bg(palette.swatch)
                            .text_color(palette.text)
                            .hover(|s| s.opacity(0.8))
                            .when(color == selected, |dot| {
                                dot.child(Icon::new(IconName::Check).xsmall())
                            })
                            .on_click(cx.listener(move |state, _, window, cx| {
                                if let Ok(true) =
                                    view.update(cx, |view, cx| view.set_color(color, cx))
                                {
                                    state.dismiss(window, cx);
                                }
                            }))
                    }))
            })
    }

    fn status_bar(theme: &StickyThemeColors) -> gpui_kit::Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_1()
            .border_t_1()
            .border_color(theme.border)
            .px_4()
            .py_1p5()
            .text_xs()
    }

    fn error_bar(
        theme: &StickyThemeColors,
        action: Option<&ActionError>,
        cx: &Context<'_, Self>,
    ) -> gpui_kit::Div {
        let message = action.map_or("저장하지 못했습니다.", ActionError::message);
        let retry = |id| {
            Button::new(id)
                .xsmall()
                .custom(sticky_icon_button(theme, false, cx))
                .label("다시 시도")
        };
        let bar = Self::status_bar(theme)
            .text_color(theme.danger)
            .child(div().flex_1().min_w_0().child(message));
        if action.is_none() {
            return bar.child(
                retry("retry-save").on_click(cx.listener(|this, _, window, cx| {
                    this.retry_save(window, cx);
                })),
            );
        }
        bar.child(
            retry("retry-action").on_click(cx.listener(|this, _, window, cx| {
                this.retry_action(window, cx);
            })),
        )
        .child(
            Button::new("dismiss-action")
                .xsmall()
                .custom(sticky_icon_button(theme, false, cx))
                .icon(IconName::WindowClose)
                .tooltip("오류 닫기")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.action_error = None;
                    cx.notify();
                })),
        )
    }

    fn header(
        &self,
        theme: &StickyThemeColors,
        color: StickyColor,
        pinned: bool,
        cx: &Context<'_, Self>,
    ) -> TitleBar {
        let button = |id: &'static str, active| {
            Button::new(id)
                .small()
                .custom(sticky_icon_button(theme, active, cx))
        };
        let pin = button("pin", pinned)
            .selected(pinned)
            .toggled(pinned)
            .icon(if pinned {
                IconName::Pin
            } else {
                IconName::PinOff
            })
            .tooltip(format!("항상 위에 표시 ({})", shortcut_label('P')))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_pin(window, cx)));
        let preview = button("preview", self.preview_body.is_some())
            .selected(self.preview_body.is_some())
            .toggled(self.preview_body.is_some())
            .icon(if self.preview_body.is_some() {
                IconName::Pencil
            } else {
                IconName::Eye
            })
            .tooltip(format!(
                "{} ({})",
                if self.preview_body.is_some() {
                    "편집하기"
                } else {
                    "미리보기"
                },
                shortcut_label('E')
            ))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_preview(window, cx)));
        let delete = Button::new("delete")
            .small()
            .custom(sticky_danger_button(theme, cx))
            .icon(IconName::Trash)
            .tooltip("삭제")
            .on_click(cx.listener(|this, _, _, cx| {
                // 현재 편집기의 이벤트 처리가 끝난 뒤 저장소에서 같은 편집기를 갱신합니다.
                let store = this.store.clone();
                let id = this.note_id;
                cx.defer(move |cx| store.update(cx, |store, cx| store.soft_delete_note(id, cx)));
            }));
        // Windows에서 버튼 아래의 Drag 히트박스가 마우스 해제를 가로채지 않도록 합니다.
        let new_note = div().flex().items_center().occlude().child(
            button("new", false)
                .icon(IconName::Plus)
                .tooltip(format!("새 메모 ({})", shortcut_label('N')))
                .on_click(cx.listener(|this, _, _, cx| this.new_note(cx))),
        );
        let tools = div()
            .flex()
            .items_center()
            .gap_1()
            .pr_2()
            .occlude()
            .child(Self::picker(color, theme, cx))
            .child(pin)
            .child(preview)
            .child(delete);
        #[cfg(not(target_os = "macos"))]
        let tools = tools
            .child(div().w(px(1.0)).h(px(14.0)).mx_0p5().bg(theme.border))
            .child(
                Button::new("close")
                    .small()
                    .custom(sticky_danger_button(theme, cx))
                    .icon(IconName::WindowClose)
                    .tooltip("닫기")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.close(window, cx) {
                            window.remove_window();
                        }
                    })),
            );
        TitleBar::new()
            .window_controls(false)
            .bg(theme.header)
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .child(new_note)
                    .child(div().flex_1().h_full())
                    .child(tools),
            )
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
            .text_sm()
            .line_height(px(20.0))
            .text_color(theme.text);
        let body = if let Some(preview) = &self.preview_body {
            body.id("preview-scroll")
                .px_4()
                .py_3()
                .overflow_y_scroll()
                .child(
                    TextView::markdown("markdown", preview.clone())
                        .style(sticky_markdown_style(&theme))
                        .on_task_toggle(cx.listener(Self::toggle_task)),
                )
                .into_any_element()
        } else {
            self.editor.update(cx, |editor, cx| {
                editor.set_editor_style(sticky_editor_style(&theme, cx));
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
        div()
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
            .child(body)
            .when_some(self.action_error.as_ref(), |root, error| {
                root.child(Self::error_bar(&theme, Some(error), cx))
            })
            .when(self.failure.is_some(), |root| {
                root.child(Self::error_bar(&theme, None, cx))
            })
            .when(
                stats.total > 0 && self.failure.is_none() && self.action_error.is_none(),
                |root| {
                    root.child(
                        Self::status_bar(&theme)
                            .text_color(theme.muted_text)
                            .child(Icon::new(IconName::ListChecks).xsmall())
                            .child(format!("{}/{} 완료", stats.completed, stats.total)),
                    )
                },
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, WindowBounds as GpuiBounds, point, size};

    use super::*;

    #[test]
    fn preview_only_waits_for_dirty_body_in_either_direction() {
        for previewing in [true, false] {
            let mut saves = 0;
            let target = preview_target(previewing, false, |_| {
                saves += 1;
                false
            });
            assert_eq!(target, Some(!previewing));
            assert_eq!(saves, 0);
            assert_eq!(preview_target(previewing, true, |_| false), None);
            assert_eq!(
                preview_target(previewing, true, |scope| scope == SaveScope::Body),
                Some(!previewing)
            );
        }
    }

    #[test]
    fn saved_bounds_use_normal_geometry_for_every_window_state() {
        let normal = Bounds::new(point(px(-840.0), px(40.0)), size(px(320.0), px(380.0)));
        for state in [
            GpuiBounds::Windowed(normal),
            GpuiBounds::Maximized(normal),
            GpuiBounds::Fullscreen(normal),
        ] {
            assert_eq!(
                restore_bounds(state),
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
            assert_eq!(restore_bounds(GpuiBounds::Windowed(bounds)), None);
        }
    }
}
