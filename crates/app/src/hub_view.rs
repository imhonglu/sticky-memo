use std::{fmt, time::Duration};

use gpui_kit::component::{
    ActiveTheme as _, Icon, Selectable as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use gpui_kit::{
    Context, Div, Entity, FocusHandle, FontWeight, IntoElement, Render, SharedString, Subscription,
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
    theme::{
        self, HubSurface, hub_danger_button, open_indicator_on_hub, radius, spacing, sticky_theme,
        typography,
    },
};

// AppStore는 오류 종류를 노출하지 않으므로 목록 오류만 이 문구로 식별합니다.
const LOAD_ERROR: &str = "메모 목록을 불러오지 못했습니다.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EmptyState {
    LoadFailed,
    NoNotes,
    NoMatches,
}

impl EmptyState {
    fn for_list(visible: usize, total: usize, filtered: bool, load_failed: bool) -> Option<Self> {
        if visible > 0 {
            None
        } else if load_failed {
            Some(Self::LoadFailed)
        } else if total == 0 && !filtered {
            Some(Self::NoNotes)
        } else {
            Some(Self::NoMatches)
        }
    }
}

fn banner_error(empty: Option<EmptyState>, error: Option<&str>) -> Option<&str> {
    error.filter(|&message| empty != Some(EmptyState::LoadFailed) || message != LOAD_ERROR)
}

fn caption() -> Div {
    div()
        .text_size(px(typography::CAPTION_SIZE))
        .line_height(px(typography::CAPTION_LINE_HEIGHT))
}

fn card_title(hub: &HubSurface) -> Div {
    div()
        .text_size(px(typography::CARD_TITLE_SIZE))
        .line_height(px(typography::CARD_TITLE_LINE_HEIGHT))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(hub.text)
}

fn preview_text(hub: &HubSurface) -> Div {
    div()
        .text_size(px(typography::CARD_PREVIEW_SIZE))
        .line_height(px(typography::CARD_PREVIEW_LINE_HEIGHT))
        .text_color(hub.secondary_text)
}

