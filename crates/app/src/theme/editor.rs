//! 메모의 종이 색상에 맞춰 편집기와 마크다운 블록 표시 스타일을 구성합니다.

use gpui_kit::{
    FontWeight, HighlightStyle, Hsla, StyleRefinement, Styled as _,
    base::{
        TextViewStyle,
        input::{DiagnosticColors, InputEditorStyle},
    },
    component::highlighter::HighlightTheme,
    px, rems,
};

use sticky_memo_domain::BodyFontSize;

use super::{layout, palette::StickyThemeColors, radius, space, typography};

/// 메모 종이의 밝기에 따라 독립적인 편집기 색상과 구문 강조 규칙을 선택합니다.
pub(crate) fn sticky_editor_style(theme: &StickyThemeColors) -> InputEditorStyle {
    InputEditorStyle {
        highlight_styles: if theme.is_dark {
            HighlightTheme::default_dark()
        } else {
            HighlightTheme::default_light()
        },
        foreground: theme.text,
        muted_foreground: theme.muted_text,
        background: theme.background,
        border: theme.border,
        selection: theme.selection,
        caret: theme.text,
        diagnostics: DiagnosticColors {
            error: theme.danger,
            warning: theme.text,
            info: theme.link,
            hint: theme.muted_text,
        },
        ..Default::default()
    }
}

fn markdown_scale(scale: typography::TypeScale, body_size: BodyFontSize) -> typography::TypeScale {
    // 기본 프리셋은 H3·H5의 홀수 행간까지 기존 서식을 유지합니다.
    if body_size == BodyFontSize::Medium {
        return scale;
    }
    let ratio = body_size.scale_ratio();
    typography::TypeScale {
        size: (scale.size * ratio).round(),
        line_height: (scale.line_height * ratio / space::XXS).round() * space::XXS,
        ..scale
    }
}

fn markdown_heading(
    level: u8,
    text: Hsla,
    muted_text: Hsla,
    body_size: BodyFontSize,
) -> StyleRefinement {
    let (scale, top, bottom, color) = match level {
        1 => (typography::MD_H1, space::MD, space::XS, text),
        2 => (typography::MD_H2, space::MD, space::XXS, text),
        3 => (typography::MD_H3, space::SM, space::XXS, text),
        4 => (typography::MD_H4, space::XS, space::XXS, text),
        5 => (typography::MD_H5, space::XS, space::XXS, text),
        _ => (typography::MD_H6, space::XS, space::XXS, muted_text),
    };
    let scale = markdown_scale(scale, body_size);
    StyleRefinement::default()
        .text_size(px(scale.size))
        .line_height(px(scale.line_height))
        .font_weight(scale.weight)
        .text_color(color)
        .pt(px(top))
        .pb(px(bottom))
}

