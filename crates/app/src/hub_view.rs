//! 허브 창의 상태와 구독을 관리하고 메모 목록을 구성합니다.

mod card;
mod feedback;
mod settings;
mod toolbar;

use std::{fmt, time::Duration};

use gpui_kit::component::{
    ActiveTheme as _,
    input::{InputEvent, InputState},
};
use gpui_kit::{Div, Entity, FocusHandle, Hsla, Subscription, Window, div, prelude::*, px};

use self::feedback::{EmptyState, banner_error};
use crate::{
    app_state::AppStore,
    shortcuts::{FocusSearch, NewStickyNote},
    theme::{self, HubSurface, fonts::FontCatalog, layout, radius, typography},
};

/// 허브 문구에 역할별 글자 크기와 행간, 굵기, 색상을 적용합니다.
pub(super) fn text_box(scale: typography::TypeScale, color: Hsla) -> Div {
    div()
        .text_size(px(scale.size))
        .line_height(px(scale.line_height))
        .font_weight(scale.weight)
        .text_color(color)
}

/// 체크리스트 진행률 칩과 단축키 키캡에 공통 배지 서식을 적용합니다.
pub(super) fn badge_pill(hub: &HubSurface) -> Div {
    text_box(typography::CAPTION, hub.badge_text)
        .rounded(px(radius::CONTROL))
        .bg(hub.badge_bg)
        .px(px(layout::BADGE_X))
        .py(px(layout::BADGE_Y))
}

/// 메모 검색과 색상·고정 필터를 제공하고 목록을 표시합니다.
pub(crate) struct NoteHubView {
    store: Entity<AppStore>,
    focus: FocusHandle,
    search_input: Entity<InputState>,
    font_catalog: FontCatalog,
    font_search: Entity<InputState>,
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
                .clean_on_escape()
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
        let font_catalog = FontCatalog::from_system_fonts(cx.text_system().all_font_names());
        let font_search = cx.new(|cx| {
            InputState::new(window, cx)
                .clean_on_escape()
                .placeholder("글꼴 검색...")
        });
        let font_changes = cx.subscribe(&font_search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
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
            store,
            search_input,
            font_catalog,
            font_search,
            pinned_only: false,
            _subscriptions: vec![search, font_changes, changes, appearance],
            _clock: clock,
        }
    }

    /// 현재 색상 필터를 적용해 새 메모를 엽니다.
    fn new_note(&self, cx: &mut Context<'_, Self>) {
        self.store.update(cx, |store, cx| {
            store.create_and_open_note(store.filter().color.unwrap_or_default(), cx);
        });
    }
}

impl Render for NoteHubView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let hub = theme::hub_surface(cx.theme().is_dark());
        let store = self.store.read(cx);
        let filtered = self.pinned_only
            || store.filter().color.is_some()
            || !store.filter().search.trim().is_empty();
        let load_failed = store.is_load_failed();
        let now = store.now_local();
        let mut visible = 0;
        let mut list = div()
            .id("notes")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(layout::HUB_CARD_GAP))
            .overflow_y_scroll();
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
                store.settings().body_font_family.as_deref(),
                &hub,
                cx,
            ));
        }
        let empty = EmptyState::for_list(visible, store.total(), filtered, load_failed);
        let banner = banner_error(
            empty,
            store.last_error(),
            store.is_last_error_catalog_load(),
        );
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
                    .px(px(layout::HUB_BODY_X))
                    .pt(px(layout::HUB_BODY_TOP))
                    .pb(px(layout::HUB_BODY_BOTTOM))
                    .gap(px(layout::HUB_SECTION_GAP))
                    .child(self.search_bar(&hub))
                    .child(self.filters(&hub, filtered, visible, cx))
                    .when_some(banner, |content, error| {
                        content.child(Self::error_banner(
                            &hub,
                            error,
                            load_failed && visible > 0,
                            cx,
                        ))
                    })
                    .when(store.last_deleted().is_some(), |content| {
                        content.child(Self::undo_delete_banner(&hub, cx))
                    })
                    .child(list.when_some(empty, |list, state| {
                        list.child(Self::empty_state(state, &hub, cx))
                    })),
            )
    }
}
