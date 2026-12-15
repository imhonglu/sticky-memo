//! 두 창의 디자인 토큰을 정의하고 시스템 외관 동기화와 테마 스타일을 제공합니다.

mod buttons;
mod contrast;
mod editor;
mod palette;

use gpui_kit::{
    App, Window,
    component::{ActiveTheme as _, Theme, ThemeMode},
};

pub(crate) use buttons::{
    hub_danger, hub_danger_button, sticky_danger_button, sticky_error_action_button,
    sticky_icon_button,
};
pub(crate) use contrast::open_indicator_on_hub;
pub(crate) use editor::{sticky_editor_style, sticky_markdown_style};
pub(crate) use palette::{HubSurface, StickyThemeColors, color_label, hub_surface, sticky_theme};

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
