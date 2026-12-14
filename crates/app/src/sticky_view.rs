use std::fmt;

use gpui_kit::component::{
    Icon, Selectable as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, Textarea, TextareaState},
    popover::Popover,
    text::TaskToggleEvent,
};
use gpui_kit::{
    Anchor, Context, Entity, FocusHandle, IntoElement, Render, Subscription, Window,
    assets::IconName, base::TextView, div, prelude::*, px, relative,
};

use sticky_memo_domain::{NoteId, StickyColor, WindowBounds, apply_task_toggle};

use crate::{
    NewStickyNote, ToggleAlwaysOnTop, TogglePreview,
    app_state::AppStore,
    theme::{
        StickyThemeColors, sticky_danger_button, sticky_icon_button, sticky_markdown_style,
        sticky_theme,
    },
};

/// 개별 메모의 편집과 마크다운 미리보기를 담당합니다.
pub(crate) struct StickyNoteView {
    store: Entity<AppStore>,
    note_id: NoteId,
    editor: Entity<TextareaState>,
    preview_mode: bool,
    focus: FocusHandle,
    last_synced_body: String,
    save_failed: bool,
    _subscriptions: Vec<Subscription>,
}

/// 창의 현재 위치와 크기를 저장용 좌표로 변환합니다.
fn current_bounds(window: &Window) -> WindowBounds {
    let bounds = window.bounds();
    WindowBounds {
        x: Some(bounds.origin.x.into()),
        y: Some(bounds.origin.y.into()),
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
    }
}

