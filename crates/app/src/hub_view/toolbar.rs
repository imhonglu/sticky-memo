//! 허브 창의 타이틀바와 검색 입력, 메모 필터를 구성합니다.

use gpui_kit::component::{
    ActiveTheme as _, Icon, Selectable as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    input::Input,
    tooltip::Tooltip,
};
use gpui_kit::{
    Context, Div, FontWeight, IntoElement, Window, assets::IconName, div, prelude::*, px,
};

use sticky_memo_domain::StickyColor;
use sticky_memo_storage::StorageMode;

use super::{NoteHubView, caption};
use crate::{
    app_state::AppStore,
    shortcuts::LocalShortcut,
    theme::{self, HubSurface, radius, spacing, sticky_theme, typography},
};

impl NoteHubView {
    /// 타이틀바와 빈 상태에서 사용하는 새 메모 버튼을 만듭니다.
    pub(super) fn new_button(id: &'static str, cx: &Context<'_, Self>) -> Button {
        Button::new(id)
            .small()
            .primary()
            .rounded(px(radius::CONTROL))
            .icon(IconName::Plus)
            .tooltip(format!("새 메모 ({})", LocalShortcut::NewNote.label()))
            .on_click(cx.listener(|this, _, _, cx| this.new_note(cx)))
    }

    /// 타이틀바에 저장 모드와 자동 실행·새 메모 버튼을 표시합니다.
    pub(super) fn header(&self, hub: &HubSurface, cx: &Context<'_, Self>) -> TitleBar {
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

    /// 검색 입력에 단축키 안내와 지우기 버튼을 표시합니다.
    pub(super) fn search_bar(&self, hub: &HubSurface) -> impl IntoElement + use<> {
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
            )
    }

    /// 고정·색상 필터와 표시 중인 메모 개수를 구성합니다.
    pub(super) fn filters(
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

    /// 고정·색상 필터와 검색어를 함께 초기화합니다.
    pub(super) fn reset_filters(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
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
}
