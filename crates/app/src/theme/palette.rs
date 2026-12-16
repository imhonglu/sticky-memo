//! 허브 창과 스티키 창의 팔레트와 상태별 색상을 정의합니다.

use gpui_kit::{Hsla, hsla, rgb};

use sticky_memo_domain::StickyColor;

#[derive(Debug, Clone, Copy, PartialEq)]
struct DangerColors {
    foreground: Hsla,
    bg: Hsla,
    active_bg: Hsla,
    border: Hsla,
}

/// 허브와 종이에서 같은 명도 모드에 동일한 위험 색상을 사용합니다.
fn danger_colors(is_dark: bool) -> DangerColors {
    if is_dark {
        let tint = palette_color(0xF8_71_71);
        DangerColors {
            foreground: palette_color(0xFC_A5_A5),
            bg: tint.opacity(0.14),
            active_bg: tint.opacity(0.18),
            border: tint.opacity(0.30),
        }
    } else {
        let tint = palette_color(0xB9_1C_1C);
        DangerColors {
            foreground: palette_color(0x99_1B_1B),
            bg: tint.opacity(0.08),
            active_bg: tint.opacity(0.14),
            border: tint.opacity(0.24),
        }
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
    pub(super) danger_active_bg: Hsla,
    pub(crate) danger_border: Hsla,
}

/// 허브 창의 시스템 외관에 맞춰 표면별 색상을 구성합니다.
pub(crate) fn hub_surface(is_dark: bool) -> HubSurface {
    let danger = danger_colors(is_dark);
    if is_dark {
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
            danger: danger.foreground,
            danger_bg: danger.bg,
            danger_active_bg: danger.active_bg,
            danger_border: danger.border,
        }
    } else {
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
            danger: danger.foreground,
            danger_bg: danger.bg,
            danger_active_bg: danger.active_bg,
            danger_border: danger.border,
        }
    }
}

/// 메모 창과 목록 카드에 적용할 테마 색상을 정의합니다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StickyThemeColors {
    pub(crate) background: Hsla,
    pub(crate) header: Hsla,
    pub(super) surface_subtle: Hsla,
    pub(crate) border: Hsla,
    pub(crate) text: Hsla,
    pub(crate) muted_text: Hsla,
    pub(super) link: Hsla,
    pub(super) link_hover: Hsla,
    pub(super) selection: Hsla,
    pub(crate) danger: Hsla,
    pub(super) danger_bg: Hsla,
    pub(super) danger_active_bg: Hsla,
    pub(crate) danger_border: Hsla,
    pub(super) quote_border: Hsla,
    pub(crate) swatch: Hsla,
    pub(super) hover: Hsla,
    pub(super) active: Hsla,
    pub(super) accent_tint: Hsla,
    pub(super) is_dark: bool,
}

impl StickyThemeColors {
    /// 오류 상태바에 바로 적용할 불투명 배경색을 반환합니다.
    pub(crate) fn error_surface(&self) -> Hsla {
        // Graphite는 더 어두운 헤더에 합성해 버튼 활성 상태에서도 대비를 확보합니다.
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
pub(super) fn palette_color(value: u32) -> Hsla {
    // RGB 변환 시 반올림으로 채도가 1을 조금 넘을 수 있어 hsla로 정규화합니다.
    let color = Hsla::from(rgb(value));
    hsla(color.h, color.s, color.l, color.a)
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
    let danger = danger_colors(is_dark);
    StickyThemeColors {
        is_dark,
        link,
        link_hover: palette_color(if is_dark { 0x93_C5_FD } else { 0x1E_40_AF }),
        selection: link.opacity(if is_dark { 0.30 } else { 0.20 }),
        danger: danger.foreground,
        danger_bg: danger.bg,
        danger_active_bg: danger.active_bg,
        danger_border: danger.border,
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
    fn hub_and_papers_share_danger_colors_by_tone() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            let dark = color == StickyColor::Graphite;
            let hub = hub_surface(dark);
            let (tint, fill, active, border, base) = if dark {
                assert_eq!(theme.danger, palette_color(0xFC_A5_A5));
                (palette_color(0xF8_71_71), 0.14, 0.18, 0.30, theme.header)
            } else {
                assert_eq!(theme.danger, palette_color(0x99_1B_1B));
                (
                    palette_color(0xB9_1C_1C),
                    0.08,
                    0.14,
                    0.24,
                    theme.background,
                )
            };
            assert_eq!(theme.danger_bg, tint.opacity(fill));
            assert_eq!(theme.danger_active_bg, tint.opacity(active));
            assert_eq!(theme.danger_border, tint.opacity(border));
            assert_eq!(theme.error_surface(), base.blend(theme.danger_bg));
            assert_eq!(hub.danger, theme.danger);
            assert_eq!(hub.danger_bg, theme.danger_bg);
            assert_eq!(hub.danger_active_bg, theme.danger_active_bg);
            assert_eq!(hub.danger_border, theme.danger_border);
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
                t.danger_active_bg,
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
