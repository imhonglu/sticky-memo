use std::{fmt, time::Duration};

use gpui_kit::component::{
    ActiveTheme as _, Icon, Selectable as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use gpui_kit::{
    Context, Entity, FocusHandle, FontWeight, IntoElement, Render, SharedString, Subscription,
    Window, assets::IconName, div, prelude::*, px,
};
use time::{OffsetDateTime, UtcOffset};

use sticky_memo_domain::{Note, StickyColor};
use sticky_memo_storage::StorageMode;

use crate::{
    FocusSearch, NewStickyNote,
    app_state::AppStore,
    relative_time::{format_relative_time, local_now},
    shortcuts::LocalShortcut,
    theme::{hub_danger, hub_danger_button, open_indicator, sticky_theme},
};

/// 메모 검색과 색상 필터를 제공하고 목록을 표시합니다.
pub(crate) struct NoteHubView {
    store: Entity<AppStore>,
    focus: FocusHandle,
    local_offset: UtcOffset,
    search_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
    _clock: gpui_kit::Task<()>,
}

impl fmt::Debug for NoteHubView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NoteHubView")
            .field("store_id", &self.store.entity_id())
            .field("search_input_id", &self.search_input.entity_id())
            .finish_non_exhaustive()
    }
}

impl NoteHubView {
    /// 검색 입력과 메모 목록을 연결하고 상대 시간 표시를 매분 갱신합니다.
    pub(crate) fn new(
        store: Entity<AppStore>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        window.set_window_title("Sticky Memo");
        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("메모 검색")
                .default_value(&store.read(cx).filter().search)
        });
        let search = cx.subscribe(&search_input, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let value = input.read(cx).text().to_string();
                this.store
                    .update(cx, |store, cx| store.set_search(value, cx));
            }
        });
        let changes = cx.observe(&store, |_, _, cx| cx.notify());
        let clock = cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                if view.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            focus,
            local_offset: store.read(cx).now_local().offset(),
            store,
            search_input,
            _subscriptions: vec![search, changes],
            _clock: clock,
        }
    }

    /// 현재 색상 필터를 적용해 새 메모를 엽니다.
    fn new_note(&self, cx: &mut Context<'_, Self>) {
        self.store.update(cx, |store, cx| {
            store.create_and_open_note(store.filter().color.unwrap_or_default(), cx);
        });
    }

    fn new_button(id: &'static str, cx: &Context<'_, Self>) -> Button {
        Button::new(id)
            .small()
            .primary()
            .icon(IconName::Plus)
            .tooltip(format!("새 메모 ({})", LocalShortcut::NewNote.label()))
            .on_click(cx.listener(|this, _, _, cx| this.new_note(cx)))
    }

    fn header(&self, cx: &Context<'_, Self>) -> TitleBar {
        let store = self.store.read(cx);
        let enabled = store.auto_start_enabled();
        TitleBar::new()
            .child(
                div()
                    .flex()
                    .items_center()
                    .pl_2()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child("Sticky Memo"),
                    )
                    .when(
                        matches!(store.storage_mode(), StorageMode::Portable),
                        |row| {
                            row.child(
                                div()
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(cx.theme().secondary)
                                    .text_xs()
                                    .px_2()
                                    .child("포터블"),
                            )
                        },
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pr_2()
                    .occlude()
                    .child(
                        Button::new("startup")
                            .small()
                            .ghost()
                            .selected(enabled)
                            .toggled(enabled)
                            .icon(IconName::Power)
                            .tooltip(if enabled {
                                "로그인 시 자동 실행: 켜짐"
                            } else {
                                "로그인 시 자동 실행: 꺼짐"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.update(cx, AppStore::toggle_auto_start);
                            })),
                    )
                    .child(Self::new_button("new", cx)),
            )
    }

    fn filters(&self, filtered: bool, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let store = self.store.read(cx);
        let selected = store.filter().color;
        let ring = cx.theme().foreground;
        let count = if filtered {
            format!("{} / {}", store.notes().len(), store.total())
        } else {
            format!("{}개", store.total())
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                Button::new("all")
                    .xsmall()
                    .ghost()
                    .selected(selected.is_none())
                    .toggled(selected.is_none())
                    .label("전체")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store
                            .update(cx, |store, cx| store.set_color_filter(None, cx));
                    })),
            )
            .children(StickyColor::ALL.map(|color| {
                let checked = selected == Some(color);
                let palette = sticky_theme(color);
                div()
                    .id(color.as_str())
                    .flex_shrink_0()
                    .rounded_full()
                    .border_2()
                    .border_color(if checked {
                        ring
                    } else {
                        cx.theme().transparent
                    })
                    .hover(move |s| s.border_color(ring.opacity(0.6)))
                    .p(px(2.0))
                    .cursor_pointer()
                    .tooltip(move |window, cx| {
                        Tooltip::new(crate::theme::color_label(color)).build(window, cx)
                    })
                    .child(
                        div()
                            .size(px(14.0))
                            .rounded_full()
                            .border_1()
                            .border_color(palette.border)
                            .bg(palette.swatch),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store.update(cx, |store, cx| {
                            store.set_color_filter((!checked).then_some(color), cx);
                        });
                    }))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(count),
            )
    }

    fn reload_button(id: &'static str, cx: &Context<'_, Self>) -> Button {
        Button::new(id)
            .xsmall()
            .ghost()
            .label("다시 불러오기")
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.update(cx, AppStore::reload_notes);
            }))
    }

    fn error_banner(
        error: &'static str,
        load_failed: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement + use<> {
        let danger = hub_danger(cx.theme().is_dark());
        div()
            .px_3()
            .py_1()
            .text_xs()
            .bg(danger.opacity(0.08))
            .text_color(danger)
            .flex()
            .items_center()
            .gap_1()
            .child(div().flex_1().child(error))
            .when(load_failed, |banner| {
                banner.child(Self::reload_button("reload-notes", cx))
            })
            .child(
                Button::new("dismiss-error")
                    .xsmall()
                    .ghost()
                    .label("닫기")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.update(cx, AppStore::clear_error);
                    })),
            )
    }

    /// 메모 요약과 창 상태를 목록 카드로 표시합니다.
    fn card(
        note: &Note,
        opened: bool,
        pinned: bool,
        now: OffsetDateTime,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement + use<> {
        let sticky = sticky_theme(note.color);
        let id = note.id;
        let stats = note.checklist_stats();
        let preview = note.preview();
        let muted = cx.theme().muted_foreground;
        let hover = cx.theme().secondary.opacity(0.5);
        let title = div()
            .flex()
            .h_6()
            .items_center()
            .gap_1p5()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(note.title()),
            )
            .when(pinned, |row| {
                row.child(Icon::new(IconName::Pin).xsmall().text_color(muted))
            })
            .child(div().flex_1())
            .when(opened, |row| {
                row.child(
                    div()
                        .size(px(8.0))
                        .rounded_full()
                        .bg(open_indicator(sticky.swatch, cx.theme().background))
                        .flex_shrink_0(),
                )
            })
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(muted)
                    .child(format_relative_time(note.updated_at, now)),
            );
        let content = div()
            .id(SharedString::from(id.to_string()))
            .flex_1()
            .min_w_0()
            .px_3()
            .py_2()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.open_sticky_window(id, cx));
            }))
            .child(title)
            .when(!preview.is_empty(), |card| {
                card.child(
                    div()
                        .mt_1()
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(preview),
                )
            })
            .when(stats.total > 0, |card| {
                card.child(
                    div()
                        .mt_1()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_xs()
                        .text_color(muted)
                        .child(Icon::new(IconName::ListChecks).xsmall())
                        .child(format!("{}/{}", stats.completed, stats.total)),
                )
            });
        let delete = Button::new(SharedString::from(format!("delete-{id}")))
            .small()
            .custom(hub_danger_button(cx))
            .icon(IconName::Trash)
            .tooltip("삭제")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.soft_delete_note(id, cx));
            }));
        div()
            .mb_2()
            .rounded_lg()
            .overflow_hidden()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(div().h(px(3.0)).w_full().bg(sticky.swatch))
            .child(
                div()
                    .flex()
                    .items_start()
                    .hover(move |s| s.bg(hover))
                    .child(content)
                    .child(div().pt_2().pr_2().child(delete)),
            )
    }
}

