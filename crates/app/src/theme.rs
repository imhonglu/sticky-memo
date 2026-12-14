use gpui_kit::{
    App, Hsla,
    base::TextViewStyle,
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

/// GPUI 창 제어 아이콘은 앱 전경색을 사용하므로 필요한 경우 앱 배경색을 적용합니다.
pub(crate) fn controls_background(header: Hsla, foreground: Hsla, background: Hsla) -> Hsla {
    if contrast_ratio(foreground, header) >= 3.0 {
        header
    } else {
        background
    }
}

/// 메모 색상과 명도에 맞춰 테마 색상을 구성합니다.
pub(crate) fn sticky_theme(color: StickyColor) -> StickyThemeColors {
    let palette = color.palette();
    let is_dark = color.is_dark();
    let (lightness, hover, active, tint) = if is_dark {
        (1.0, 0.09, 0.16, 0.18)
    } else {
        (0.0, 0.06, 0.12, 0.14)
    };
    StickyThemeColors {
        is_dark,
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
    let button = ButtonCustomVariant::new(cx)
        .foreground(if active { theme.text } else { theme.muted_text })
        .hover_foreground(theme.text)
        .hover(theme.hover)
        .active(theme.active);
    if active {
        // GPUI는 기본 배경색을 20% 농도로 그리므로 선택된 버튼의 호버 배경에는 active 색을 사용합니다.
        button
            .color(theme.accent_tint)
            .active(theme.accent_tint)
            .hover(theme.active)
    } else {
        button
    }
}

/// 삭제 버튼에 마우스를 올리면 위험 색상을 표시하도록 설정합니다.
pub(crate) fn sticky_danger_button(theme: &StickyThemeColors, cx: &App) -> ButtonCustomVariant {
    let danger = cx.theme().danger;
    ButtonCustomVariant::new(cx)
        .foreground(theme.muted_text)
        .hover_foreground(danger)
        .hover(danger.opacity(0.10))
        .active(danger.opacity(0.18))
}

/// 메모 테마에 맞춰 마크다운 미리보기 스타일을 구성합니다.
pub(crate) fn sticky_markdown_style(theme: &StickyThemeColors) -> TextViewStyle {
    TextViewStyle::default()
        .with_foreground(theme.text)
        .with_muted_foreground(theme.muted_text)
        .with_border(theme.border)
        .with_code_background(theme.header)
        .with_dark(theme.is_dark)
}

#[cfg(test)]
mod tests {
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
            for (background, foreground) in [(white, black), (palette_color(0x20_20_20), white)] {
                let marker = open_indicator(theme.swatch, background);
                assert!(contrast_ratio(marker, background) >= 3.0, "{color:?}");
                let controls = controls_background(theme.header, foreground, background);
                assert!(contrast_ratio(foreground, controls) >= 3.0, "{color:?}");
            }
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
