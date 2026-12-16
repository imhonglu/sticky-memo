//! 메모의 종이 색상에 맞춰 편집기와 마크다운 미리보기 스타일을 구성합니다.

use gpui_kit::{
    FontWeight, HighlightStyle, Hsla, StyleRefinement, Styled as _,
    base::{
        TextViewStyle,
        input::{DiagnosticColors, InputEditorStyle},
    },
    component::highlighter::HighlightTheme,
    px, rems,
};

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

fn markdown_heading(level: u8, text: Hsla, muted_text: Hsla) -> StyleRefinement {
    let (scale, top, bottom, color) = match level {
        1 => (typography::MD_H1, space::MD, space::XS, text),
        2 => (typography::MD_H2, space::MD, space::XXS, text),
        3 => (typography::MD_H3, space::SM, space::XXS, text),
        4 => (typography::MD_H4, space::XS, space::XXS, text),
        5 => (typography::MD_H5, space::XS, space::XXS, text),
        _ => (typography::MD_H6, space::XS, space::XXS, muted_text),
    };
    StyleRefinement::default()
        .text_size(px(scale.size))
        .line_height(px(scale.line_height))
        .font_weight(scale.weight)
        .text_color(color)
        .pt(px(top))
        .pb(px(bottom))
}

/// 메모 테마에 맞춰 마크다운 미리보기 스타일을 구성합니다.
pub(crate) fn sticky_markdown_style(theme: &StickyThemeColors) -> TextViewStyle {
    let text = theme.text;
    let muted_text = theme.muted_text;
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
        .with_heading(move |level| markdown_heading(level, text, muted_text))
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
                .text_size(px(typography::CODE.size))
                .line_height(px(typography::CODE.line_height)),
        )
        .with_inline_code(HighlightStyle {
            background_color: Some(theme.surface_subtle),
            ..Default::default()
        })
        .with_inline_code_style(
            StyleRefinement::default()
                .rounded(px(radius::CONTROL))
                .px(px(space::XS))
                .text_size(px(typography::CODE.size)),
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
    use sticky_memo_domain::StickyColor;

    use super::*;
    use crate::theme::palette::sticky_theme;

    #[test]
    fn markdown_surfaces_preserve_table_hover_and_inline_line_height() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let style = sticky_markdown_style(&theme);
            let subtle = Some(theme.surface_subtle.into());
            assert_eq!(style.paragraph_gap(), rems(0.625));
            assert_eq!(style.link(), theme.link);
            assert_eq!(style.link_hover(), theme.link_hover);
            assert_eq!(style.blockquote_style().background, subtle);
            assert_eq!(style.blockquote_style().text.color, Some(theme.muted_text));
            assert_eq!(style.code_block().background, subtle);
            assert_eq!(style.code_block().text.font_size, Some(px(13.0).into()));
            assert_eq!(style.code_block().text.line_height, Some(px(20.0).into()));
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
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let style = sticky_markdown_style(&theme);
            for (level, size, height, weight, top, bottom) in [
                (1, 18.0, 24.0, FontWeight::BOLD, 8.0, 4.0),
                (2, 16.0, 22.0, FontWeight::SEMIBOLD, 8.0, 2.0),
                (3, 15.0, 21.0, FontWeight::SEMIBOLD, 6.0, 2.0),
                (4, 14.0, 20.0, FontWeight::SEMIBOLD, 4.0, 2.0),
                (5, 13.0, 19.0, FontWeight::SEMIBOLD, 4.0, 2.0),
                (6, 13.0, 18.0, FontWeight::SEMIBOLD, 4.0, 2.0),
            ] {
                let heading = style.heading(level);
                let ink = if level == 6 {
                    theme.muted_text
                } else {
                    theme.text
                };
                assert_eq!(heading.text.font_size, Some(px(size).into()), "H{level}");
                assert_eq!(
                    heading.text.line_height,
                    Some(px(height).into()),
                    "H{level}"
                );
                assert_eq!(heading.text.font_weight, Some(weight), "H{level}");
                assert_eq!(heading.text.color, Some(ink), "H{level}");
                assert_eq!(heading.padding.top, Some(px(top).into()), "H{level}");
                assert_eq!(heading.padding.bottom, Some(px(bottom).into()), "H{level}");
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
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let editor = sticky_editor_style(&theme);
            assert_eq!(
                editor.highlight_styles.style("keyword"),
                if theme.is_dark { dark } else { light },
                "{color:?}"
            );
        }
    }
}
