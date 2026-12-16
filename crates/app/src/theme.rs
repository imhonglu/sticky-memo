//! 두 창의 디자인 토큰을 정의하고 시스템 외관 동기화와 테마 스타일을 제공합니다.

mod buttons;
mod contrast;
mod editor;
pub(crate) mod fonts;
mod oklch;
mod palette;

use gpui_kit::{
    App, Window,
    component::{ActiveTheme as _, Theme, ThemeMode},
};

pub(crate) use buttons::{
    hub_danger_button, sticky_danger_button, sticky_error_action_button, sticky_icon_button,
};
pub(crate) use contrast::open_indicator_on_hub;
pub(crate) use editor::{sticky_editor_style, sticky_markdown_style};
pub(crate) use oklch::{DerivedStickyTheme, derive_custom_sticky_theme};
pub(crate) use palette::{
    HubSurface, StickyThemeColors, color_label, hub_surface, resolve_color_label,
    resolve_sticky_theme, sticky_theme,
};

/// 4px 격자와 2px 반 단위로 구성한 기본 간격입니다.
pub(crate) mod space {
    pub(crate) const XXS: f32 = 2.0;
    pub(crate) const XS: f32 = 4.0;
    pub(crate) const SM: f32 = 6.0;
    pub(crate) const MD: f32 = 8.0;
    pub(crate) const MD_PLUS: f32 = 10.0;
    pub(crate) const LG: f32 = 12.0;
    pub(crate) const XL: f32 = 16.0;
}

/// 구성 요소별 모서리 반경을 픽셀 단위로 정의합니다.
pub(crate) mod radius {
    pub(crate) const CONTROL: f32 = 4.0;
    pub(crate) const SURFACE: f32 = 6.0;
    pub(crate) const CARD: f32 = 8.0;
}

/// 두 창의 배치와 구성 요소별 치수를 정의합니다. 기본 단위는 픽셀입니다.
pub(crate) mod layout {
    use super::space;

    pub(crate) const HUB_DEFAULT_WIDTH: f32 = 380.0;
    pub(crate) const HUB_DEFAULT_HEIGHT: f32 = 580.0;
    pub(crate) const HUB_MIN_WIDTH: f32 = 320.0;
    pub(crate) const HUB_MIN_HEIGHT: f32 = 400.0;
    pub(crate) const WINDOW_CASCADE_ORIGIN: f32 = 100.0;
    pub(crate) const WINDOW_CASCADE_STEP: f32 = 24.0;
    pub(crate) const WINDOW_CASCADE_SLOTS: usize = 10;

    #[cfg(not(target_os = "macos"))]
    pub(crate) const TITLE_BAR_DIVIDER_HEIGHT: f32 = 14.0;
    pub(crate) const DIVIDER_THICKNESS: f32 = 1.0;

    pub(crate) const STICKY_BODY_X: f32 = space::XL;
    pub(crate) const STICKY_BODY_Y: f32 = space::LG;
    pub(crate) const STICKY_STATUS_Y: f32 = space::SM;

    pub(crate) const HUB_BODY_X: f32 = space::LG;
    pub(crate) const HUB_BODY_TOP: f32 = space::LG;
    pub(crate) const HUB_BODY_BOTTOM: f32 = space::MD;
    pub(crate) const HUB_SECTION_GAP: f32 = space::MD_PLUS;
    pub(crate) const HUB_CARD_GAP: f32 = space::MD;
    pub(crate) const HUB_CARD_X: f32 = space::LG;
    pub(crate) const HUB_CARD_Y: f32 = space::MD_PLUS;
    pub(crate) const HUB_CARD_HEADER_HEIGHT: f32 = 24.0;
    pub(crate) const HUB_CARD_BAR_HEIGHT: f32 = 3.0;

    pub(crate) const POPOVER_COMPACT_PADDING: f32 = space::MD;
    pub(crate) const POPOVER_PADDING: f32 = space::LG;
    pub(crate) const SETTINGS_POPOVER_WIDTH: f32 = 304.0;
    pub(crate) const CONFIRM_POPOVER_MIN_WIDTH: f32 = 200.0;

    pub(crate) const BANNER_X: f32 = space::MD_PLUS;
    pub(crate) const BANNER_Y: f32 = space::SM;
    pub(crate) const BADGE_X: f32 = space::SM;
    pub(crate) const BADGE_Y: f32 = space::XXS;

    pub(crate) const MARKDOWN_PARAGRAPH_GAP_REMS: f32 = space::MD_PLUS / 16.0;
    pub(crate) const BLOCKQUOTE_BORDER_WIDTH: f32 = 3.0;

    pub(crate) const SWATCH_COMPACT: f32 = 14.0;
    pub(crate) const SWATCH_POPOVER: f32 = 22.0;
    pub(crate) const SWATCH_RING_GAP: f32 = space::XXS;
    pub(crate) const OPEN_DOT_SIZE: f32 = 8.0;
    pub(crate) const SWATCH_HOVER_RING_OPACITY: f32 = 0.6;
}

