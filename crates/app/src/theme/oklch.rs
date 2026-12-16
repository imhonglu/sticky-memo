//! 사용자 배경의 색상각을 유지하며 OKLCH 명도와 채도로 WCAG 대비를 맞춥니다.
//! 변환 행렬은 <https://bottosson.github.io/posts/oklab/>을 따릅니다.

use gpui_kit::Hsla;

use super::palette::{StickyPalette, StickyThemeColors, palette_color, sticky_theme_from_palette};

/// 실제로 표시할 테마와 배경 보정 결과입니다.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DerivedStickyTheme {
    pub(crate) theme: StickyThemeColors,
    /// 입력 배경이 대비 기준에 미달해 명도나 채도를 보정했는지 나타냅니다.
    pub(crate) adjusted: bool,
    /// 본문, 보조 문자와 위험 동작의 모든 표시 상태 중 가장 낮은 대비율입니다.
    pub(crate) min_contrast: f32,
}

fn linear(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "sRGB 채널을 0~255로 제한하고 반올림합니다."
)]
fn srgb_byte(channel: f64) -> u8 {
    let value = if channel <= 0.003_130_8 {
        12.92 * channel
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    };
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn relative_luminance([red, green, blue]: [f64; 3]) -> f64 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// 색역 경계와 대비 경계 모두 통과한 쪽 끝점을 보존합니다.
/// 16회면 단위 구간을 8비트 채널의 한 단계보다 충분히 작게 나눕니다.
fn search(mut safe: f64, mut target: f64, passes: impl Fn(f64) -> bool) -> f64 {
    if passes(target) {
        return target;
    }
    for _ in 0..16 {
        let mid = safe.midpoint(target);
        if passes(mid) {
            safe = mid;
        } else {
            target = mid;
        }
    }
    safe
}

#[derive(Clone, Copy)]
struct Oklch {
    l: f64,
    c: f64,
    h: f64,
}

impl Oklch {
    fn from_linear([red, green, blue]: [f64; 3]) -> Self {
        let l = (0.412_221_470_8 * red + 0.536_332_536_3 * green + 0.051_445_992_9 * blue).cbrt();
        let m = (0.211_903_498_2 * red + 0.680_699_545_1 * green + 0.107_396_956_6 * blue).cbrt();
        let s = (0.088_302_461_9 * red + 0.281_718_837_6 * green + 0.629_978_700_5 * blue).cbrt();
        let lab_a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
        let lab_b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
        Self {
            l: 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
            c: lab_a.hypot(lab_b),
            h: lab_b.atan2(lab_a),
        }
    }

    fn to_linear(self) -> [f64; 3] {
        let (sin, cos) = self.h.sin_cos();
        let lab_a = self.c * cos;
        let lab_b = self.c * sin;
        let l = (self.l + 0.396_337_777_4 * lab_a + 0.215_803_757_3 * lab_b).powi(3);
        let m = (self.l - 0.105_561_345_8 * lab_a - 0.063_854_172_8 * lab_b).powi(3);
        let s = (self.l - 0.089_484_177_5 * lab_a - 1.291_485_548_0 * lab_b).powi(3);
        [
            4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
            -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
            -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
        ]
    }

    /// 명도와 색상각을 고정하고 sRGB 색역 안에 드는 최대 채도를 찾습니다.
    fn rgb_at(self, l: f64) -> u32 {
        let channels = |c| Self { l, c, ..self }.to_linear();
        // 변환 행렬 반올림으로 sRGB 원색이 색역 경계를 조금 넘을 수 있습니다.
        let in_gamut = |rgb: [f64; 3]| rgb.into_iter().all(|v| (-1e-7..=1.000_000_1).contains(&v));
        let rgb = channels(self.c);
        let rgb = if in_gamut(rgb) {
            rgb
        } else {
            channels(search(0.0, self.c, |c| in_gamut(channels(c))))
        };
        let [red, green, blue] = rgb.map(srgb_byte);
        u32::from_be_bytes([0, red, green, blue])
    }

    fn dark_subtle_lightness(self) -> f64 {
        (self.l + 0.045).min(0.40)
    }

    fn palette(self, background: u32, dark: bool) -> StickyPalette {
        let (header, subtle, border, text_l, text_c) = if dark {
            (
                (self.l - 0.035).max(0.08),
                self.dark_subtle_lightness(),
                self.l + 0.10,
                0.96,
                0.012,
            )
        } else {
            (self.l - 0.032, self.l - 0.022, self.l - 0.095, 0.24, 0.025)
        };
        let text = Self {
            c: self.c.min(text_c),
            ..self
        }
        .rgb_at(text_l);
        StickyPalette {
            background,
            header: self.rgb_at(header),
            surface_subtle: self.rgb_at(subtle),
            border: self.rgb_at(border),
            text,
            // 배경이 확정된 뒤 보조 문자와 스와치의 대비를 따로 맞춥니다.
            muted_text: text,
            swatch: background,
        }
    }
}

fn contrast(foreground: Hsla, background: Hsla) -> f64 {
    let luminance = |color: Hsla| {
        let rgb = color.to_rgb();
        relative_luminance([rgb.r, rgb.g, rgb.b].map(|v| linear(f64::from(v))))
    };
    let a = luminance(background.blend(foreground));
    let b = luminance(background);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn text_contrast(text: Hsla, theme: &StickyThemeColors) -> f64 {
    [theme.background, theme.header, theme.surface_subtle]
        .into_iter()
        .map(|bg| contrast(text, bg))
        .fold(f64::INFINITY, f64::min)
}

fn danger_contrast(theme: &StickyThemeColors, bg: Hsla) -> f64 {
    [
        bg,
        bg.blend(theme.danger_bg),
        bg.blend(theme.danger_active_bg),
    ]
    .into_iter()
    .map(|bg| contrast(theme.danger, bg))
    .fold(f64::INFINITY, f64::min)
}

fn safe_surface(theme: &StickyThemeColors, bg: Hsla) -> bool {
    let minimum = if theme.is_dark { 6.2 } else { 4.7 };
    [theme.link, theme.link_hover]
        .into_iter()
        .all(|link| contrast(link, bg) >= minimum)
        && danger_contrast(theme, bg) >= 4.7
}

fn safe_background(palette: StickyPalette, dark: bool) -> bool {
    let theme = sticky_theme_from_palette(palette, dark);
    [theme.background, theme.header, theme.surface_subtle]
        .into_iter()
        .all(|bg| safe_surface(&theme, bg))
        && danger_contrast(&theme, theme.error_surface()) >= 4.7
}

fn accessible_palette(seed: Oklch, seed_rgb: u32, dark: bool) -> (StickyPalette, bool) {
    let mut palette = seed.palette(seed_rgb, dark);
    if dark {
        // #2B2B2E처럼 본문은 통과해도 보조 배경을 0.045만큼 밝히면 링크 대비가
        // 부족할 수 있습니다. 이때는 원색을 보존하고 보조 배경의 밝기만 제한합니다.
        let theme = sticky_theme_from_palette(palette, dark);
        if safe_surface(&theme, theme.background) && !safe_surface(&theme, theme.surface_subtle) {
            let subtle_l = search(seed.l, seed.dark_subtle_lightness(), |l| {
                safe_surface(&theme, palette_color(seed.rgb_at(l)))
            });
            palette.surface_subtle = seed.rgb_at(subtle_l);
        }
    }
    if safe_background(palette, dark) {
        return (palette, false);
    }

    let (safe, target, cap) = if dark {
        (0.12, seed.l.min(0.30), 0.06)
    } else {
        (0.98, seed.l.max(0.72), 0.09)
    };
    let candidate = |l| {
        let color = Oklch {
            l,
            c: seed.c.min(cap),
            ..seed
        };
        color.palette(color.rgb_at(l), dark)
    };
    let lightness = search(safe, target, |l| safe_background(candidate(l), dark));
    // 미세한 명도 보정은 8비트 변환 후 배경 RGB가 같아도 헤더 색상을 바꿀 수 있습니다.
    (candidate(lightness), true)
}

/// 하위 24비트를 sRGB 배경으로 해석하고 대비가 충분하면 원색을 그대로 사용합니다.
pub(crate) fn derive_custom_sticky_theme(seed_rgb: u32) -> DerivedStickyTheme {
    let seed_rgb = seed_rgb & 0x00FF_FFFF;
    let [_, r, g, b] = seed_rgb.to_be_bytes();
    let rgb = [r, g, b].map(|v| linear(f64::from(v) / 255.0));
    let dark = relative_luminance(rgb) < 0.18;
    let seed = Oklch::from_linear(rgb);
    let (mut palette, adjusted) = accessible_palette(seed, seed_rgb, dark);
    let surfaces = sticky_theme_from_palette(palette, dark);
    let muted = Oklch {
        c: seed.c.min(0.035),
        ..seed
    };
    let (safe, target) = if dark { (0.92, 0.55) } else { (0.24, 0.65) };
    let muted_l = search(safe, target, |l| {
        text_contrast(palette_color(muted.rgb_at(l)), &surfaces) >= 4.8
    });
    palette.muted_text = muted.rgb_at(muted_l);
    let swatch = seed.rgb_at(if dark { 0.45 } else { 0.72 });
    if contrast(surfaces.text, palette_color(swatch)) >= 3.3 {
        palette.swatch = swatch;
    }

    let theme = sticky_theme_from_palette(palette, dark);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "대비율은 1~21 범위이고 표시용으로만 f32를 사용합니다."
    )]
    let min_contrast = [theme.background, theme.header, theme.error_surface()]
        .into_iter()
        .map(|bg| danger_contrast(&theme, bg))
        .fold(
            text_contrast(theme.text, &theme).min(text_contrast(theme.muted_text, &theme)),
            f64::min,
        ) as f32;
    DerivedStickyTheme {
        theme,
        adjusted,
        min_contrast,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 앱의 contrast.rs와 같은 f32 정밀도로 실제 표시 색상을 독립 검증합니다.
    fn ratio(fg: Hsla, bg: Hsla) -> f32 {
        let luminance = |color: Hsla| {
            let rgb = color.to_rgb();
            let [r, g, b] = [rgb.r, rgb.g, rgb.b].map(|v| {
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let a = luminance(bg.blend(fg));
        let b = luminance(bg);
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn assert_accessible(seed: u32, derived: &DerivedStickyTheme) {
        let t = derived.theme;
        let check = |fg, bg, minimum| {
            let actual = ratio(fg, bg);
            assert!(
                actual >= minimum,
                "#{seed:06X} {fg:?} on {bg:?}: {actual} < {minimum}"
            );
            actual
        };
        let mut lowest = f32::INFINITY;
        for bg in [t.background, t.header, t.surface_subtle] {
            lowest = lowest.min(check(t.text, bg, 4.5));
            lowest = lowest.min(check(t.muted_text, bg, 4.8));
            for link in [t.link, t.link_hover] {
                let minimum = if t.is_dark { 6.2 } else { 4.7 };
                check(link, bg, minimum);
            }
        }
        for bg in [t.background, t.header, t.error_surface()] {
            lowest = lowest.min(check(t.danger, bg, 4.7));
            for tint in [t.danger_bg, t.danger_active_bg] {
                lowest = lowest.min(check(t.danger, bg.blend(tint), 4.7));
            }
        }
        assert!(
            (derived.min_contrast - lowest).abs() < 0.000_01,
            "#{seed:06X}"
        );
        for bg in [
            t.surface_subtle,
            t.surface_subtle.blend(t.danger_bg),
            t.surface_subtle.blend(t.danger_active_bg),
        ] {
            check(t.danger, bg, 4.7);
        }
        check(t.text, t.background.blend(t.selection), 4.5);
        check(t.text, t.swatch, 3.3);
        for color in [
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
            t.error_surface(),
        ] {
            assert!(
                [color.h, color.s, color.l, color.a]
                    .into_iter()
                    .all(|v| (0.0..=1.0).contains(&v)),
                "#{seed:06X} {color:?}"
            );
        }
    }

    #[test]
    fn all_4096_srgb_grid_colors_meet_wcag_aa() {
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    let seed = u32::from_be_bytes([0, r, g, b]);
                    assert_accessible(seed, &derive_custom_sticky_theme(seed));
                }
            }
        }
    }

    #[test]
    fn preserves_safe_seeds_and_adjusts_unsafe_seeds() {
        for (seed, dark, adjusted) in [
            (0xF3_EE_DC, false, false),
            (0x2B_2B_2E, true, false),
            (0x80_80_80, false, true),
            (0xFF_00_FF, false, true),
            (0x75_75_75, true, true),
            (0x76_76_76, false, true),
        ] {
            let derived = derive_custom_sticky_theme(seed | 0xFF00_0000);
            assert_eq!(derived.theme.is_dark, dark, "#{seed:06X}");
            assert_eq!(derived.adjusted, adjusted, "#{seed:06X}");
            assert_eq!(
                derived.theme.background != palette_color(seed),
                adjusted,
                "#{seed:06X}"
            );
            assert_accessible(seed, &derived);
        }
    }

    #[test]
    fn oklch_matches_srgb_red_and_round_trips_primaries() {
        let red = Oklch::from_linear([1.0, 0.0, 0.0]);
        assert!((red.l - 0.627_955).abs() < 1e-6);
        assert!((red.c - 0.257_683).abs() < 1e-6);
        assert!((red.h.to_degrees() - 29.234).abs() < 0.001);
        for rgb in [0xFF_00_00_u32, 0x00_FF_00, 0x00_00_FF, 0xFF_FF_FF, 0] {
            let [_, r, g, b] = rgb.to_be_bytes();
            let color = Oklch::from_linear([r, g, b].map(|v| linear(f64::from(v) / 255.0)));
            assert_eq!(color.rgb_at(color.l), rgb);
        }
    }
}