/// 메모 검색과 색상·고정 필터를 제공하고 목록을 표시합니다.
pub(crate) struct NoteHubView {
    store: Entity<AppStore>,
    focus: FocusHandle,
    local_offset: UtcOffset,
    search_input: Entity<InputState>,
    pinned_only: bool,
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
        let appearance = window.observe_window_appearance(theme::sync_system_appearance_if_changed);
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
            pinned_only: false,
            _subscriptions: vec![search, changes, appearance],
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
            .rounded(px(radius::CONTROL))
            .icon(IconName::Plus)
            .tooltip(format!("새 메모 ({})", LocalShortcut::NewNote.label()))
            .on_click(cx.listener(|this, _, _, cx| this.new_note(cx)))
    }

    fn header(&self, hub: &HubSurface, cx: &Context<'_, Self>) -> TitleBar {
        let store = self.store.read(cx);
        let enabled = store.auto_start_enabled();
        TitleBar::new()
            .bg(hub.canvas)
            .border_color(hub.card_border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(typography::TITLE_HUB_SIZE))
                            .line_height(px(typography::TITLE_HUB_LINE_HEIGHT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(hub.text)
                            .truncate()
                            .child("Sticky Memo"),
                    )
                    .when(
                        matches!(store.storage_mode(), StorageMode::Portable),
                        |row| {
                            row.child(
                                caption()
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(hub.badge_bg)
                                    .text_color(hub.badge_text)
                                    .px_2()
                                    .py_0p5()
                                    .font_weight(FontWeight::SEMIBOLD)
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
                    .pr_3()
                    .occlude()
                    .child(
                        Button::new("startup")
                            .small()
                            .ghost()
                            .rounded(px(radius::CONTROL))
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

    fn filters(
        &self,
        hub: &HubSurface,
        filtered: bool,
        visible: usize,
        cx: &Context<'_, Self>,
    ) -> Div {
        let store = self.store.read(cx);
        let selected = store.filter().color;
        let all = !self.pinned_only && selected.is_none();
        let count = if filtered {
            format!("{visible} / {}", store.total())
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
                    .rounded(px(radius::CONTROL))
                    .selected(all)
                    .toggled(all)
                    .label("전체")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pinned_only = false;
                        this.store
                            .update(cx, |store, cx| store.set_color_filter(None, cx));
                    })),
            )
            .child(
                Button::new("pinned")
                    .xsmall()
                    .ghost()
                    .rounded(px(radius::CONTROL))
                    .selected(self.pinned_only)
                    .toggled(self.pinned_only)
                    .label("고정")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pinned_only = !this.pinned_only;
                        cx.notify();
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
                        hub.text
                    } else {
                        cx.theme().transparent
                    })
                    .when(!checked, |ring| {
                        ring.hover(move |s| s.border_color(hub.muted_text.opacity(0.6)))
                    })
                    .p(px(2.0))
                    .cursor_pointer()
                    .tooltip(move |window, cx| {
                        Tooltip::new(theme::color_label(color)).build(window, cx)
                    })
                    .child(
                        div()
                            .size(px(spacing::SWATCH_COMPACT))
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
                caption()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_color(hub.muted_text)
                    .child(count),
            )
    }

    fn reload_button(id: &'static str, cx: &Context<'_, Self>) -> Button {
        Button::new(id)
            .xsmall()
            .ghost()
            .rounded(px(radius::CONTROL))
            .text_color(theme::hub_danger(cx.theme().is_dark()))
            .label("다시 불러오기")
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.update(cx, AppStore::reload_notes);
            }))
    }

    fn error_banner(
        hub: &HubSurface,
        error: &'static str,
        load_failed: bool,
        cx: &Context<'_, Self>,
    ) -> Div {
        caption()
            .bg(hub.danger_bg)
            .border_1()
            .border_color(hub.danger_border)
            .rounded(px(radius::SURFACE))
            .px_2p5()
            .py_1p5()
            .text_color(hub.danger)
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_1()
            .child(div().flex_1().min_w_0().child(error))
            .when(load_failed, |banner| {
                banner.child(Self::reload_button("reload-notes", cx))
            })
            .child(
                Button::new("dismiss-error")
                    .xsmall()
                    .ghost()
                    .rounded(px(radius::CONTROL))
                    .label("닫기")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.update(cx, AppStore::clear_error);
                    })),
            )
    }

    fn reset_filters(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.pinned_only = false;
        // set_value는 Change 이벤트를 보내지 않으므로 저장소의 검색어도 직접 비웁니다.
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.store.update(cx, |store, cx| {
            if store.filter().color.is_some() {
                store.set_color_filter(None, cx);
            }
            if !store.filter().search.is_empty() {
                store.set_search(String::new(), cx);
            }
        });
        cx.notify();
    }

    fn empty_state(state: EmptyState, hub: &HubSurface, cx: &Context<'_, Self>) -> Div {
        let empty = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .text_center();
        match state {
            EmptyState::LoadFailed => empty
                .child(card_title(hub).child("메모를 다시 불러오세요"))
                .child(caption().text_color(hub.danger).child(LOAD_ERROR))
                .child(Self::reload_button("reload-empty-notes", cx)),
            EmptyState::NoNotes => empty
                .child(card_title(hub).child("아직 메모가 없습니다"))
                .child(
                    caption()
                        .text_color(hub.muted_text)
                        .child("새 메모를 만들어 바탕화면에 붙여 두세요."),
                )
                .child(Self::new_button("first-note", cx).label("새 메모")),
            EmptyState::NoMatches => empty
                .child(preview_text(hub).child("조건에 맞는 메모가 없습니다."))
                .child(
                    Button::new("reset-filters")
                        .small()
                        .secondary()
                        .rounded(px(radius::CONTROL))
                        .label("필터 초기화")
                        .on_click(
                            cx.listener(|this, _, window, cx| this.reset_filters(window, cx)),
                        ),
                ),
        }
    }

    fn card_heading(
        note: &Note,
        opened: bool,
        pinned: bool,
        now: OffsetDateTime,
        sticky: &theme::StickyThemeColors,
        hub: &HubSurface,
    ) -> Div {
        div()
            .flex()
            .h_6()
            .items_center()
            .gap_1p5()
            .child(card_title(hub).min_w_0().truncate().child(note.title()))
            .when(pinned, |row| {
                row.child(Icon::new(IconName::Pin).xsmall().text_color(hub.muted_text))
            })
            .child(div().flex_1())
            .when(opened, |row| {
                let indicator = open_indicator_on_hub(sticky.swatch, hub);
                row.child(
                    div()
                        .size(px(spacing::OPEN_DOT_SIZE))
                        .rounded_full()
                        .bg(indicator)
                        .flex_shrink_0(),
                )
            })
            .child(
                caption()
                    .flex_shrink_0()
                    .text_color(hub.muted_text)
                    .child(format_relative_time(note.updated_at, now)),
            )
    }

    /// 메모 요약과 창 상태를 목록 카드로 표시합니다.
    fn card(
        note: &Note,
        opened: bool,
        pinned: bool,
        now: OffsetDateTime,
        hub: &HubSurface,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement + use<> {
        let sticky = sticky_theme(note.color);
        let id = note.id;
        let stats = note.checklist_stats();
        let preview = note.preview();
        let content = div()
            .id(SharedString::from(id.to_string()))
            .flex_1()
            .min_w_0()
            .px_3()
            .py_2p5()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.open_sticky_window(id, cx));
            }))
            .child(Self::card_heading(note, opened, pinned, now, &sticky, hub))
            .when(!preview.is_empty(), |card| {
                card.child(preview_text(hub).mt_1().truncate().child(preview))
            })
            .when(stats.total > 0, |card| {
                card.child(
                    div().mt_1p5().flex().child(
                        caption()
                            .flex()
                            .items_center()
                            .gap_1()
                            .bg(hub.badge_bg)
                            .text_color(hub.badge_text)
                            .rounded(px(radius::CONTROL))
                            .px_1p5()
                            .py_0p5()
                            .child(Icon::new(IconName::Check).xsmall())
                            .child(format!("{}/{}", stats.completed, stats.total)),
                    ),
                )
            });
        let delete = Button::new(SharedString::from(format!("delete-{id}")))
            .small()
            .custom(hub_danger_button(cx))
            .rounded(px(radius::CONTROL))
            .icon(IconName::Trash)
            .tooltip("삭제")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.soft_delete_note(id, cx));
            }));
        div()
            .mb_2()
            .rounded(px(radius::CARD))
            .overflow_hidden()
            .border_1()
            .border_color(hub.card_border)
            .bg(hub.card)
            .hover(move |s| s.bg(hub.card_hover).border_color(hub.card_hover_border))
            .child(
                div()
                    .h(px(spacing::HUB_CARD_BAR_HEIGHT))
                    .w_full()
                    .bg(sticky.swatch),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .child(content)
                    .child(div().pt_2p5().pr_2p5().child(delete)),
            )
    }
}