/// 마크다운과 두 창의 역할별 글자 크기, 행간, 굵기를 정의합니다.
pub(crate) mod typography {
    use gpui_kit::FontWeight;

    use sticky_memo_domain::BodyFontSize;

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub(crate) struct TypeScale {
        pub(crate) size: f32,
        pub(crate) line_height: f32,
        pub(crate) weight: FontWeight,
    }

    impl TypeScale {
        const fn new(size: f32, line_height: f32, weight: FontWeight) -> Self {
            Self {
                size,
                line_height,
                weight,
            }
        }
    }

    pub(crate) const MD_H1: TypeScale = TypeScale::new(18.0, 24.0, FontWeight::BOLD);
    pub(crate) const MD_H2: TypeScale = TypeScale::new(16.0, 22.0, FontWeight::SEMIBOLD);
    pub(crate) const MD_H3: TypeScale = TypeScale::new(15.0, 21.0, FontWeight::SEMIBOLD);
    pub(crate) const MD_H4: TypeScale = TypeScale::new(14.0, 20.0, FontWeight::SEMIBOLD);
    pub(crate) const MD_H5: TypeScale = TypeScale::new(13.0, 19.0, FontWeight::SEMIBOLD);
    pub(crate) const MD_H6: TypeScale = TypeScale::new(13.0, 18.0, FontWeight::SEMIBOLD);

    /// 본문 프리셋의 글자 크기와 행간을 함께 적용합니다.
    pub(crate) const fn body_scale(size: BodyFontSize) -> TypeScale {
        TypeScale::new(size.px(), size.line_height(), FontWeight::NORMAL)
    }

    pub(crate) const BODY: TypeScale = body_scale(BodyFontSize::Medium);
    pub(crate) const CODE: TypeScale = TypeScale::new(13.0, 20.0, FontWeight::NORMAL);
    pub(crate) const TITLE: TypeScale = TypeScale::new(14.0, 20.0, FontWeight::SEMIBOLD);
    pub(crate) const LABEL: TypeScale = TypeScale::new(13.0, 19.0, FontWeight::SEMIBOLD);
    pub(crate) const BODY_SM: TypeScale = TypeScale::new(13.0, 19.0, FontWeight::NORMAL);
    pub(crate) const CAPTION: TypeScale = TypeScale::new(12.0, 16.0, FontWeight::NORMAL);
    pub(crate) const CAPTION_STRONG: TypeScale = TypeScale::new(12.0, 16.0, FontWeight::SEMIBOLD);
}

/// 시스템 외관이 바뀐 경우에만 전체 창의 테마를 갱신합니다.
pub(crate) fn sync_system_appearance_if_changed(window: &mut Window, cx: &mut App) {
    if ThemeMode::from(window.appearance()) != cx.theme().mode {
        Theme::sync_system_appearance(Some(window), cx);
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{FontWeight, component::TITLE_BAR_HEIGHT, px};

    use sticky_memo_domain::BodyFontSize;

    use super::{layout, radius, space, typography};

    #[test]
    fn body_scale_uses_preset_metrics_and_normal_weight() {
        assert_eq!(
            typography::BODY,
            typography::body_scale(BodyFontSize::Medium)
        );
        for size in BodyFontSize::ALL {
            assert_eq!(
                typography::body_scale(size),
                typography::TypeScale {
                    size: size.px(),
                    line_height: size.line_height(),
                    weight: FontWeight::NORMAL,
                }
            );
        }
    }

    #[test]
    fn title_bar_and_radius_hierarchy_match_design_spec() {
        assert_eq!(TITLE_BAR_HEIGHT, px(34.0));
        const {
            assert!(radius::CARD > radius::SURFACE);
            assert!(radius::SURFACE > radius::CONTROL);
        }
        assert!((layout::MARKDOWN_PARAGRAPH_GAP_REMS * 16.0 - space::MD_PLUS).abs() < f32::EPSILON);
    }

    #[test]
    fn all_typography_roles_meet_minimum_size_and_monotonic_headings() {
        for role in [
            typography::MD_H1,
            typography::MD_H2,
            typography::MD_H3,
            typography::MD_H4,
            typography::MD_H5,
            typography::MD_H6,
            typography::BODY,
            typography::CODE,
            typography::TITLE,
            typography::LABEL,
            typography::BODY_SM,
            typography::CAPTION,
            typography::CAPTION_STRONG,
        ] {
            assert!(role.size >= 12.0);
            assert!(role.line_height > role.size);
        }
        let headings = [
            typography::MD_H1,
            typography::MD_H2,
            typography::MD_H3,
            typography::MD_H4,
            typography::MD_H5,
            typography::MD_H6,
        ];
        for pair in headings.windows(2) {
            assert!(pair[0].size >= pair[1].size);
            assert!(pair[0].line_height > pair[1].line_height);
        }
    }
}