impl Render for NoteHubView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let filtered = store.filter().color.is_some() || !store.filter().search.is_empty();
        let load_failed = store.is_load_failed();
        let now = local_now(self.local_offset);
        let list = div()
            .id("notes")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .when(store.notes().is_empty(), |list| {
                let empty = div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground);
                list.child(if load_failed {
                    empty
                        .child("메모 목록을 불러오지 못했습니다.")
                        .child(Self::reload_button("reload-empty-notes", cx))
                } else if filtered {
                    empty.child("조건에 맞는 메모가 없습니다.")
                } else {
                    empty
                        .child("아직 메모가 없습니다.")
                        .child(Self::new_button("first-note", cx).label("새 메모"))
                })
            })
            .children(store.notes().iter().map(|note| {
                Self::card(
                    note,
                    store.is_window_open(note.id),
                    store.effective_pinned(note),
                    now,
                    cx,
                )
            }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &NewStickyNote, _, cx| this.new_note(cx)))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.search_input
                    .update(cx, |input, cx| input.focus(window, cx));
            }))
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.header(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .px_3()
                    .pt_3()
                    .pb_2()
                    .gap_2p5()
                    .child(
                        div()
                            .id("search")
                            .tooltip(|window, cx| {
                                let shortcut = LocalShortcut::FocusSearch.label();
                                Tooltip::new(format!("메모 검색 ({shortcut})")).build(window, cx)
                            })
                            .child(
                                Input::new(&self.search_input)
                                    .small()
                                    .prefix(
                                        Icon::new(IconName::Search)
                                            .xsmall()
                                            .text_color(cx.theme().muted_foreground),
                                    )
                                    .cleanable(true),
                            ),
                    )
                    .child(self.filters(filtered, cx))
                    .child(list),
            )
            .when_some(store.last_error(), |root, error| {
                root.child(Self::error_banner(error, load_failed, cx))
            })
    }
}
