//! 스티키 창의 인라인 서식, 본문 글꼴·크기와 편집 모드 전환을 제공합니다.

use std::{cell::OnceCell, rc::Rc};

use gpui_kit::component::{
    Disableable as _, Icon, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
    popover::{Popover, PopoverState},
    tooltip::Tooltip,
};
use gpui_kit::{
    Anchor, Div, Entity, SharedString, Subscription, Window, assets::IconName, div, prelude::*, px,
};

use sticky_memo_domain::{AppSettings, BodyFontSize, InlineFormat};

use super::StickyNoteView;
use crate::{
    app_state::AppStore,
    shortcuts::LocalShortcut,
    theme::{
        StickyThemeColors,
        fonts::{FontCatalog, SYSTEM_DEFAULT_FONT_LABEL},
        layout, radius, space, sticky_icon_button, typography,
    },
};

pub(super) struct FontPicker {
    catalog: Rc<OnceCell<FontCatalog>>,
    font_search: Entity<InputState>,
}

impl FontPicker {
    pub(super) fn new(
        window: &mut Window,
        cx: &mut Context<'_, StickyNoteView>,
    ) -> (Self, Subscription) {
        // 여러 메모를 복원할 때는 목록을 열기 전까지 시스템 글꼴 열거를 미룹니다.
        let catalog = Rc::new(OnceCell::new());
        let font_search = cx.new(|cx| {
            InputState::new(window, cx)
                .clean_on_escape()
                .placeholder("글꼴 검색...")
        });
        let changes = cx.subscribe(&font_search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        (
            Self {
                catalog,
                font_search,
            },
            changes,
        )
    }

    fn popover(
        &self,
        theme: &StickyThemeColors,
        store: &Entity<AppStore>,
        cx: &Context<'_, StickyNoteView>,
    ) -> Popover {
        let family = store.read(cx).settings().body_font_family.as_deref();
        let trigger = Button::new("sticky-font")
            .xsmall()
            .rounded(px(radius::CONTROL))
            .custom(sticky_icon_button(theme, false, cx))
            .min_w_0()
            .max_w_full()
            .tooltip("본문 글꼴 선택")
            .child(
                div()
                    .min_w_0()
                    .max_w(px(84.0))
                    .truncate()
                    .text_size(px(typography::CAPTION.size))
                    .child(FontCatalog::display_label(family).to_owned()),
            );
        let theme = *theme;
        let catalog = self.catalog.clone();
        let font_search = self.font_search.clone();
        let store = store.clone();
        Popover::new("sticky-font-popover")
            .anchor(Anchor::BottomLeft)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .rounded(px(radius::CARD))
            .p(px(layout::POPOVER_COMPACT_PADDING))
            .w(px(240.0))
            .trigger(trigger)
            .content(move |_, _, cx| {
                let catalog = catalog.get_or_init(|| {
                    FontCatalog::from_system_fonts(cx.text_system().all_font_names())
                });
                let query = font_search.read(cx).text().to_string();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child(Input::new(&font_search).small().cleanable(true))
                    .child(font_list(&theme, catalog, &query, &store, cx))
            })
    }
}

fn font_list(
    theme: &StickyThemeColors,
    catalog: &FontCatalog,
    query: &str,
    store: &Entity<AppStore>,
    cx: &Context<'_, PopoverState>,
) -> impl IntoElement + use<> {
    let current = store.read(cx).settings().body_font_family.as_deref();
    let hover = theme.header;
    let row = |family: Option<&str>| {
        let selected = family == current;
        let label = FontCatalog::display_label(family).to_owned();
        let family = family.map(str::to_owned);
        let store = store.clone();
        div()
            .id(SharedString::from(format!("sticky-font-{label}")))
            .flex()
            .items_center()
            .cursor_pointer()
            .rounded(px(radius::CONTROL))
            .px(px(space::SM))
            .py(px(space::XXS))
            .text_color(theme.text)
            .hover(move |el| el.bg(hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when_some(family.clone(), Styled::font_family)
                    .child(label),
            )
            .when(selected, |el| el.child(Icon::new(IconName::Check).xsmall()))
            .on_click(cx.listener(move |state, _, window, cx| {
                if store.update(cx, |store, cx| {
                    store.set_body_font_family(family.clone(), cx)
                }) {
                    state.dismiss(window, cx);
                }
                cx.notify();
            }))
    };
    let mut list = div()
        .id("sticky-font-list")
        .max_h(px(144.0))
        .overflow_y_scroll()
        .text_size(px(typography::BODY_SM.size))
        .line_height(px(typography::BODY_SM.line_height))
        .text_color(theme.muted_text);
    let (recommended, others) = catalog.filter(query);
    if SYSTEM_DEFAULT_FONT_LABEL.contains(query.trim()) {
        list = list.child(row(None));
    } else if recommended.is_empty() && others.is_empty() {
        list = list.child("일치하는 글꼴이 없습니다.");
    }
    for (title, names) in [("추천 글꼴", recommended), ("시스템 글꼴", others)] {
        if !names.is_empty() {
            list = list
                .child(
                    div()
                        .px(px(space::SM))
                        .py(px(space::XS))
                        .text_size(px(typography::CAPTION_STRONG.size))
                        .font_weight(typography::CAPTION_STRONG.weight)
                        .child(title),
                )
                .children(names.into_iter().map(|name| row(Some(name))));
        }
    }
    list
}

impl StickyNoteView {
    fn format_buttons(theme: &StickyThemeColors, cx: &Context<'_, Self>) -> [Button; 3] {
        [
            ("B", "굵게", LocalShortcut::ToggleBold, InlineFormat::Bold),
            (
                "I",
                "기울임",
                LocalShortcut::ToggleItalic,
                InlineFormat::Italic,
            ),
            (
                "U",
                "밑줄",
                LocalShortcut::ToggleUnderline,
                InlineFormat::Underline,
            ),
        ]
        .map(|(label, name, shortcut, format)| {
            Button::new(label)
                .xsmall()
                .rounded(px(radius::CONTROL))
                .custom(sticky_icon_button(theme, false, cx))
                .w_5()
                .tooltip(format!("{name} ({})", shortcut.label()))
                .accessibility_label(name)
                .child(
                    div()
                        .text_size(px(typography::BODY_SM.size))
                        .when(format == InlineFormat::Bold, |el| {
                            el.font_weight(typography::MD_H1.weight)
                        })
                        .when(format == InlineFormat::Italic, Styled::italic)
                        .when(format == InlineFormat::Underline, Styled::underline)
                        .child(label),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.apply_inline_format(format, window, cx);
                }))
        })
    }

