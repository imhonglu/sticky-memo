use gpui_kit::{
    App, Hsla,
    base::TextViewStyle,
    component::{ActiveTheme as _, button::ButtonCustomVariant},
    hsla, rgb,
};
use time::OffsetDateTime;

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

/// 현재 시각의 시간대를 기준으로 수정 시각을 상대 시간이나 날짜로 표시합니다.
pub(crate) fn format_relative_time(updated_at: OffsetDateTime, now: OffsetDateTime) -> String {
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
    use time::{Date, Duration, Month};

    use super::*;

    #[test]
    fn relative_time_uses_calendar_days_and_handles_clock_skew() {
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
