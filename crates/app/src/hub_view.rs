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
use time::OffsetDateTime;

use sticky_memo_domain::{Note, StickyColor};
use sticky_memo_storage::StorageMode;

use crate::{
    FocusSearch, NewStickyNote,
    app_state::{AppStore, shortcut_label},
    theme::{hub_danger, hub_danger_button, open_indicator, sticky_theme},
};

/// 현재 시각의 시간대를 기준으로 수정 시각을 상대 시간이나 날짜로 표시합니다.
fn format_relative_time(updated_at: OffsetDateTime, now: OffsetDateTime) -> String {
    let elapsed = now - updated_at;
    if elapsed.is_negative() {
        return "방금 전".into();
    }
    let date = updated_at.to_offset(now.offset()).date();
    if date == now.date() {
        if elapsed.whole_minutes() == 0 {
            "방금 전".into()
        } else if elapsed.whole_hours() == 0 {
            format!("{}분 전", elapsed.whole_minutes())
        } else {
            format!("{}시간 전", elapsed.whole_hours())
        }
    } else if Some(date) == now.date().previous_day() {
        "어제".into()
    } else if date.year() == now.year() {
        format!("{}월 {}일", u8::from(date.month()), date.day())
    } else {
        format!(
            "{}.{:02}.{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        )
    }
}

/// 메모 검색과 색상 필터를 제공하고 목록을 표시합니다.
pub(crate) struct NoteHubView {
    store: Entity<AppStore>,
    focus: FocusHandle,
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
            .tooltip(format!("새 메모 ({})", shortcut_label('N')))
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

    fn error_banner(error: &'static str, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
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
        let now = store.now_local();
        let list = div()
            .id("notes")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .when(store.notes().is_empty(), |list| {
                list.child(
                    div()
                        .size_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(if filtered {
                            "조건에 맞는 메모가 없습니다."
                        } else {
                            "아직 메모가 없습니다."
                        })
                        .when(!filtered, |empty| {
                            empty.child(Self::new_button("first-note", cx).label("새 메모"))
                        }),
                )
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
                                Tooltip::new(format!("메모 검색 ({})", shortcut_label('F')))
                                    .build(window, cx)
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
                root.child(Self::error_banner(error, cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use time::{Date, Duration, Month, UtcOffset};

    use super::*;

    #[test]
    fn relative_time_uses_calendar_days_and_handles_clock_skew() {
        let now = Date::from_calendar_date(2026, Month::January, 4)
            .unwrap()
            .with_hms(12, 0, 0)
            .unwrap()
            .assume_utc();
        for (age, expected) in [
            (Duration::hours(-1), "방금 전"),
            (Duration::seconds(59), "방금 전"),
            (Duration::minutes(1), "1분 전"),
            (Duration::hours(2), "2시간 전"),
            (Duration::hours(13), "어제"),
            (Duration::days(2), "1월 2일"),
            (Duration::days(365), "2025.01.04"),
        ] {
            assert_eq!(format_relative_time(now - age, now), expected);
        }
    }

    #[test]
    fn relative_time_uses_korean_midnight_even_at_new_year() {
        let korea = UtcOffset::from_hms(9, 0, 0).unwrap();
        for (month, day) in [(Month::July, 4), (Month::January, 1)] {
            let now = Date::from_calendar_date(2026, month, day)
                .unwrap()
                .with_hms(0, 10, 0)
                .unwrap()
                .assume_offset(korea);
            let updated = (now - Duration::minutes(20)).to_offset(UtcOffset::UTC);
            assert_eq!(format_relative_time(updated, now), "어제");
            let expected = if month == Month::January {
                "2025.12.30"
            } else {
                "7월 2일"
            };
            assert_eq!(
                format_relative_time(updated - Duration::days(1), now),
                expected
            );
        }
    }
}
