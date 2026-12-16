//! 허브 창과 스티키 창의 팔레트와 상태별 색상을 정의합니다.

use gpui_kit::{Hsla, hsla, rgb};

use sticky_memo_domain::{CustomColorPreset, NoteColor, StickyColor};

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
            foreground: palette_color(0x7F_1D_1D),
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
        // 다크 종이는 더 어두운 헤더에 합성해 버튼 활성 상태에서도 대비를 확보합니다.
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
pub(super) struct StickyPalette {
    pub(super) background: u32,
    pub(super) header: u32,
    pub(super) surface_subtle: u32,
    pub(super) border: u32,
    pub(super) text: u32,
    pub(super) muted_text: u32,
    pub(super) swatch: u32,
}

/// 프리셋을 찾을 수 없으면 기본 종이의 이름을 표시합니다.
pub(crate) fn resolve_color_label(color: NoteColor, presets: &[CustomColorPreset]) -> &str {
    match color {
        NoteColor::BuiltIn(color) => color_label(color),
        NoteColor::Custom(id) => presets
            .iter()
            .find(|p| p.id == id)
            .map_or_else(|| color_label(StickyColor::Yellow), |p| p.name.as_str()),
    }
}

/// 사용자 색상은 배경에서 테마를 파생하고 누락된 프리셋에는 기본 종이를 사용합니다.
pub(crate) fn resolve_sticky_theme(
    color: NoteColor,
    presets: &[CustomColorPreset],
) -> StickyThemeColors {
    match color {
        NoteColor::BuiltIn(color) => sticky_theme(color),
        NoteColor::Custom(id) => presets.iter().find(|p| p.id == id).map_or_else(
            || sticky_theme(StickyColor::Yellow),
            |p| super::oklch::derive_custom_sticky_theme(p.background_rgb).theme,
        ),
    }
}

/// 화면에 표시할 한국어 색상 이름을 반환합니다.
pub(crate) fn color_label(color: StickyColor) -> &'static str {
    match color {
        StickyColor::Yellow => "크림",
        StickyColor::Mint => "세이지",
        StickyColor::Sky => "미스트",
        StickyColor::Lavender => "라벤더",
        StickyColor::Rose => "로즈",
        StickyColor::Graphite => "스톤",
    }
}

/// 이 색상에 대응하는 메모 팔레트를 반환합니다.
const fn palette(color: StickyColor) -> StickyPalette {
    match color {
        StickyColor::Yellow => StickyPalette {
            background: 0xF3_EE_DC,
            header: 0xEA_E3_CB,
            surface_subtle: 0xEC_E6_D1,
            border: 0xD5_CC_B2,
            text: 0x2B_25_18,
            muted_text: 0x5C_53_3D,
            swatch: 0xC9_B4_7C,
        },
        StickyColor::Mint => StickyPalette {
            background: 0xDF_E5_D8,
            header: 0xD4_DC_CB,
            surface_subtle: 0xD7_DF_CE,
            border: 0xBD_C7_B3,
            text: 0x1D_29_1C,
            muted_text: 0x45_56_44,
            swatch: 0x8C_A5_84,
        },
        StickyColor::Sky => StickyPalette {
            background: 0xE2_E8_EB,
            header: 0xD6_DF_E4,
            surface_subtle: 0xD9_E1_E6,
            border: 0xBD_C9_D0,
            text: 0x1A_26_2E,
            muted_text: 0x43_54_5F,
            swatch: 0x82_A0_B2,
        },
        StickyColor::Lavender => StickyPalette {
            background: 0xE5_DF_E7,
            header: 0xDA_D2_DD,
            surface_subtle: 0xDD_D6_E0,
            border: 0xC4_B9_C8,
            text: 0x26_1E_2B,
            muted_text: 0x52_46_5B,
            swatch: 0x9C_89_A8,
        },
        StickyColor::Rose => StickyPalette {
            background: 0xEA_DD_E0,
            header: 0xE0_D0_D4,
            surface_subtle: 0xE3_D4_D8,
            border: 0xCA_B5_BB,
            text: 0x2E_1D_22,
            muted_text: 0x5E_45_4D,
            swatch: 0xB8_89_96,
        },
        StickyColor::Graphite => StickyPalette {
            background: 0xE5_E2_DD,
            header: 0xDA_D6_D0,
            surface_subtle: 0xDD_D9_D3,
            border: 0xC5_BF_B7,
            text: 0x27_24_20,
            muted_text: 0x55_50_49,
            swatch: 0x9E_95_8A,
        },
    }
}

