use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
};
use gpui_kit::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};
use sticky_memo_domain::{Note, StickyColor};
use sticky_memo_storage::StorageMode;

use crate::{app_state::AppStore, theme::sticky_theme};

pub struct NoteHubView {
    store: Entity<AppStore>,
    search_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl NoteHubView {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        window.set_window_title("Sticky Memo");
        let query = store.read(cx).filter().search.clone();
        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("메모 검색 (한글 부분검색 지원)...")
                .default_value(query)
        });
        let search = cx.subscribe(&search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let value = input.read(cx).value().to_string();
                this.store
                    .update(cx, |store, cx| store.set_search(value, cx));
            }
        });
        let changes = cx.observe(&store, |_, _, cx| cx.notify());
        let closing = store.clone();
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, AppStore::on_hub_window_closed);
            true
        });
        Self {
            store,
            search_input,
            _subscriptions: vec![search, changes],
        }
    }

    fn filters(&self, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let selected = self.store.read(cx).filter().color;
        div().flex().flex_wrap().gap_1().children(
            std::iter::once(None)
                .chain(StickyColor::ALL.map(Some))
                .enumerate()
                .map(|(index, color)| {
                    Button::new(("filter", index))
                        .small()
                        .compact()
                        .when(selected == color, Button::primary)
                        .when_some(color, |button, c| {
                            button.child(
                                div()
                                    .size(px(10.))
                                    .rounded_full()
                                    .bg(sticky_theme(c).swatch),
                            )
                        })
                        .label(color.map_or("전체", StickyColor::label))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.store
                                .update(cx, |store, cx| store.set_color_filter(color, cx));
                        }))
                }),
        )
    }

    fn card(note: &Note, opened: bool, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let theme = sticky_theme(note.color);
        let id = note.id;
        let stats = note.checklist_stats();
        let preview = note.preview();
        let badges = div()
            .flex()
            .gap_1()
            .text_xs()
            .text_color(theme.muted_text)
            .when(stats.total > 0, |row| {
                row.child(
                    div()
                        .rounded_md()
                        .bg(theme.header)
                        .px_2()
                        .child(format!("{}/{}", stats.completed, stats.total)),
                )
            })
            .when(opened, |row| row.child("열림"))
            .when(note.always_on_top, |row| row.child("고정"));
        div()
            .flex()
            .items_center()
            .gap_2()
            .pr_2()
            .rounded_lg()
            .bg(theme.background)
            .border_l_4()
            .border_color(theme.swatch)
            .text_color(theme.text)
            .child(
                div()
                    .id(gpui_kit::SharedString::from(id.to_string()))
                    .flex_1()
                    .min_w_0()
                    .p_3()
                    .cursor_pointer()
                    .hover(move |s| s.bg(theme.header))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store
                            .update(cx, |store, cx| store.open_note_window(id, cx));
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .child(note.title()),
                            )
                            .child(badges),
                    )
                    .when(!preview.is_empty(), |card| {
                        card.child(
                            div()
                                .mt_1()
                                .truncate()
                                .text_sm()
                                .text_color(theme.muted_text)
                                .child(preview),
                        )
                    }),
            )
            .child(
                Button::new(gpui_kit::SharedString::from(format!("delete-{id}")))
                    .xsmall()
                    .label("삭제")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store
                            .update(cx, |store, cx| store.soft_delete_note(id, cx));
                    })),
            )
    }
}

impl Render for NoteHubView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let mode = match store.storage_mode() {
            StorageMode::Standard => "표준",
            StorageMode::Portable => "포터블",
        };
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child("Sticky Memo"),
            )
            .child(
                div()
                    .text_xs()
                    .rounded_full()
                    .px_2()
                    .py_1()
                    .bg(cx.theme().secondary)
                    .child(mode),
            )
            .child(div().flex_1())
            .child(
                Button::new("startup")
                    .small()
                    .label(if store.auto_start_enabled() {
                        "자동 실행 켜짐"
                    } else {
                        "자동 실행 꺼짐"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.update(cx, AppStore::toggle_auto_start);
                    })),
            )
            .child(
                Button::new("new")
                    .small()
                    .primary()
                    .label("+ 새 메모")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.update(cx, |store, cx| {
                            store
                                .create_and_open_note(store.filter().color.unwrap_or_default(), cx);
                        });
                    })),
            );
        let list = div()
            .id("notes")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .when(store.notes().is_empty(), |list| {
                list.child(
                    div()
                        .p_4()
                        .text_color(cx.theme().muted_foreground)
                        .child("표시할 메모가 없습니다"),
                )
            })
            .children(store.notes().iter().map(|note| {
                div()
                    .mb_2()
                    .child(Self::card(note, store.is_window_open(note.id), cx))
            }));
        let footer = div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(format!("총 {}개", store.total()))
                    .child("Ctrl+Alt+N 새 메모 · Ctrl+Alt+M 목록"),
            )
            .when_some(store.last_error(), |bar, error| {
                bar.child(div().text_color(cx.theme().danger).child(error.to_owned()))
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .p_4()
            .gap_3()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(header)
            .child(Input::new(&self.search_input))
            .child(self.filters(cx))
            .child(list)
            .child(footer)
    }
}