impl fmt::Debug for StickyNoteView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StickyNoteView")
            .field("note_id", &self.note_id)
            .field("preview_mode", &self.preview_mode)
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
        let body = store
            .read(cx)
            .note(note_id)
            .map_or_else(String::new, |note| note.body.clone());
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("메모를 입력하세요...")
                .default_value(body.clone())
                .soft_wrap(true)
        });
        let edits = cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.flush_editor(cx);
            }
        });
        let changes = cx.observe_in(&store, window, |this, store, window, cx| {
            if let Some(note) = store.read(cx).note(this.note_id)
                && note.body != this.last_synced_body
            {
                this.last_synced_body.clone_from(&note.body);
                this.sync_editor(window, cx);
            }
            cx.notify();
        });
        let moved = cx.observe_window_bounds(window, |this, window, cx| {
            this.store.update(cx, |store, cx| {
                store.update_bounds(this.note_id, current_bounds(window), cx);
            });
        });
        let closing = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            closing
                .update(cx, |this, cx| {
                    if !this.flush_editor(cx) {
                        return false;
                    }
                    this.store.update(cx, |store, cx| {
                        store.on_sticky_window_closed(note_id, current_bounds(window), cx);
                    });
                    true
                })
                .unwrap_or(true)
        });
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        Self {
            store,
            note_id,
            editor,
            preview_mode: false,
            focus: cx.focus_handle(),
            last_synced_body: body,
            save_failed: false,
            _subscriptions: vec![edits, changes, moved],
        }
    }

    /// 마지막으로 동기화한 본문과 다른 경우에만 저장을 시도합니다.
    fn flush_editor(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let text = self.editor.read(cx).value();
        if text.as_ref() == self.last_synced_body {
            if self.save_failed {
                self.save_failed = false;
                cx.notify();
            }
            return true;
        }
        self.save_body(text.to_string(), cx)
    }

    /// 저장 성공 여부를 기록하고 성공한 본문만 동기화 기준으로 사용합니다.
    fn save_body(&mut self, body: String, cx: &mut Context<'_, Self>) -> bool {
        let saved = self.store.update(cx, |store, cx| {
            store.update_body(self.note_id, body.clone(), cx)
        });
        self.save_failed = !saved;
        if saved {
            self.last_synced_body = body;
        }
        saved
    }

    /// 마지막으로 동기화한 본문을 편집기에 반영합니다.
    fn sync_editor(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.editor.update(cx, |editor, cx| {
            editor.set_value(self.last_synced_body.clone(), window, cx);
        });
    }

    /// 미리보기의 체크 상태 변경을 저장한 뒤 편집기에 반영합니다.
    fn toggle_task(
        &mut self,
        event: &TaskToggleEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match apply_task_toggle(
            &self.last_synced_body,
            event.marker_range(),
            event.checked(),
        ) {
            Ok(body) => {
                if self.save_body(body, cx) {
                    self.sync_editor(window, cx);
                }
            }
            Err(error) => self.store.update(cx, |store, cx| store.report(error, cx)),
        }
    }

    fn new_note(&self, cx: &mut Context<'_, Self>) {
        self.store.update(cx, |store, cx| {
            if let Some(note) = store.note(self.note_id) {
                store.create_and_open_note(note.color, cx);
            }
        });
    }

    fn toggle_pin(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.store.update(cx, |store, cx| {
            store.toggle_always_on_top(self.note_id, window, cx);
        });
    }

    /// 미리보기로 전환하기 전에 편집 내용을 저장하고 입력 포커스를 이동합니다.
    fn toggle_preview(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.preview_mode && !self.flush_editor(cx) {
            return;
        }
        self.preview_mode = !self.preview_mode;
        if self.preview_mode {
            self.focus.focus(window, cx);
        } else {
            self.editor
                .update(cx, |editor, cx| editor.focus(window, cx));
        }
        cx.notify();
    }

    fn picker(&self, selected: StickyColor, trigger: Button) -> Popover {
        let store = self.store.clone();
        let id = self.note_id;
        Popover::new("color-popover")
            .anchor(Anchor::TopRight)
            .trigger(trigger)
            .content(move |_, _, cx| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(StickyColor::ALL.map(|color| {
                        let store = store.clone();
                        let palette = sticky_theme(color);
                        div()
                            .id(color.as_str())
                            .size(px(20.0))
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
                                store.update(cx, |store, cx| store.update_color(id, color, cx));
                                state.dismiss(window, cx);
                            }))
                    }))
            })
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
                .xsmall()
                .custom(sticky_icon_button(theme, active, cx))
        };
        let trigger = button("color", false).compact().tooltip("메모 색상").child(
            div()
                .size(px(12.0))
                .rounded_full()
                .bg(theme.swatch)
                .border_1()
                .border_color(theme.accent_tint),
        );
        let pin = button("pin", pinned)
            .selected(pinned)
            .toggled(pinned)
            .icon(if pinned {
                IconName::Pin
            } else {
                IconName::PinOff
            })
            .tooltip("항상 위 (⌘P)")
            .on_click(cx.listener(|this, _, window, cx| this.toggle_pin(window, cx)));
        let preview = button("preview", self.preview_mode)
            .selected(self.preview_mode)
            .toggled(self.preview_mode)
            .icon(if self.preview_mode {
                IconName::Pencil
            } else {
                IconName::Eye
            })
            .tooltip(if self.preview_mode {
                "편집 모드 (⌘E)"
            } else {
                "마크다운 미리보기 (⌘E)"
            })
            .on_click(cx.listener(|this, _, window, cx| this.toggle_preview(window, cx)));
        let delete = Button::new("delete")
            .xsmall()
            .custom(sticky_danger_button(theme, cx))
            .icon(IconName::Trash)
            .tooltip("메모 삭제")
            .on_click(cx.listener(|this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.soft_delete_note(this.note_id, cx));
            }));
        TitleBar::new()
            .bg(theme.header)
            .border_color(theme.border)
            .child(
                button("new", false)
                    .icon(IconName::Plus)
                    .tooltip("새 메모 (⌘N)")
                    .on_click(cx.listener(|this, _, _, cx| this.new_note(cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .pr_1p5()
                    .child(self.picker(color, trigger))
                    .child(pin)
                    .child(preview)
                    .child(delete),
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
        let body = div()
            .flex_1()
            .min_h_0()
            .bg(theme.background)
            .px_4()
            .py_3()
            .text_color(theme.text);
        let body = if self.preview_mode {
            body.id("preview-scroll")
                .overflow_y_scroll()
                .child(
                    TextView::markdown("markdown", note.body.clone())
                        .style(sticky_markdown_style(&theme))
                        .on_task_toggle(cx.listener(Self::toggle_task)),
                )
                .into_any_element()
        } else {
            body.child(
                Textarea::new(&self.editor)
                    .appearance(false)
                    .bordered(false)
                    .h(relative(1.0))
                    .text_color(theme.text),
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
            .child(self.header(&theme, note.color, note.always_on_top, cx))
            .child(body)
            .when(stats.total > 0 || self.save_failed, |root| {
                root.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .border_t_1()
                        .border_color(theme.border)
                        .px_4()
                        .py_1p5()
                        .text_xs()
                        .text_color(theme.muted_text)
                        .when(stats.total > 0, |bar| {
                            bar.child(Icon::new(IconName::ListChecks).xsmall())
                                .child(format!("{}/{} 완료", stats.completed, stats.total))
                        })
                        .when(self.save_failed, |bar| {
                            bar.child(div().flex_1()).child("저장 실패 · 다시 시도")
                        }),
                )
            })
    }
}
