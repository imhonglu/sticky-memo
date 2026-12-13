use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{InputEvent, Textarea, TextareaState},
    text::{TaskToggleEvent, TextView},
};
use gpui_kit::{
    Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px, relative,
};
use sticky_memo_domain::{NoteId, StickyColor, WindowBounds, apply_task_toggle};

use crate::{app_state::AppStore, theme::sticky_theme};

pub struct StickyNoteView {
    store: Entity<AppStore>,
    note_id: NoteId,
    editor: Entity<TextareaState>,
    preview_mode: bool,
    show_color_picker: bool,
    last_synced_body: String,
    save_failed: bool,
    _subscriptions: Vec<Subscription>,
}

fn current_bounds(window: &Window) -> WindowBounds {
    let bounds = window.bounds();
    WindowBounds {
        x: Some(bounds.origin.x.into()),
        y: Some(bounds.origin.y.into()),
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
    }
}

impl StickyNoteView {
    pub fn new(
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
                        store.on_sticky_window_closed(note_id, Some(current_bounds(window)), cx);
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
            show_color_picker: false,
            last_synced_body: body,
            save_failed: false,
            _subscriptions: vec![edits, changes, moved],
        }
    }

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

    fn sync_editor(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.editor.update(cx, |editor, cx| {
            editor.set_value(self.last_synced_body.clone(), window, cx);
        });
    }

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

    fn header(
        &self,
        color: StickyColor,
        pinned: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement + use<> {
        let button =
            |id: &'static str, label: &'static str| Button::new(id).xsmall().compact().label(label);
        let theme = sticky_theme(color);
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap_1()
            .p_2()
            .bg(theme.header)
            .border_b_1()
            .border_color(theme.border)
            .child(
                button("new", "+").on_click(cx.listener(move |this, _, _, cx| {
                    this.store
                        .update(cx, |store, cx| store.create_and_open_note(color, cx));
                })),
            )
            .child(
                button("color", "색상").on_click(cx.listener(|this, _, _, cx| {
                    this.show_color_picker = !this.show_color_picker;
                    cx.notify();
                })),
            )
            .child(
                button(
                    "preview",
                    if self.preview_mode {
                        "편집"
                    } else {
                        "미리보기"
                    },
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    if !this.preview_mode && !this.flush_editor(cx) {
                        return;
                    }
                    this.preview_mode = !this.preview_mode;
                    if !this.preview_mode {
                        this.editor
                            .update(cx, |editor, cx| editor.focus(window, cx));
                    }
                    cx.notify();
                })),
            )
            .child(
                button("pin", "항상 위")
                    .when(pinned, Button::primary)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.store.update(cx, |store, cx| {
                            store.toggle_always_on_top(this.note_id, window, cx);
                        });
                    })),
            )
            .child(
                button("delete", "삭제").on_click(cx.listener(|this, _, _, cx| {
                    this.store
                        .update(cx, |store, cx| store.soft_delete_note(this.note_id, cx));
                })),
            )
    }

    fn picker(selected: StickyColor, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .justify_around()
            .py_1()
            .children(StickyColor::ALL.map(|color| {
                div()
                    .id(color.as_str())
                    .size(px(24.))
                    .rounded_full()
                    .cursor_pointer()
                    .bg(sticky_theme(color).swatch)
                    .when(color == selected, |dot| {
                        dot.border_2().border_color(sticky_theme(selected).text)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.show_color_picker = false;
                        this.store
                            .update(cx, |store, cx| store.update_color(this.note_id, color, cx));
                    }))
            }))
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
        let body = div().flex_1().min_h_0().p_2().text_color(theme.text);
        let body = if self.preview_mode {
            body.id("preview-scroll")
                .overflow_y_scroll()
                .child(
                    TextView::markdown("markdown", note.body.clone())
                        .on_task_toggle(cx.listener(Self::toggle_task)),
                )
                .into_any_element()
        } else {
            body.child(
                Textarea::new(&self.editor)
                    .appearance(false)
                    .bordered(false)
                    .h(relative(1.))
                    .text_color(theme.text),
            )
            .into_any_element()
        };
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .py_2()
            .text_xs()
            .text_color(theme.muted_text)
            .child(format!("체크리스트 {}/{}", stats.completed, stats.total))
            .child(format!("{}자", note.body.chars().count()))
            .when(note.always_on_top, |row| row.child("항상 위"));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .child(self.header(note.color, note.always_on_top, cx))
            .when(self.show_color_picker, |root| {
                root.child(Self::picker(note.color, cx))
            })
            .child(body)
            .when(self.save_failed, |root| {
                root.child(
                    div()
                        .px_3()
                        .text_xs()
                        .child("저장 실패 · 편집하거나 창을 닫으면 다시 시도합니다"),
                )
            })
            .child(footer)
    }
}