impl Render for NoteHubView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let hub = theme::hub_surface(cx.theme().is_dark());
        let store = self.store.read(cx);
        let filtered =
            self.pinned_only || store.filter().color.is_some() || !store.filter().search.is_empty();
        let load_failed = store.is_load_failed();
        let now = local_now(self.local_offset);
        let mut visible = 0;
        let mut list = div().id("notes").flex_1().min_h_0().overflow_y_scroll();
        for note in store.notes() {
            let pinned = store.effective_pinned(note);
            if self.pinned_only && !pinned {
                continue;
            }
            visible += 1;
            list = list.child(Self::card(
                note,
                store.is_window_open(note.id),
                pinned,
                now,
                &hub,
                cx,
            ));
        }
        let empty = EmptyState::for_list(visible, store.total(), filtered, load_failed);
        let banner = banner_error(empty, store.last_error());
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
            .bg(hub.canvas)
            .text_color(hub.text)
            .child(self.header(&hub, cx))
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
                                    .bg(hub.card)
                                    .border_color(hub.card_border)
                                    .rounded(px(radius::SURFACE))
                                    .prefix(
                                        Icon::new(IconName::Search)
                                            .xsmall()
                                            .text_color(hub.muted_text),
                                    )
                                    .cleanable(true),
                            ),
                    )
                    .child(self.filters(&hub, filtered, visible, cx))
                    .when_some(banner, |content, error| {
                        content.child(Self::error_banner(
                            &hub,
                            error,
                            load_failed && visible > 0,
                            cx,
                        ))
                    })
                    .child(list.when_some(empty, |list, state| {
                        list.child(Self::empty_state(state, &hub, cx))
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_unfiltered_empty_catalog_prompts_for_a_first_note() {
        assert_eq!(
            EmptyState::for_list(0, 0, false, false),
            Some(EmptyState::NoNotes)
        );
        for total in [0, 3] {
            assert_eq!(
                EmptyState::for_list(0, total, true, false),
                Some(EmptyState::NoMatches)
            );
        }
        assert_eq!(EmptyState::for_list(1, 3, true, false), None);
    }

    #[test]
    fn empty_load_failure_only_replaces_the_catalog_error_banner() {
        let empty = EmptyState::for_list(0, 0, true, true);
        assert_eq!(empty, Some(EmptyState::LoadFailed));
        assert_eq!(banner_error(empty, Some(LOAD_ERROR)), None);
        let other = Some("작업을 완료하지 못했습니다.");
        assert_eq!(banner_error(empty, other), other);
        assert_eq!(banner_error(Some(EmptyState::NoNotes), other), other);

        let populated = EmptyState::for_list(1, 1, false, true);
        assert_eq!(populated, None);
        assert_eq!(banner_error(populated, Some(LOAD_ERROR)), Some(LOAD_ERROR));
    }
}
