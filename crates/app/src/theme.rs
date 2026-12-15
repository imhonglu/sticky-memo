use gpui_kit::{
    App, FontWeight, HighlightStyle, Hsla, StyleRefinement, Styled as _, Window,
    base::{
        TextViewStyle,
        input::{DiagnosticColors, InputEditorStyle},
    },
    component::{
        ActiveTheme as _, Theme, ThemeMode, button::ButtonCustomVariant,
        highlighter::HighlightTheme,
    },
    hsla, px, rems, rgb,
};

use sticky_memo_domain::StickyColor;

/// 마크다운과 두 창의 글자 크기와 행간을 픽셀 단위로 정의합니다.
pub(crate) mod typography {
    pub(crate) const MD_H1_SIZE: f32 = 18.0;
    pub(crate) const MD_H1_LINE_HEIGHT: f32 = 24.0;
    pub(crate) const MD_H2_SIZE: f32 = 16.0;
    pub(crate) const MD_H2_LINE_HEIGHT: f32 = 22.0;
    pub(crate) const MD_H3_SIZE: f32 = 14.0;
    pub(crate) const MD_H3_LINE_HEIGHT: f32 = 20.0;
    pub(crate) const MD_H4_SIZE: f32 = 14.0;
    pub(crate) const MD_H4_LINE_HEIGHT: f32 = 20.0;
    pub(crate) const MD_H5_SIZE: f32 = 14.0;
    pub(crate) const MD_H5_LINE_HEIGHT: f32 = 20.0;
    pub(crate) const MD_H6_SIZE: f32 = 13.0;
    pub(crate) const MD_H6_LINE_HEIGHT: f32 = 18.0;
    pub(crate) const BODY_SIZE: f32 = 14.0;
    pub(crate) const BODY_LINE_HEIGHT: f32 = 22.0;
    pub(crate) const TITLE_HUB_SIZE: f32 = 14.0;
    pub(crate) const TITLE_HUB_LINE_HEIGHT: f32 = 20.0;
    pub(crate) const CARD_TITLE_SIZE: f32 = 14.0;
    pub(crate) const CARD_TITLE_LINE_HEIGHT: f32 = 20.0;
    pub(crate) const CARD_PREVIEW_SIZE: f32 = 13.0;
    pub(crate) const CARD_PREVIEW_LINE_HEIGHT: f32 = 19.0;
    pub(crate) const CODE_SIZE: f32 = 13.0;
    pub(crate) const CODE_LINE_HEIGHT: f32 = 20.0;
    pub(crate) const CAPTION_SIZE: f32 = 12.0;
    pub(crate) const CAPTION_LINE_HEIGHT: f32 = 16.0;
}

/// 구성 요소별 모서리 반경을 픽셀 단위로 정의합니다.
pub(crate) mod radius {
    pub(crate) const CONTROL: f32 = 4.0;
    pub(crate) const SURFACE: f32 = 6.0;
    pub(crate) const CARD: f32 = 8.0;
}

/// 본문 여백과 색상 표시 요소의 치수를 픽셀 단위로 정의합니다.
pub(crate) mod spacing {
    pub(crate) const STICKY_BODY_X: f32 = 16.0;
    pub(crate) const STICKY_BODY_Y: f32 = 12.0;
    pub(crate) const HUB_CARD_BAR_HEIGHT: f32 = 3.0;
    pub(crate) const SWATCH_COMPACT: f32 = 14.0;
    pub(crate) const SWATCH_POPOVER: f32 = 22.0;
    pub(crate) const OPEN_DOT_SIZE: f32 = 8.0;
}

/// 시스템 외관이 바뀐 경우에만 전체 창의 테마를 갱신합니다.
pub(crate) fn sync_system_appearance_if_changed(window: &mut Window, cx: &mut App) {
    if ThemeMode::from(window.appearance()) != cx.theme().mode {
        Theme::sync_system_appearance(Some(window), cx);
    }
}

/// 허브 창의 캔버스, 카드, 배지와 오류 상태에 사용할 색상을 정의합니다.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HubSurface {
    pub(crate) canvas: Hsla,
    pub(crate) card: Hsla,
    pub(crate) card_hover: Hsla,
    pub(crate) card_border: Hsla,
    pub(crate) card_hover_border: Hsla,
    pub(crate) badge_bg: Hsla,
    pub(crate) badge_text: Hsla,
    pub(crate) text: Hsla,
    pub(crate) secondary_text: Hsla,
    pub(crate) muted_text: Hsla,
    pub(crate) danger: Hsla,
    pub(crate) danger_bg: Hsla,
    pub(crate) danger_border: Hsla,
}

