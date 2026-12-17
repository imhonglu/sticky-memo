//! 허브 창 설정 팝오버에 본문 모양, 자동 실행 스위치와 단축키 목록을 표시합니다.

use std::rc::Rc;

use gpui_kit::component::{
    Icon, Selectable as _, Sizable as _, TITLE_BAR_HEIGHT,
    button::{Button, ButtonVariants as _},
    input::Input,
    popover::{Popover, PopoverState},
    switch::Switch,
};
use gpui_kit::{
    Anchor, App, ClickEvent, Div, Entity, SharedString, Window, assets::IconName, div, prelude::*,
    px,
};

use sticky_memo_domain::BodyFontSize;
use sticky_memo_platform::HotkeyConfig;

use super::{NoteHubView, badge_pill, text_box};
use crate::{
    app_state::AppStore,
    shortcuts::LocalShortcut,
    theme::{
        HubSurface,
        fonts::{FONT_PREVIEW_SAMPLE, FontCatalog, SYSTEM_DEFAULT_FONT_LABEL},
        layout, radius, space, typography,
    },
};

impl NoteHubView {
    /// 본문 모양과 자동 실행 설정, 앱 내부·전역 단축키를 표시합니다.
    pub(super) fn settings_popover(&self, hub: &HubSurface) -> Popover {
        let trigger = Button::new("settings")
            .small()
            .ghost()
            .rounded(px(radius::CONTROL))
            .icon(IconName::Settings)
            .tooltip("설정");
        let store = self.store.clone();
        let catalog = Rc::clone(&self.font_catalog);
        let font_search = self.font_search.clone();
        let hub = *hub;
        Popover::new("settings-popover")
            .anchor(Anchor::TopRight)
            .border_1()
            .border_color(hub.card_border)
            .bg(hub.card)
            .rounded(px(radius::CARD))
            .p(px(layout::POPOVER_PADDING))
            .w(px(layout::SETTINGS_POPOVER_WIDTH))
            .trigger(trigger)
            .content(move |_, window, cx| {
                let font_catalog = catalog.get_or_init(|| {
                    FontCatalog::from_system_fonts(cx.text_system().all_font_names())
                });
                let settings = store.read(cx).settings();
                let family = settings.body_font_family.as_deref();
                let size = settings.body_font_size;
                let query = font_search.read(cx).text().to_string();
                let appearance = div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap(px(space::MD))
                    .child(text_box(typography::CAPTION_STRONG, hub.muted_text).child("모양"))
                    .child(font_size_row(&hub, size, &store, cx))
                    .child(font_header(&hub, family, &store, cx))
                    .child(Input::new(&font_search).small().cleanable(true))
                    .child(font_list(&hub, font_catalog, &query, family, &store, cx))
                    .child(
                        text_box(typography::body_scale(size), hub.text)
                            .when_some(family, |el, name| el.font_family(name.to_owned()))
                            .rounded(px(radius::CONTROL))
                            .border_1()
                            .border_color(hub.card_border)
                            .bg(hub.canvas)
                            .p(px(space::MD))
                            .child(FONT_PREVIEW_SAMPLE),
                    );
                let enabled = store.read(cx).auto_start_enabled();
                let store = store.clone();
                let switch = Switch::new("auto-start-switch")
                    .small()
                    .checked(enabled)
                    .accessibility_label("시작 시 자동 실행")
                    .on_change(cx.listener(move |_, _, _, cx| {
                        store.update(cx, AppStore::toggle_auto_start);
                        cx.notify();
                    }));
                let divider = || {
                    div()
                        .flex_shrink_0()
                        .h(px(layout::DIVIDER_THICKNESS))
                        .w_full()
                        .bg(hub.card_border)
                };
                // 최소 높이의 허브 창에서도 하단 단축키까지 스크롤할 수 있게 합니다.
                let max_height = (window.viewport_size().height
                    - TITLE_BAR_HEIGHT
                    - px(2.0 * layout::POPOVER_PADDING + space::XL))
                .max(px(160.0));
                div()
                    .id("settings-scroll")
                    .max_h(max_height)
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(space::LG))
                    .child(appearance)
                    .child(divider())
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_between()
                            .child(text_box(typography::LABEL, hub.text).child("시작 시 자동 실행"))
                            .child(switch),
                    )
                    .child(divider())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .gap(px(space::SM))
                            .child(
                                text_box(typography::CAPTION_STRONG, hub.muted_text)
                                    .child("단축키"),
                            )
                            .children(shortcut_rows(&hub)),
                    )
            })
    }
}

