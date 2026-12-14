use gpui_kit::{
    App, Hsla,
    base::TextViewStyle,
    component::{ActiveTheme as _, button::ButtonCustomVariant},
    hsla, rgb,
};
use sticky_memo_domain::StickyColor;
use time::OffsetDateTime;

pub struct StickyThemeColors {
    pub background: Hsla,
    pub header: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub muted_text: Hsla,
    pub swatch: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    pub accent_tint: Hsla,
    pub is_dark: bool,
}

fn palette_color(value: u32) -> Hsla {
    // RGB 변환 시 반올림으로 채도가 1을 조금 넘을 수 있어 hsla로 정규화한다.
    let color = Hsla::from(rgb(value));
    hsla(color.h, color.s, color.l, color.a)
}

pub fn sticky_theme(color: StickyColor) -> StickyThemeColors {
    let palette = color.palette();
    let is_dark = color.is_dark();
    let (lightness, hover, active, tint) = if is_dark {
        (1., 0.09, 0.16, 0.18)
    } else {
        (0., 0.06, 0.12, 0.14)
    };
    StickyThemeColors {
        is_dark,
        hover: hsla(0., 0., lightness, hover),
        active: hsla(0., 0., lightness, active),
        accent_tint: hsla(0., 0., lightness, tint),
        background: palette_color(palette.background),
        header: palette_color(palette.header),
        border: palette_color(palette.border),
        text: palette_color(palette.text),
        muted_text: palette_color(palette.muted_text),
        swatch: palette_color(palette.swatch),
    }
}

pub fn sticky_icon_button(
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
        // GPUI는 기본 배경색을 20% 농도로 그린다. 선택된 버튼은 active 색을 사용한다.
        button
            .color(theme.accent_tint)
            .active(theme.accent_tint)
            .hover(theme.active)
    } else {
        button
    }
}

pub fn sticky_danger_button(theme: &StickyThemeColors, cx: &App) -> ButtonCustomVariant {
    let danger = cx.theme().danger;
    ButtonCustomVariant::new(cx)
        .foreground(theme.muted_text)
        .hover_foreground(danger)
        .hover(danger.opacity(0.10))
        .active(danger.opacity(0.18))
}

pub fn sticky_markdown_style(theme: &StickyThemeColors) -> TextViewStyle {
    TextViewStyle::default()
        .with_foreground(theme.text)
        .with_muted_foreground(theme.muted_text)
        .with_border(theme.border)
        .with_code_background(theme.header)
        .with_dark(theme.is_dark)
}

pub fn format_relative_time(updated_at: OffsetDateTime, now: OffsetDateTime) -> String {
    let elapsed = now - updated_at;
    if elapsed.whole_minutes() < 1 {
        return "방금 전".into();
    }
    let date = updated_at.to_offset(now.offset()).date();
    if date == now.date() {
        if elapsed.whole_hours() == 0 {
            format!("{}분 전", elapsed.whole_minutes())
        } else {
            format!("{}시간 전", elapsed.whole_hours())
        }
    } else if Some(date) == now.date().previous_day() {
        "어제".into()
    } else if date.year() == now.year() {
        format!("{}월 {}일", u8::from(date.month()), date.day())
    } else {
        format!(
            "{}.{:02}.{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time_uses_calendar_days_and_handles_clock_skew() {
        use time::{Date, Duration, Month};
        let now = Date::from_calendar_date(2026, Month::January, 4)
            .unwrap()
            .with_hms(12, 0, 0)
            .unwrap()
            .assume_utc();
        for (age, expected) in [
            (Duration::hours(-1), "방금 전"),
            (Duration::seconds(59), "방금 전"),
            (Duration::minutes(1), "1분 전"),
            (Duration::hours(2), "2시간 전"),
            (Duration::hours(13), "어제"),
            (Duration::days(2), "1월 2일"),
            (Duration::days(365), "2025.01.04"),
        ] {
            assert_eq!(format_relative_time(now - age, now), expected);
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
