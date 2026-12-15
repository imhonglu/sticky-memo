//! 허브 창과 스티키 창의 버튼에 상태별 색상을 적용합니다.

use gpui_kit::{
    App, Hsla,
    component::{ActiveTheme as _, button::ButtonCustomVariant},
};

use super::palette::{StickyThemeColors, hub_surface};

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