/// RGB 팔레트 값을 유효한 HSLA 색상으로 변환합니다.
pub(super) fn palette_color(value: u32) -> Hsla {
    // RGB 변환 시 반올림으로 채도가 1을 조금 넘을 수 있어 hsla로 정규화합니다.
    let color = Hsla::from(rgb(value));
    hsla(color.h, color.s, color.l, color.a)
}

/// 내장 종이 6색에는 모두 라이트 테마를 적용합니다.
pub(crate) fn sticky_theme(color: StickyColor) -> StickyThemeColors {
    sticky_theme_from_palette(palette(color), false)
}

pub(super) fn sticky_theme_from_palette(
    palette: StickyPalette,
    is_dark: bool,
) -> StickyThemeColors {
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

/// 내장 색상과 독립적으로 다크 종이의 상호작용과 대비를 검증합니다.
#[cfg(test)]
fn dark_test_theme() -> StickyThemeColors {
    let palette = StickyPalette {
        background: 0x2B_2B_2E,
        header: 0x22_22_25,
        surface_subtle: 0x34_34_39,
        border: 0x42_42_48,
        text: 0xF4_F4_F6,
        muted_text: 0xA6_A6_B0,
        swatch: 0x5E_5E_68,
    };
    sticky_theme_from_palette(palette, true)
}

#[cfg(test)]
pub(super) fn test_paper_themes() -> impl Iterator<Item = (&'static str, StickyThemeColors)> {
    StickyColor::ALL
        .into_iter()
        .map(|color| (color_label(color), sticky_theme(color)))
        .chain([("다크", dark_test_theme())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_builtin_custom_and_missing_paper_colors() -> anyhow::Result<()> {
        let preset = CustomColorPreset::new("밤", 0x2B_2B_2E, 0, time::OffsetDateTime::UNIX_EPOCH)?;
        let color = NoteColor::Custom(preset.id);
        let presets = &[preset];
        let mint = NoteColor::BuiltIn(StickyColor::Mint);
        assert_eq!(resolve_color_label(mint, presets), "세이지");
        assert_eq!(
            resolve_sticky_theme(mint, presets),
            sticky_theme(StickyColor::Mint)
        );
        assert_eq!(resolve_color_label(color, presets), "밤");
        assert_eq!(
            resolve_sticky_theme(color, presets).background,
            palette_color(0x2B_2B_2E)
        );
        assert_eq!(resolve_color_label(color, &[]), "크림");
        assert_eq!(
            resolve_sticky_theme(color, &[]),
            sticky_theme(StickyColor::Yellow)
        );
        Ok(())
    }

    #[test]
    fn colors_have_korean_labels() {
        for (color, label) in [
            (StickyColor::Yellow, "크림"),
            (StickyColor::Mint, "세이지"),
            (StickyColor::Sky, "미스트"),
            (StickyColor::Lavender, "라벤더"),
            (StickyColor::Rose, "로즈"),
            (StickyColor::Graphite, "스톤"),
        ] {
            assert_eq!(color_label(color), label, "{color:?}");
        }
    }

    #[test]
    fn builtin_papers_use_light_interaction_colors() {
        for color in StickyColor::ALL {
            let theme = sticky_theme(color);
            assert!(!theme.is_dark, "{color:?}");
            assert_eq!(theme.selection, theme.link.opacity(0.20));
            assert_eq!(theme.quote_border, theme.muted_text.opacity(0.55));
            assert_eq!(theme.hover, theme.text.opacity(0.06), "{color:?}");
            assert_eq!(theme.active, theme.text.opacity(0.12), "{color:?}");
            assert_eq!(theme.accent_tint, theme.text.opacity(0.18), "{color:?}");
        }
    }

    #[test]
    fn dark_paper_uses_dark_interaction_colors() {
        let theme = dark_test_theme();
        let white = palette_color(0xFF_FF_FF);
        assert!(theme.is_dark);
        assert_eq!(theme.selection, theme.link.opacity(0.30));
        assert_eq!(theme.quote_border, theme.muted_text.opacity(0.65));
        assert_eq!(theme.hover, white.opacity(0.08));
        assert_eq!(theme.active, white.opacity(0.15));
        assert_eq!(theme.accent_tint, white.opacity(0.22));
    }

    #[test]
    fn hub_and_papers_share_danger_colors_by_tone() {
        for (_, theme) in test_paper_themes() {
            let hub = hub_surface(theme.is_dark);
            let (tint, fill, active, border, base) = if theme.is_dark {
                assert_eq!(theme.danger, palette_color(0xFC_A5_A5));
                (palette_color(0xF8_71_71), 0.14, 0.18, 0.30, theme.header)
            } else {
                assert_eq!(theme.danger, palette_color(0x7F_1D_1D));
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
        for (_, t) in test_paper_themes() {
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