/// 허브 창의 시스템 외관에 맞춰 표면별 색상을 구성합니다.
pub(crate) fn hub_surface(is_dark: bool) -> HubSurface {
    if is_dark {
        let red = palette_color(0xF8_71_71);
        HubSurface {
            canvas: palette_color(0x1C_1C_1E),
            card: palette_color(0x26_26_29),
            card_hover: palette_color(0x2E_2E_32_u32),
            card_border: palette_color(0x38_38_3D),
            card_hover_border: palette_color(0x4E_4E_55),
            badge_bg: palette_color(0x32_32_38),
            badge_text: palette_color(0xE4_E4_E7),
            text: palette_color(0xF4_F4_F5),
            secondary_text: palette_color(0xC8_C8_D0),
            muted_text: palette_color(0x98_98_A2),
            danger: palette_color(0xFC_A5_A5),
            danger_bg: red.opacity(0.14),
            danger_border: red.opacity(0.30),
        }
    } else {
        let danger = palette_color(0xB9_1C_1C);
        HubSurface {
            canvas: palette_color(0xF5_F5_F4),
            card: palette_color(0xFF_FF_FF),
            card_hover: palette_color(0xFA_FA_F9),
            card_border: palette_color(0xE2_E2_E6),
            card_hover_border: palette_color(0xC8_C8_D0),
            badge_bg: palette_color(0xE7_E7_EC),
            badge_text: palette_color(0x3F_3F_46),
            text: palette_color(0x18_18_1B),
            secondary_text: palette_color(0x4B_4B_53),
            muted_text: palette_color(0x66_66_70),
            danger,
            danger_bg: danger.opacity(0.08),
            danger_border: danger.opacity(0.24),
        }
    }
}

/// 메모 창과 목록 카드에 적용할 테마 색상을 정의합니다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StickyThemeColors {
    pub(crate) background: Hsla,
    pub(crate) header: Hsla,
    pub(crate) surface_subtle: Hsla,
    pub(crate) border: Hsla,
    pub(crate) text: Hsla,
    pub(crate) muted_text: Hsla,
    link: Hsla,
    link_hover: Hsla,
    selection: Hsla,
    pub(crate) danger: Hsla,
    pub(crate) danger_bg: Hsla,
    pub(crate) danger_border: Hsla,
    quote_border: Hsla,
    pub(crate) swatch: Hsla,
    hover: Hsla,
    active: Hsla,
    accent_tint: Hsla,
    is_dark: bool,
}

impl StickyThemeColors {
    /// 오류 상태바에 바로 적용할 불투명 배경색을 반환합니다.
    pub(crate) fn error_surface(&self) -> Hsla {
        // Graphite 본문 위에 14% 빨강을 합성하면 대비가 4.14:1이므로 더 어두운 헤더를 사용합니다.
        let base = if self.is_dark {
            self.header
        } else {
            self.background
        };
        base.blend(self.danger_bg)
    }
}

/// 메모의 각 요소에 사용할 색상을 알파 채널이 없는 `0xRRGGBB` 값으로 정의합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct StickyPalette {
    background: u32,
    header: u32,
    surface_subtle: u32,
    border: u32,
    text: u32,
    muted_text: u32,
    swatch: u32,
}

/// 화면에 표시할 한국어 색상 이름을 반환합니다.
pub(crate) fn color_label(color: StickyColor) -> &'static str {
    match color {
        StickyColor::Yellow => "노랑",
        StickyColor::Mint => "민트",
        StickyColor::Sky => "하늘",
        StickyColor::Lavender => "라벤더",
        StickyColor::Rose => "로즈",
        StickyColor::Graphite => "그래파이트",
    }
}

/// 어두운 배경을 사용하는지 확인합니다.
const fn is_dark(color: StickyColor) -> bool {
    matches!(color, StickyColor::Graphite)
}

