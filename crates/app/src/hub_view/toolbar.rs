//! 허브 창의 타이틀바와 검색 입력, 메모 필터를 구성합니다.

use gpui_kit::component::{
    ActiveTheme as _, Icon, Selectable as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    input::Input,
    tooltip::Tooltip,
};
use gpui_kit::{Div, SharedString, Window, assets::IconName, base::Toggle, div, prelude::*, px};

use sticky_memo_domain::{NoteColor, StickyColor};

use super::{NoteHubView, text_box};
use crate::{
    app_state::AppStore,
    shortcuts::LocalShortcut,
    theme::{self, HubSurface, layout, radius, space, sticky_theme, typography},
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

    /// 타이틀바에 앱 제목과 설정·새 메모 버튼을 표시합니다.
    pub(super) fn header(&self, hub: &HubSurface, cx: &Context<'_, Self>) -> TitleBar {
        TitleBar::new()
            .bg(hub.canvas)
            .border_color(hub.card_border)
            .child(
                text_box(typography::TITLE, hub.text)
                    .min_w_0()
                    .truncate()
                    .child("Sticky Memo"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::XS))
                    .pr(px(layout::HUB_BODY_X))
                    .occlude()
                    .child(self.settings_popover(hub))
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
            .gap(px(space::XS))
            .child(
                Button::new("all")
                    .xsmall()
                    .ghost()
                    .rounded(px(radius::CONTROL))
                    .selected(all)
                    .toggled(all)
                    .label("전체")
                    .tooltip("전체 메모 보기")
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
                    .tooltip("상단 고정 메모만 보기")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pinned_only = !this.pinned_only;
                        cx.notify();
                    })),
            )
            .child(self.color_filters(hub, cx))
            .child(
                text_box(typography::CAPTION, hub.muted_text)
                    .flex_shrink_0()
                    .text_right()
                    .child(count),
            )
    }

    fn color_filters(&self, hub: &HubSurface, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let store = self.store.read(cx);
        let selected = store.filter().color;
        let built_in = StickyColor::ALL.into_iter().map(|color| {
            (
                NoteColor::BuiltIn(color),
                sticky_theme(color),
                SharedString::from(theme::color_label(color)),
            )
        });
        let custom = store.color_presets().iter().map(|preset| {
            (
                NoteColor::Custom(preset.id),
                theme::derive_custom_sticky_theme(preset.background_rgb).theme,
                SharedString::from(preset.name.clone()),
            )
        });
        // 색상이 많아도 목록을 볼 수 있도록 세 줄을 넘으면 스크롤합니다.
        let diameter = layout::SWATCH_COMPACT + 2.0 * (layout::SWATCH_RING_GAP + space::XXS);
        div()
            .id("color-filters")
            .flex_1()
            .min_w_0()
            .max_h(px(3.0 * diameter + 2.0 * space::XS))
            .overflow_y_scroll()
            .flex()
            .flex_wrap()
            .gap(px(space::XS))
            .children(built_in.chain(custom).map(|(color, palette, label)| {
                let checked = selected == Some(color);
                let store = self.store.clone();
                let focus_ring = cx.theme().ring;
                Toggle::new(color.to_string())
                    .pressed(checked)
                    .accessibility_label(label.clone())
                    .flex_shrink_0()
                    .rounded_full()
                    .border_2()
                    .border_color(if checked {
                        hub.text
                    } else {
                        cx.theme().transparent
                    })
                    .when(!checked, |ring| {
                        ring.hover(move |s| {
                            s.border_color(
                                hub.muted_text.opacity(layout::SWATCH_HOVER_RING_OPACITY),
                            )
                        })
                    })
                    .p(px(layout::SWATCH_RING_GAP))
                    .focus_visible(move |s| s.border_color(focus_ring))
                    .cursor_pointer()
                    .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
                    .child(
                        div()
                            .size(px(layout::SWATCH_COMPACT))
                            .rounded_full()
                            .border_1()
                            .border_color(palette.border)
                            .bg(palette.swatch),
                    )
                    .on_change(move |next_pressed, _, _, cx| {
                        store.update(cx, |store, cx| {
                            store.set_color_filter(next_pressed.then_some(color), cx);
                        });
                    })
            }))
    }

    /// 고정·색상 필터와 검색어를 함께 초기화합니다.
    pub(super) fn reset_filters(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.pinned_only = false;
        // set_value는 Change 이벤트를 보내지 않으므로 저장소의 검색어도 직접 비웁니다.
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.store.update(cx, AppStore::reset_filters);
    }
}
