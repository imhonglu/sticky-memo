//! WCAG 상대 휘도와 대비를 계산하고 허브 창의 열림 표시 색상을 선택합니다.

use gpui_kit::Hsla;

use super::palette::{HubSurface, palette_color};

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

/// 배경에 전경을 합성한 뒤 두 색상의 대비를 계산합니다.
fn contrast_ratio(foreground: Hsla, background: Hsla) -> f32 {
    let a = luminance(background.blend(foreground));
    let b = luminance(background);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// 카드 기본 상태와 호버 상태에서 모두 식별할 수 있는 열림 표시 색상을 선택합니다.
pub(crate) fn open_indicator_on_hub(swatch: Hsla, hub: &HubSurface) -> Hsla {
    indicator_color(swatch, &[hub.card, hub.card_hover])
}

fn indicator_color(swatch: Hsla, backgrounds: &[Hsla]) -> Hsla {
    [swatch, palette_color(0x28_28_30)]
        .into_iter()
        .find(|&color| {
            backgrounds
                .iter()
                .all(|&bg| contrast_ratio(color, bg) >= 3.0)
        })
        .unwrap_or_else(|| palette_color(0xFF_FF_FF))
}

#[cfg(test)]
mod tests {
    use sticky_memo_domain::{BodyFontSize, StickyColor};

    use super::*;
    use crate::theme::{
        editor::{sticky_editor_style, sticky_markdown_style},
        palette::{hub_surface, sticky_theme, test_paper_themes},
    };

    #[track_caller]
    fn assert_contrast(context: impl std::fmt::Debug, fg: Hsla, bg: Hsla, minimum: f32) {
        let ratio = contrast_ratio(fg, bg);
        assert!(
            ratio >= minimum,
            "{context:?} {fg:?} on {bg:?}: {ratio} < {minimum}"
        );
    }

    #[test]
    fn black_and_white_have_maximum_contrast() {
        let ratio = contrast_ratio(palette_color(0), palette_color(0xFF_FF_FF));
        assert!((ratio - 21.0).abs() < 0.001);
    }

    #[test]
    fn sticky_text_and_swatch_controls_keep_contrast() {
        for (color, theme) in test_paper_themes() {
            for bg in [theme.background, theme.header, theme.surface_subtle] {
                for text in [theme.text, theme.muted_text] {
                    assert_contrast(color, text, bg, 4.5);
                }
            }
            assert_contrast((color, "스와치 체크"), theme.text, theme.swatch, 3.0);
            for bg in [theme.background, theme.header] {
                assert_contrast((color, "스와치 링"), theme.text, bg, 3.0);
            }
        }
    }

    #[test]
    fn sticky_errors_and_delete_actions_keep_contrast_in_every_state() {
        for (color, theme) in test_paper_themes() {
            let error = theme.error_surface();
            for bg in [theme.background, theme.header, error] {
                assert_contrast((color, "오류"), theme.danger, bg, 4.5);
            }
            for (state, tint) in [("호버", theme.danger_bg), ("활성", theme.danger_active_bg)] {
                assert_contrast(
                    (color, "재시도", state),
                    theme.danger,
                    error.blend(tint),
                    4.5,
                );
                assert_contrast(
                    (color, "삭제", state),
                    theme.danger,
                    theme.header.blend(tint),
                    4.5,
                );
                assert_contrast(
                    (color, "삭제 확인", state),
                    theme.danger,
                    theme.background.blend(tint),
                    4.5,
                );
            }
        }
    }

    #[test]
    fn markdown_and_editor_keep_contrast_on_every_note() {
        for (color, theme) in test_paper_themes() {
            let style = sticky_markdown_style(&theme, BodyFontSize::Medium);
            let editor = sticky_editor_style(&theme);
            assert_eq!(style.is_dark(), theme.is_dark);
            assert_eq!(style.selection(), editor.selection);
            let minimum = if theme.is_dark { 6.0 } else { 4.5 };
            for link in [style.link(), style.link_hover()] {
                assert_contrast((color, "링크"), link, theme.background, minimum);
            }
            // GPUI의 마크다운 체크 아이콘은 다크 모드에서 검정, 라이트 모드에서 흰색입니다.
            let check = palette_color(if style.is_dark() { 0 } else { 0xFF_FF_FF });
            assert_contrast((color, "체크"), check, style.link(), 6.0);
            assert_contrast((color, "커서"), editor.caret, editor.background, 4.5);
            assert_contrast(
                (color, "입력 안내"),
                editor.muted_foreground,
                editor.background,
                4.5,
            );
            assert_contrast(
                (color, "선택"),
                editor.foreground,
                editor.background.blend(editor.selection),
                4.5,
            );
        }
    }

    #[test]
    fn markdown_text_keeps_contrast_at_every_body_size() {
        for (color, theme) in test_paper_themes() {
            for size in BodyFontSize::ALL {
                let style = sticky_markdown_style(&theme, size);
                let text = style.foreground();
                assert_contrast((color, size, "본문"), text, theme.background, 4.5);
                assert_contrast((color, size, "코드"), text, style.code_background(), 4.5);
                for level in 1..=6 {
                    let ink = style.heading(level).text.color.unwrap_or(text);
                    assert_contrast((color, size, level), ink, theme.background, 4.5);
                }
            }
        }
    }

    #[test]
    fn hub_text_badges_errors_and_swatch_rings_keep_contrast() {
        for dark in [false, true] {
            let hub = hub_surface(dark);
            for bg in [hub.canvas, hub.card, hub.card_hover] {
                for text in [hub.text, hub.secondary_text, hub.muted_text] {
                    assert_contrast(dark, text, bg, 4.5);
                }
            }
            assert_contrast((dark, "스와치 링"), hub.text, hub.canvas, 3.0);
            assert_contrast((dark, "배지"), hub.badge_text, hub.badge_bg, 7.0);
            for bg in [
                hub.canvas,
                hub.canvas.blend(hub.danger_bg),
                hub.card,
                hub.card_hover.blend(hub.danger_bg),
                hub.card_hover.blend(hub.danger_active_bg),
            ] {
                assert_contrast((dark, "오류·삭제"), hub.danger, bg, 4.5);
            }
        }
    }

    #[test]
    fn open_indicators_preserve_swatches_only_when_both_surfaces_pass() {
        for dark in [false, true] {
            let hub = hub_surface(dark);
            let fallback = palette_color(if dark { 0xFF_FF_FF } else { 0x28_28_30 });
            for color in StickyColor::ALL {
                let swatch = sticky_theme(color).swatch;
                let marker = open_indicator_on_hub(swatch, &hub);
                let passes = contrast_ratio(swatch, hub.card) >= 3.0
                    && contrast_ratio(swatch, hub.card_hover) >= 3.0;
                assert_eq!(marker, if passes { swatch } else { fallback });
                for bg in [hub.card, hub.card_hover] {
                    assert_contrast((dark, color), marker, bg, 3.0);
                }
            }
        }

        // 흰 카드에서만 기준을 충족하는 경계색도 호버 상태에 맞춰 대체합니다.
        let hub = hub_surface(false);
        let gray = palette_color(0x94_94_94);
        assert!(contrast_ratio(gray, hub.card) >= 3.0);
        assert!(contrast_ratio(gray, hub.card_hover) < 3.0);
        assert_eq!(open_indicator_on_hub(gray, &hub), palette_color(0x28_28_30));
    }
}