/// 메모 테마에 맞춰 마크다운 블록 표시 스타일을 구성합니다.
pub(crate) fn sticky_markdown_style(
    theme: &StickyThemeColors,
    body_size: BodyFontSize,
) -> TextViewStyle {
    let text = theme.text;
    let muted_text = theme.muted_text;
    let code = markdown_scale(typography::CODE, body_size);
    let bordered = StyleRefinement::default()
        .border_1()
        .border_color(theme.border)
        .rounded(px(radius::SURFACE));
    TextViewStyle::default()
        .with_foreground(text)
        .with_muted_foreground(muted_text)
        .with_link(theme.link)
        .with_link_hover(theme.link_hover)
        .with_selection(theme.selection)
        .with_border(theme.border)
        .with_heading(move |level| markdown_heading(level, text, muted_text, body_size))
        .with_paragraph_gap(rems(layout::MARKDOWN_PARAGRAPH_GAP_REMS))
        .with_blockquote_style(
            StyleRefinement::default()
                .bg(theme.surface_subtle)
                .border_l(px(layout::BLOCKQUOTE_BORDER_WIDTH))
                .border_color(theme.quote_border)
                .rounded_r(px(radius::CONTROL))
                .pl(px(space::LG))
                .pr(px(space::MD_PLUS))
                .py(px(space::SM))
                .text_color(muted_text),
        )
        .with_code_background(theme.surface_subtle)
        .with_code_block(
            bordered
                .clone()
                .bg(theme.surface_subtle)
                .px(px(space::LG))
                .py(px(space::MD))
                .text_size(px(code.size))
                .line_height(px(code.line_height)),
        )
        .with_inline_code(HighlightStyle {
            background_color: Some(theme.surface_subtle),
            ..Default::default()
        })
        .with_inline_code_style(
            StyleRefinement::default()
                .rounded(px(radius::CONTROL))
                .px(px(space::XS))
                .text_size(px(code.size)),
        )
        .with_table(bordered.bg(theme.background))
        .with_table_head(
            StyleRefinement::default()
                .bg(theme.surface_subtle)
                .font_weight(FontWeight::SEMIBOLD),
        )
        // 표 헤더와 행 호버가 가려지지 않도록 셀 배경은 지정하지 않습니다.
        .with_table_row_hover(theme.hover)
        .with_dark(theme.is_dark)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AbsoluteLength, DefiniteLength, Pixels};

    use sticky_memo_domain::StickyColor;

    use super::*;
    use crate::theme::{derive_custom_sticky_theme, palette::sticky_theme};

    fn editor_papers() -> impl Iterator<Item = StickyThemeColors> {
        let dark = derive_custom_sticky_theme(0x2B_2B_2E).theme;
        assert!(dark.is_dark);
        let light = StickyColor::ALL.map(sticky_theme);
        assert!(light.iter().all(|theme| !theme.is_dark));
        light.into_iter().chain([dark])
    }

    fn pixels(length: Option<impl Into<DefiniteLength>>) -> Pixels {
        let Some(DefiniteLength::Absolute(AbsoluteLength::Pixels(value))) = length.map(Into::into)
        else {
            panic!("픽셀 단위의 스타일 값이 필요합니다");
        };
        value
    }

    #[test]
    fn markdown_surfaces_preserve_table_hover_and_inline_line_height() {
        for theme in editor_papers() {
            let style = sticky_markdown_style(&theme, BodyFontSize::Medium);
            let subtle = Some(theme.surface_subtle.into());
            assert_eq!(
                style.paragraph_gap(),
                rems(layout::MARKDOWN_PARAGRAPH_GAP_REMS)
            );
            assert_eq!(style.link(), theme.link);
            assert_eq!(style.link_hover(), theme.link_hover);
            assert_eq!(style.blockquote_style().background, subtle);
            assert_eq!(style.blockquote_style().text.color, Some(theme.muted_text));
            assert_eq!(style.code_block().background, subtle);
            assert_eq!(
                style.inline_code().background_color,
                Some(theme.surface_subtle)
            );
            assert!(style.inline_code_style().text.line_height.is_none());
            assert_eq!(style.table().background, Some(theme.background.into()));
            assert_eq!(style.table_head().background, subtle);
            assert_eq!(
                style.table_head().text.font_weight,
                Some(FontWeight::SEMIBOLD)
            );
            assert_eq!(style.table_row_hover(), Some(theme.hover));
            assert!(style.table_cell().background.is_none());
        }
    }

    #[test]
    fn markdown_heading_hierarchy_matches_each_paper() {
        for theme in editor_papers() {
            for preset in BodyFontSize::ALL {
                let style = sticky_markdown_style(&theme, preset);
                let headings = [1, 2, 3, 4, 5, 6].map(|level| {
                    let heading = style.heading(level);
                    let size = pixels(heading.text.font_size);
                    let height = pixels(heading.text.line_height);
                    let top = pixels(heading.padding.top);
                    let bottom = pixels(heading.padding.bottom);
                    let weight = if level == 1 {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    };
                    let ink = if level == 6 {
                        theme.muted_text
                    } else {
                        theme.text
                    };
                    assert!(height > size, "{preset} H{level}");
                    assert!(top >= bottom && bottom > px(0.0), "{preset} H{level}");
                    assert_eq!(heading.text.font_weight, Some(weight), "{preset} H{level}");
                    assert_eq!(heading.text.color, Some(ink), "{preset} H{level}");
                    (size, height)
                });
                for [(size, height), (next_size, next_height)] in headings.array_windows() {
                    assert!(size >= next_size && height >= next_height, "{preset}");
                }
            }
        }
    }

    #[test]
    fn markdown_scales_headings_and_code_with_body_presets() {
        for theme in editor_papers() {
            let metrics = BodyFontSize::ALL.map(|preset| {
                let style = sticky_markdown_style(&theme, preset);
                let code = &style.code_block().text;
                let inline = &style.inline_code_style().text;
                assert_eq!(inline.font_size, code.font_size);
                assert!(inline.line_height.is_none());
                assert!(pixels(code.line_height) > pixels(code.font_size));
                let headings = (1..=6).map(|level| {
                    let heading = style.heading(level);
                    (
                        pixels(heading.text.font_size),
                        pixels(heading.text.line_height),
                    )
                });
                let blocks = headings
                    .chain([(pixels(code.font_size), pixels(code.line_height))])
                    .collect::<Vec<_>>();

                // 디자인 명세 3절의 H1~H6, 코드 순서. 기본값 외에는 2px 단위로 반올림합니다.
                let heights = match preset {
                    BodyFontSize::Small => [22., 20., 20., 18., 18., 16., 18.],
                    BodyFontSize::Medium => [24., 22., 21., 20., 19., 18., 20.],
                    BodyFontSize::Large => [28., 26., 24., 22., 22., 20., 22.],
                    BodyFontSize::ExtraLarge => [30., 28., 28., 26., 24., 24., 26.],
                };
                for ((_, height), expected) in blocks.iter().zip(heights) {
                    assert_eq!(*height, px(expected), "{preset}");
                }
                blocks
            });
            for [smaller, larger] in metrics.array_windows() {
                for ((size, height), (next_size, next_height)) in smaller.iter().zip(larger) {
                    assert!(size <= next_size);
                    assert!(height <= next_height);
                }
            }
            let [small, medium, _, extra_large] = &metrics;
            assert_eq!(medium[0].0, px(18.0));
            assert_eq!(medium[2].0, px(15.0));
            assert_eq!(medium[4].0, px(13.0));
            assert_eq!(extra_large[0].0, px(23.0));
            assert_eq!(extra_large[6].0, px(17.0));
            for ((size, height), (max_size, max_height)) in small.iter().zip(extra_large) {
                assert!(size < max_size);
                assert!(height < max_height);
            }
        }
    }

    #[test]
    fn editor_highlighting_follows_each_paper() {
        let light = HighlightTheme::default_light()
            .style
            .syntax
            .style("keyword");
        let dark = HighlightTheme::default_dark().style.syntax.style("keyword");
        assert_ne!(light, dark);
        for theme in editor_papers() {
            let editor = sticky_editor_style(&theme);
            assert_eq!(
                editor.highlight_styles.style("keyword"),
                if theme.is_dark { dark } else { light },
                "is_dark = {}",
                theme.is_dark
            );
        }
    }
}