fn font_size_row(
    hub: &HubSurface,
    current: BodyFontSize,
    store: &Entity<AppStore>,
    cx: &Context<'_, PopoverState>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(space::XS))
        .child(
            text_box(typography::LABEL, hub.text)
                .flex_1()
                .child("본문 글자 크기"),
        )
        .children(BodyFontSize::ALL.map(|size| {
            let store = store.clone();
            let selected = size == current;
            Button::new(size.as_str())
                .small()
                .ghost()
                .rounded(px(radius::CONTROL))
                .label(size.as_str())
                .tooltip(format!("{} ({}px)", size.label(), size.as_str()))
                .selected(selected)
                .toggled(selected)
                .when(selected, |button| {
                    button
                        .bg(hub.badge_bg)
                        .border_1()
                        .border_color(hub.card_hover_border)
                        .text_color(hub.badge_text)
                })
                .on_click(cx.listener(move |_, _, _, cx| {
                    store.update(cx, |store, cx| {
                        store.set_body_font_size(size, cx);
                    });
                    cx.notify();
                }))
        }))
}

fn select_font(
    store: &Entity<AppStore>,
    family: Option<SharedString>,
    cx: &Context<'_, PopoverState>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let store = store.clone();
    cx.listener(move |_, _, _, cx| {
        store.update(cx, |store, cx| {
            store.set_body_font_family(family.as_deref().map(str::to_owned), cx);
        });
        cx.notify();
    })
}

fn font_header(
    hub: &HubSurface,
    family: Option<&str>,
    store: &Entity<AppStore>,
    cx: &Context<'_, PopoverState>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(space::SM))
        .child(
            text_box(typography::LABEL, hub.text)
                .flex_shrink_0()
                .child("본문 글꼴"),
        )
        .child(
            text_box(typography::BODY_SM, hub.secondary_text)
                .flex_1()
                .min_w_0()
                .truncate()
                .text_right()
                .child(FontCatalog::display_label(family).to_owned()),
        )
        .when(family.is_some(), |row| {
            row.child(
                Button::new("reset-font")
                    .xsmall()
                    .ghost()
                    .rounded(px(radius::CONTROL))
                    .label("기본값")
                    .on_click(select_font(store, None, cx)),
            )
        })
}

fn font_list(
    hub: &HubSurface,
    catalog: &FontCatalog,
    query: &str,
    current: Option<&str>,
    store: &Entity<AppStore>,
    cx: &Context<'_, PopoverState>,
) -> impl IntoElement + use<> {
    let hover = hub.card_hover;
    let row = |family: Option<&str>| {
        let selected = family == current;
        let label = SharedString::from(FontCatalog::display_label(family).to_owned());
        let font = family.map(|_| label.clone());
        let item_id = SharedString::from(format!("font-item-{label}"));
        div()
            .id(item_id)
            .flex()
            .items_center()
            .gap(px(space::XS))
            .px(px(space::MD))
            .py(px(space::XXS))
            .cursor_pointer()
            .hover(move |el| el.bg(hover))
            .on_click(select_font(store, font.clone(), cx))
            .child(
                text_box(typography::BODY, hub.text)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when_some(font, Styled::font_family)
                    .child(label),
            )
            .when(selected, |el| {
                el.child(Icon::new(IconName::Check).xsmall().text_color(hub.text))
            })
    };
    let mut list = div()
        .id("font-list")
        .max_h(px(144.0))
        .overflow_y_scroll()
        .border_1()
        .border_color(hub.card_border)
        .rounded(px(radius::CONTROL));
    let show_default = SYSTEM_DEFAULT_FONT_LABEL.contains(query.trim());
    let (recommended, others) = catalog.filter(query);
    if show_default {
        list = list.child(row(None));
    } else if recommended.is_empty() && others.is_empty() {
        list = list.child(
            text_box(typography::BODY_SM, hub.muted_text)
                .p(px(space::MD))
                .child("일치하는 글꼴이 없습니다."),
        );
    }
    for (title, names) in [("추천 글꼴", recommended), ("시스템 글꼴", others)] {
        if !names.is_empty() {
            list = list
                .child(
                    text_box(typography::CAPTION_STRONG, hub.muted_text)
                        .px(px(space::MD))
                        .py(px(space::XS))
                        .child(title),
                )
                .children(names.into_iter().map(|name| row(Some(name))));
        }
    }
    list
}

fn shortcut_rows(hub: &HubSurface) -> [Div; 10] {
    let global = HotkeyConfig::default();
    [
        ("새 메모", LocalShortcut::NewNote.label()),
        ("메모 목록", LocalShortcut::ShowNoteList.label()),
        ("원문 전환", LocalShortcut::TogglePreview.label()),
        ("굵게", LocalShortcut::ToggleBold.label()),
        ("기울임", LocalShortcut::ToggleItalic.label()),
        ("밑줄", LocalShortcut::ToggleUnderline.label()),
        ("상단 고정", LocalShortcut::ToggleAlwaysOnTop.label()),
        ("메모 검색", LocalShortcut::FocusSearch.label()),
        ("새 메모 (전역)", global.new_note_label.into()),
        ("목록 전환 (전역)", global.toggle_hub_label.into()),
    ]
    .map(|(action, keys)| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(text_box(typography::BODY_SM, hub.secondary_text).child(action))
            .child(badge_pill(hub).child(keys))
    })
}