/// 이 색상에 대응하는 메모 팔레트를 반환합니다.
const fn palette(color: StickyColor) -> StickyPalette {
    match color {
        StickyColor::Yellow => StickyPalette {
            background: 0xFF_F8_D6,
            header: 0xFD_EC_A8,
            surface_subtle: 0xF7_E8_B0,
            border: 0xE4_CE_7B,
            text: 0x2B_22_08,
            muted_text: 0x6E_5D_2B,
            swatch: 0xEA_B9_38,
        },
        StickyColor::Mint => StickyPalette {
            background: 0xE8_F8_EA,
            header: 0xCB_EF_D1,
            surface_subtle: 0xD3_EE_D8,
            border: 0xA7_D8_B0,
            text: 0x0F_29_17,
            muted_text: 0x36_63_43,
            swatch: 0x4E_C0_6A,
        },
        StickyColor::Sky => StickyPalette {
            background: 0xE8_F4_FF,
            header: 0xC8_E3_FD,
            surface_subtle: 0xD1_E7_FC,
            border: 0xA3_CC_F2,
            text: 0x0E_25_38,
            muted_text: 0x36_5E_7F,
            swatch: 0x4A_A3_F0,
        },
        StickyColor::Lavender => StickyPalette {
            background: 0xF3_EC_FF,
            header: 0xE0_D0_FD,
            surface_subtle: 0xE5_D8_FC,
            border: 0xC5_AE_EB,
            text: 0x24_15_40,
            muted_text: 0x57_44_7D,
            swatch: 0x9A_78_EE,
        },
        StickyColor::Rose => StickyPalette {
            background: 0xFD_EB_F1,
            header: 0xF8_CC_D9,
            surface_subtle: 0xF9_D6_E2,
            border: 0xE5_A9_BE,
            text: 0x38_11_20,
            muted_text: 0x7A_3E_54,
            swatch: 0xE8_6B_98,
        },
        StickyColor::Graphite => StickyPalette {
            background: 0x2B_2B_2E,
            header: 0x22_22_25,
            surface_subtle: 0x34_34_39,
            border: 0x42_42_48,
            text: 0xF4_F4_F6,
            muted_text: 0xA6_A6_B0,
            swatch: 0x5E_5E_68,
        },
    }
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
#[cfg(test)]
fn open_indicator(swatch: Hsla, background: Hsla) -> Hsla {
    indicator_color(swatch, &[background])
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

/// 메모 색상과 명도에 맞춰 테마 색상을 구성합니다.
pub(crate) fn sticky_theme(color: StickyColor) -> StickyThemeColors {
    let palette = palette(color);
    let is_dark = is_dark(color);
    let text = palette_color(palette.text);
    let muted_text = palette_color(palette.muted_text);
    let (overlay, hover, active, tint) = if is_dark {
        (palette_color(0xFF_FF_FF), 0.08, 0.15, 0.22)
    } else {
        (text, 0.06, 0.12, 0.18)
    };
    let link = palette_color(if is_dark { 0x76_B5_FF } else { 0x1D_4E_D8 });
    let danger = palette_color(if is_dark { 0xF8_71_71 } else { 0xB9_1C_1C });
    StickyThemeColors {
        is_dark,
        link,
        link_hover: palette_color(if is_dark { 0x93_C5_FD } else { 0x1E_40_AF }),
        selection: link.opacity(if is_dark { 0.30 } else { 0.20 }),
        danger,
        danger_bg: danger.opacity(if is_dark { 0.14 } else { 0.08 }),
        danger_border: danger.opacity(if is_dark { 0.30 } else { 0.24 }),
        quote_border: muted_text.opacity(if is_dark { 0.65 } else { 0.55 }),
        hover: overlay.opacity(hover),
        active: overlay.opacity(active),
        accent_tint: overlay.opacity(tint),
        background: palette_color(palette.background),
        header: palette_color(palette.header),
        surface_subtle: palette_color(palette.surface_subtle),
        border: palette_color(palette.border),
        text,
        muted_text,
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
    danger_button(theme.muted_text, theme.danger, theme.danger_bg, cx)
}

/// 저장 오류를 재시도하는 버튼의 기본 상태에도 위험 색상을 적용합니다.
pub(crate) fn sticky_error_action_button(
    theme: &StickyThemeColors,
    cx: &App,
) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .foreground(theme.danger)
        .hover_foreground(theme.danger)
        .hover(theme.danger.opacity(0.14))
        .active(theme.danger.opacity(0.22))
}

/// 허브 배경의 밝기에 맞춰 오류와 삭제에 사용할 색상을 선택합니다.
pub(crate) fn hub_danger(is_dark: bool) -> Hsla {
    hub_surface(is_dark).danger
}

/// 허브 카드의 삭제 버튼에 허브 테마의 위험 색상을 적용합니다.
pub(crate) fn hub_danger_button(cx: &App) -> ButtonCustomVariant {
    let hub = hub_surface(cx.theme().is_dark());
    danger_button(hub.muted_text, hub.danger, hub.danger_bg, cx)
}

fn danger_button(foreground: Hsla, danger: Hsla, hover: Hsla, cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .foreground(foreground)
        .hover_foreground(danger)
        .hover(hover)
        .active(danger.opacity(0.18))
}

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
    let (size, line_height) = match level {
        1 => (typography::MD_H1_SIZE, typography::MD_H1_LINE_HEIGHT),
        2 => (typography::MD_H2_SIZE, typography::MD_H2_LINE_HEIGHT),
        3 => (typography::MD_H3_SIZE, typography::MD_H3_LINE_HEIGHT),
        4 => (typography::MD_H4_SIZE, typography::MD_H4_LINE_HEIGHT),
        5 => (typography::MD_H5_SIZE, typography::MD_H5_LINE_HEIGHT),
        _ => (typography::MD_H6_SIZE, typography::MD_H6_LINE_HEIGHT),
    };
    let heading = StyleRefinement::default()
        .text_size(px(size))
        .line_height(px(line_height))
        .text_color(if level == 6 { muted_text } else { text });
    if level == 1 {
        return heading.font_weight(FontWeight::BOLD).pt_2().pb_1();
    }
    let heading = heading.font_weight(FontWeight::SEMIBOLD).pb_0p5();
    match level {
        2 => heading.pt_2(),
        3 => heading.pt_1p5(),
        _ => heading.pt_1(),
    }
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
        .with_paragraph_gap(rems(0.65))
        .with_blockquote_style(
            StyleRefinement::default()
                .bg(theme.surface_subtle)
                .border_l(px(3.0))
                .border_color(theme.quote_border)
                .rounded_r(px(radius::CONTROL))
                .pl_3()
                .pr_2p5()
                .py_1p5()
                .text_color(muted_text),
        )
        .with_code_background(theme.surface_subtle)
        .with_code_block(
            bordered
                .clone()
                .bg(theme.surface_subtle)
                .px_3()
                .py_2()
                .text_size(px(typography::CODE_SIZE))
                .line_height(px(typography::CODE_LINE_HEIGHT)),
        )
        .with_inline_code(HighlightStyle {
            background_color: Some(theme.surface_subtle),
            ..Default::default()
        })
        .with_inline_code_style(
            StyleRefinement::default()
                .rounded(px(radius::CONTROL))
                .px_1()
                .text_size(px(typography::CODE_SIZE)),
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
    use super::*;

    #[test]
    fn colors_have_korean_labels() {
        for (color, label) in [
            (StickyColor::Yellow, "노랑"),
            (StickyColor::Mint, "민트"),
            (StickyColor::Sky, "하늘"),
            (StickyColor::Lavender, "라벤더"),
            (StickyColor::Rose, "로즈"),
            (StickyColor::Graphite, "그래파이트"),
        ] {
            assert_eq!(color_label(color), label, "{color:?}");
        }
    }

    #[test]
    fn only_graphite_is_dark() {
        for color in StickyColor::ALL {
            assert_eq!(
                sticky_theme(color).is_dark,
                color == StickyColor::Graphite,
                "{color:?}"
            );
        }
    }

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
    fn interaction_colors_follow_the_paper_tone() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let (overlay, hover, active, tint) = if color == StickyColor::Graphite {
                assert_eq!(theme.selection, theme.link.opacity(0.30));
                assert_eq!(theme.quote_border, theme.muted_text.opacity(0.65));
                (palette_color(0xFF_FF_FF), 0.08, 0.15, 0.22)
            } else {
                assert_eq!(theme.selection, theme.link.opacity(0.20));
                assert_eq!(theme.quote_border, theme.muted_text.opacity(0.55));
                (theme.text, 0.06, 0.12, 0.18)
            };
            assert_eq!(theme.hover, overlay.opacity(hover), "{color:?}");
            assert_eq!(theme.active, overlay.opacity(active), "{color:?}");
            assert_eq!(theme.accent_tint, overlay.opacity(tint), "{color:?}");
        }
    }

    #[test]
    fn error_surfaces_preserve_the_specified_tints() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let dark = color == StickyColor::Graphite;
            let hub = hub_surface(dark);
            let (red, fill, border, base) = if dark {
                (palette_color(0xF8_71_71), 0.14, 0.30, theme.header)
            } else {
                (palette_color(0xB9_1C_1C), 0.08, 0.24, theme.background)
            };
            assert_eq!(theme.danger, red);
            assert_eq!(theme.danger_bg, red.opacity(fill));
            assert_eq!(theme.danger_border, red.opacity(border));
            assert_eq!(theme.error_surface(), base.blend(theme.danger_bg));
            assert_eq!(hub.danger_bg, theme.danger_bg);
            assert_eq!(hub.danger_border, theme.danger_border);
            assert_eq!(
                hub.danger,
                if dark { palette_color(0xFC_A5_A5) } else { red }
            );
        }
    }

    #[test]
    fn sticky_text_errors_and_swatch_controls_keep_contrast() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            for bg in [theme.background, theme.header, theme.surface_subtle] {
                for text in [theme.text, theme.muted_text] {
                    assert_contrast(color, text, bg, 4.5);
                }
            }
            for bg in [theme.background, theme.header, theme.error_surface()] {
                assert_contrast((color, "오류"), theme.danger, bg, 4.5);
            }
            let hover = theme.header.blend(theme.danger_bg);
            assert_contrast((color, "삭제 호버"), theme.danger, hover, 3.5);
            assert_contrast((color, "스와치 체크"), theme.text, theme.swatch, 3.0);
            for bg in [theme.background, theme.header] {
                assert_contrast((color, "스와치 링"), theme.text, bg, 3.0);
            }
        }
    }

    #[test]
    fn markdown_and_editor_keep_contrast_on_every_note() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let style = sticky_markdown_style(&theme);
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
    fn hub_text_badges_errors_and_swatch_rings_keep_contrast() {
        for dark in [false, true] {
            let hub = hub_surface(dark);
            for bg in [hub.canvas, hub.card, hub.card_hover] {
                for text in [hub.text, hub.secondary_text, hub.muted_text] {
                    assert_contrast(dark, text, bg, 4.5);
                }
            }
            assert_contrast((dark, "스와치 링"), hub.text, hub.canvas, 3.0);
            assert_contrast((dark, "배지"), hub.badge_text, hub.badge_bg, 4.5);
            assert_eq!(hub_danger(dark), hub.danger);
            for bg in [
                hub.canvas,
                hub.canvas.blend(hub.danger_bg),
                hub.card,
                hub.card_hover.blend(hub.danger_bg),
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
                    assert_contrast((dark, color), open_indicator(swatch, bg), bg, 3.0);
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

    #[test]
    fn markdown_surfaces_preserve_table_hover_and_inline_line_height() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let style = sticky_markdown_style(&theme);
            let subtle = Some(theme.surface_subtle.into());
            assert_eq!(style.paragraph_gap(), rems(0.65));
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
            for (level, size, height, weight) in [
                (1, 18.0, 24.0, FontWeight::BOLD),
                (2, 16.0, 22.0, FontWeight::SEMIBOLD),
                (3, 14.0, 20.0, FontWeight::SEMIBOLD),
                (4, 14.0, 20.0, FontWeight::SEMIBOLD),
                (5, 14.0, 20.0, FontWeight::SEMIBOLD),
                (6, 13.0, 18.0, FontWeight::SEMIBOLD),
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

    #[test]
    fn palettes_have_valid_channels_and_distinct_text() {
        for color in StickyColor::ALL {
            let t = sticky_theme(color);
            assert_ne!(t.background, t.text);
            for c in [
                t.background,
                t.header,
                t.surface_subtle,
                t.border,
                t.text,
                t.muted_text,
                t.link,
                t.link_hover,
                t.selection,
                t.danger,
                t.danger_bg,
                t.danger_border,
                t.quote_border,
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