    pub(super) fn format_bar(
        &self,
        theme: &StickyThemeColors,
        settings: &AppSettings,
        cx: &Context<'_, Self>,
    ) -> Div {
        let button = |id: &'static str, active| {
            Button::new(id)
                .xsmall()
                .rounded(px(radius::CONTROL))
                .custom(sticky_icon_button(theme, active, cx))
        };
        let size = settings.body_font_size;
        let resize = |label, tooltip: &'static str, next: BodyFontSize| {
            button(label, false)
                .w_5()
                .label(label)
                .tooltip(tooltip)
                .disabled(size == next)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store
                        .update(cx, |store, cx| store.set_body_font_size(next, cx));
                }))
        };
        let mode = if self.raw_mode {
            "위지윅 편집"
        } else {
            "마크다운 원문"
        };
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .occlude()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.header)
            .px(px(space::MD))
            .py(px(space::XS))
            .gap(px(space::XXS))
            .children(Self::format_buttons(theme, cx))
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(layout::DIVIDER_THICKNESS))
                    .h(px(layout::SWATCH_COMPACT))
                    .bg(theme.border),
            )
            .child(
                div()
                    .min_w_0()
                    .max_w(px(84.0))
                    .overflow_hidden()
                    .child(self.font_picker.popover(theme, &self.store, cx)),
            )
            .child(resize("-", "글자 작게", size.smaller()))
            .child(
                div()
                    .id("sticky-font-size")
                    .flex_shrink_0()
                    .text_size(px(typography::CAPTION.size))
                    .line_height(px(typography::CAPTION.line_height))
                    .text_color(theme.muted_text)
                    .child(size.as_str())
                    .tooltip(move |window, cx| {
                        Tooltip::new(format!("{} ({}px)", size.label(), size.as_str()))
                            .build(window, cx)
                    }),
            )
            .child(resize("+", "글자 크게", size.larger()))
            .child(div().flex_grow(1.0))
            .child(
                button("sticky-raw", self.raw_mode)
                    .label("원문")
                    .selected(self.raw_mode)
                    .toggled(self.raw_mode)
                    .tooltip(format!("{mode} ({})", LocalShortcut::TogglePreview.label()))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_preview(window, cx))),
            )
    }
}
