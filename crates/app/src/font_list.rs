//! 스티키 창 서식 바와 허브 창 설정에서 검색한 글꼴을 표시합니다.

use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    App, ClickEvent, Hsla, SharedString, Window, assets::IconName, div, prelude::*, px,
};

use crate::theme::{
    fonts::{FontCatalog, SYSTEM_DEFAULT_FONT_LABEL},
    radius, space, typography,
};

pub(crate) struct FontListAppearance {
    pub(crate) list_id: &'static str,
    pub(crate) item_id_prefix: &'static str,
    pub(crate) text: Hsla,
    pub(crate) muted_text: Hsla,
    pub(crate) hover: Hsla,
    pub(crate) row_padding: f32,
    pub(crate) row_scale: typography::TypeScale,
    pub(crate) row_radius: f32,
    pub(crate) row_gap: f32,
    pub(crate) header_line_height: f32,
    pub(crate) border: Option<Hsla>,
    pub(crate) empty_padding: f32,
}

/// 각 행의 선택 처리와 팝오버 수명은 호출부에서 만든 클릭 리스너가 담당합니다.
pub(crate) fn render_font_list<F, S>(
    catalog: &FontCatalog,
    query: &str,
    current: Option<&str>,
    appearance: &FontListAppearance,
    on_select: S,
) -> impl IntoElement + use<F, S>
where
    S: Fn(Option<SharedString>) -> F,
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let row = |family: Option<&str>| {
        let label = SharedString::from(FontCatalog::display_label(family).to_owned());
        let font = family.map(|_| label.clone());
        let hover = appearance.hover;
        div()
            .id(SharedString::from(format!(
                "{}{label}",
                appearance.item_id_prefix
            )))
            .flex()
            .items_center()
            .gap(px(appearance.row_gap))
            .rounded(px(appearance.row_radius))
            .px(px(appearance.row_padding))
            .py(px(space::XXS))
            .cursor_pointer()
            .text_color(appearance.text)
            .hover(move |el| el.bg(hover))
            .on_click(on_select(font.clone()))
            .child(
                div()
                    .text_size(px(appearance.row_scale.size))
                    .line_height(px(appearance.row_scale.line_height))
                    .font_weight(appearance.row_scale.weight)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when_some(font, Styled::font_family)
                    .child(label),
            )
            .when(family == current, |el| {
                el.child(
                    Icon::new(IconName::Check)
                        .xsmall()
                        .text_color(appearance.text),
                )
            })
    };
    let mut list = div()
        .id(appearance.list_id)
        .max_h(px(144.0))
        .overflow_y_scroll()
        .text_size(px(typography::BODY_SM.size))
        .line_height(px(typography::BODY_SM.line_height))
        .text_color(appearance.muted_text)
        .when_some(appearance.border, |el, border| {
            el.border_1()
                .border_color(border)
                .rounded(px(radius::CONTROL))
        });
    let (recommended, others) = catalog.filter(query);
    if SYSTEM_DEFAULT_FONT_LABEL.contains(query.trim()) {
        list = list.child(row(None));
    } else if recommended.is_empty() && others.is_empty() {
        list = list.child(
            div()
                .p(px(appearance.empty_padding))
                .child("일치하는 글꼴이 없습니다."),
        );
    }
    for (title, names) in [("추천 글꼴", recommended), ("시스템 글꼴", others)] {
        if !names.is_empty() {
            list = list
                .child(
                    div()
                        .px(px(appearance.row_padding))
                        .py(px(space::XS))
                        .text_size(px(typography::CAPTION_STRONG.size))
                        .line_height(px(appearance.header_line_height))
                        .font_weight(typography::CAPTION_STRONG.weight)
                        .child(title),
                )
                .children(names.into_iter().map(|name| row(Some(name))));
        }
    }
    list
}
