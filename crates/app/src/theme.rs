use gpui_kit::{
    App, HighlightStyle, Hsla, StyleRefinement, Styled as _,
    base::{
        TextViewStyle,
        input::{DiagnosticColors, InputEditorStyle},
    },
    component::{ActiveTheme as _, button::ButtonCustomVariant},
    hsla, rgb,
};

use sticky_memo_domain::StickyColor;

/// 메모 창과 목록 카드에 적용할 테마 색상을 정의합니다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StickyThemeColors {
    pub(crate) background: Hsla,
    pub(crate) header: Hsla,
    pub(crate) border: Hsla,
    pub(crate) text: Hsla,
    pub(crate) muted_text: Hsla,
    pub(crate) link: Hsla,
    pub(crate) selection: Hsla,
    pub(crate) danger: Hsla,
    pub(crate) swatch: Hsla,
    hover: Hsla,
    active: Hsla,
    pub(crate) accent_tint: Hsla,
    is_dark: bool,
}

/// RGB 팔레트 값을 유효한 HSLA 색상으로 변환합니다.
fn palette_color(value: u32) -> Hsla {
    // RGB 변환 시 반올림으로 채도가 1을 조금 넘을 수 있어 hsla로 정규화합니다.
    let color = Hsla::from(rgb(value));
    hsla(color.h, color.s, color.l, color.a)
}

/// sRGB 채널을 선형화해 WCAG 상대 휘도를 계산합니다.
fn luminance(color: Hsla) -> f32 {
    fn linear(channel: f32) -> f32 {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }
    let rgb = color.to_rgb();
    0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
}

fn contrast_ratio(foreground: Hsla, background: Hsla) -> f32 {
    let a = luminance(background.blend(foreground));
    let b = luminance(background);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// 메모 색상이 카드에 묻히면 대비가 충분한 상태 표시 색상을 선택합니다.
pub(crate) fn open_indicator(swatch: Hsla, background: Hsla) -> Hsla {
    if contrast_ratio(swatch, background) >= 3.0 {
        swatch
    } else if contrast_ratio(palette_color(0x28_28_30), background) >= 3.0 {
        palette_color(0x28_28_30)
    } else {
        palette_color(0xFF_FF_FF)
    }
}

/// 메모 색상과 명도에 맞춰 테마 색상을 구성합니다.
pub(crate) fn sticky_theme(color: StickyColor) -> StickyThemeColors {
    let palette = color.palette();
    let is_dark = color.is_dark();
    let (lightness, hover, active, tint) = if is_dark {
        (1.0, 0.09, 0.16, 0.22)
    } else {
        (0.0, 0.06, 0.12, 0.18)
    };
    let link = palette_color(if is_dark { 0x76_B5_FF } else { 0x1D_4E_D8 });
    StickyThemeColors {
        is_dark,
        link,
        selection: link.opacity(if is_dark { 0.30 } else { 0.20 }),
        danger: palette_color(if is_dark { 0xF8_71_71 } else { 0xB9_1C_1C }),
        hover: hsla(0.0, 0.0, lightness, hover),
        active: hsla(0.0, 0.0, lightness, active),
        accent_tint: hsla(0.0, 0.0, lightness, tint),
        background: palette_color(palette.background),
        header: palette_color(palette.header),
        border: palette_color(palette.border),
        text: palette_color(palette.text),
        muted_text: palette_color(palette.muted_text),
        swatch: palette_color(palette.swatch),
    }
}

/// 선택 상태에 맞춰 메모 도구 모음의 아이콘 버튼 스타일을 구성합니다.
pub(crate) fn sticky_icon_button(
    theme: &StickyThemeColors,
    active: bool,
    cx: &App,
) -> ButtonCustomVariant {
    // 선택된 버튼은 일반 호버를 건너뛰고 active 배경을 그대로 사용합니다.
    ButtonCustomVariant::new(cx)
        .foreground(if active { theme.text } else { theme.muted_text })
        .hover_foreground(theme.text)
        .hover(theme.hover)
        .active(if active {
            theme.accent_tint
        } else {
            theme.active
        })
}

/// 메모의 삭제 및 닫기 버튼에 위험 색상을 적용합니다.
pub(crate) fn sticky_danger_button(theme: &StickyThemeColors, cx: &App) -> ButtonCustomVariant {
    danger_button(theme.muted_text, theme.danger, cx)
}

/// 허브 배경의 밝기에 맞춰 오류와 삭제에 사용할 색상을 선택합니다.
pub(crate) fn hub_danger(is_dark: bool) -> Hsla {
    palette_color(if is_dark { 0xFC_A5_A5 } else { 0xB9_1C_1C })
}

/// 허브 카드의 삭제 버튼에 허브 테마의 위험 색상을 적용합니다.
pub(crate) fn hub_danger_button(cx: &App) -> ButtonCustomVariant {
    danger_button(
        cx.theme().muted_foreground,
        hub_danger(cx.theme().is_dark()),
        cx,
    )
}

fn danger_button(foreground: Hsla, danger: Hsla, cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .foreground(foreground)
        .hover_foreground(danger)
        .hover(danger.opacity(0.10))
        .active(danger.opacity(0.18))
}

fn editor_colors(theme: &StickyThemeColors) -> InputEditorStyle {
    InputEditorStyle {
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

/// 편집기의 커서와 선택 영역을 메모 색상에 맞추고 구문 강조 규칙을 연결합니다.
pub(crate) fn sticky_editor_style(theme: &StickyThemeColors, cx: &App) -> InputEditorStyle {
    InputEditorStyle {
        highlight_styles: cx.theme().highlight_theme.clone(),
        ..editor_colors(theme)
    }
}

/// 메모 테마에 맞춰 마크다운 미리보기 스타일을 구성합니다.
pub(crate) fn sticky_markdown_style(theme: &StickyThemeColors) -> TextViewStyle {
    TextViewStyle::default()
        .with_foreground(theme.text)
        .with_muted_foreground(theme.muted_text)
        .with_link(theme.link)
        .with_selection(theme.selection)
        .with_border(theme.border)
        .with_code_background(theme.header)
        .with_inline_code(HighlightStyle {
            background_color: Some(theme.header),
            ..Default::default()
        })
        .with_table(StyleRefinement::default().bg(theme.background))
        .with_table_row_hover(theme.hover)
        .with_dark(theme.is_dark)
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::ThemeColor;

    use super::*;

    #[test]
    fn contrast_meets_text_and_control_thresholds() {
        let white = palette_color(0xFF_FF_FF);
        let black = palette_color(0);
        assert!((contrast_ratio(black, white) - 21.0).abs() < 0.001);
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            for background in [theme.background, theme.header] {
                for text in [theme.text, theme.muted_text] {
                    assert!(
                        contrast_ratio(text, background) >= 4.5,
                        "{color:?} {text:?}"
                    );
                }
            }
            for background in [white, palette_color(0x20_20_20)] {
                let marker = open_indicator(theme.swatch, background);
                assert!(contrast_ratio(marker, background) >= 3.0, "{color:?}");
            }
        }
    }

    #[test]
    fn markdown_and_editor_keep_contrast_on_every_note() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let style = sticky_markdown_style(&theme);
            let editor = editor_colors(&theme);
            let dark = color.is_dark();
            let check = palette_color(if dark { 0 } else { 0xFF_FF_FF });
            assert_eq!(style.is_dark(), dark);
            assert_eq!(style.selection(), editor.selection);
            assert_eq!(style.table_row_hover(), Some(theme.hover));
            assert_eq!(style.table().background, Some(theme.background.into()));
            assert_eq!(style.table_cell().background, None);
            let code = style.inline_code().background_color.unwrap();
            assert_eq!(code, theme.header);
            let hover = theme.header.blend(theme.danger.opacity(0.10));
            for (role, fg, bg, minimum) in [
                (
                    "링크",
                    style.link(),
                    theme.background,
                    if dark { 6.0 } else { 5.0 },
                ),
                ("체크", check, style.link(), if dark { 7.0 } else { 6.0 }),
                ("인라인 코드", style.foreground(), code, 4.5),
                (
                    "위험",
                    theme.danger,
                    theme.header,
                    if dark { 5.0 } else { 4.5 },
                ),
                ("삭제 호버", theme.danger, hover, 3.5),
                ("커서", editor.caret, editor.background, 4.5),
                ("입력 안내", editor.muted_foreground, editor.background, 4.5),
                (
                    "선택",
                    editor.foreground,
                    editor.background.blend(editor.selection),
                    4.5,
                ),
            ] {
                let ratio = contrast_ratio(fg, bg);
                assert!(ratio >= minimum, "{color:?} {role} {ratio}");
            }
        }
    }

    #[test]
    fn hub_errors_and_delete_hover_stay_legible() {
        for (dark, theme) in [(false, ThemeColor::light()), (true, ThemeColor::dark())] {
            let danger = hub_danger(dark);
            let banner = theme.background.blend(danger.opacity(0.08));
            let card = theme.background.blend(theme.secondary.opacity(0.5));
            assert!(contrast_ratio(danger, banner) >= 4.5);
            assert!(contrast_ratio(danger, card.blend(danger.opacity(0.10))) >= 4.5);
        }
    }

    #[test]
    fn palettes_have_valid_channels_and_distinct_text() {
        for color in StickyColor::ALL {
            let t = sticky_theme(color);
            assert_ne!(t.background, t.text);
            for c in [
                t.background,
                t.header,
                t.border,
                t.text,
                t.muted_text,
                t.link,
                t.selection,
                t.danger,
                t.swatch,
                t.hover,
                t.active,
                t.accent_tint,
            ] {
                assert!(
                    [c.h, c.s, c.l, c.a]
                        .into_iter()
                        .all(|v| (0.0..=1.0).contains(&v))
                );
            }
        }
    }
}
