//! 메모 창 하단에 작업별 재시도 버튼과 체크리스트 진행률을 표시합니다.

use gpui_kit::component::{
    Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    text::TaskToggleEvent,
};
use gpui_kit::{Div, Window, assets::IconName, div, prelude::*, px};

use sticky_memo_domain::{ChecklistStats, StickyColor};

use super::StickyNoteView;
use crate::app_state::{COLOR_SAVE_ERROR, SAVE_ERROR};
use crate::theme::{
    StickyThemeColors, layout, radius, space, sticky_error_action_button, sticky_icon_button,
    typography,
};

/// 실패한 작업을 같은 설정으로 재시도하는 데 필요한 값을 보관합니다.
#[derive(Debug)]
pub(super) enum ActionError {
    Pin {
        enabled: bool,
        message: &'static str,
    },
    Color(StickyColor),
    Task(TaskToggleEvent),
}

impl ActionError {
    fn message(&self) -> &'static str {
        match self {
            Self::Pin { message, .. } => message,
            Self::Color(_) => COLOR_SAVE_ERROR,
            Self::Task(_) => "체크박스를 변경하지 못했습니다.",
        }
    }
}

impl StickyNoteView {
    fn retry_action(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        match self.action_error.take() {
            Some(ActionError::Pin { enabled, .. }) => self.set_pin(enabled, window, cx),
            Some(ActionError::Color(color)) => {
                self.set_color(color, cx);
            }
            Some(ActionError::Task(event)) => self.toggle_task(&event, window, cx),
            None => {}
        }
        cx.notify();
    }

    fn status_bar() -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(space::XS))
            .border_t_1()
            .px(px(layout::STICKY_BODY_X))
            .py(px(layout::STICKY_STATUS_Y))
            .text_size(px(typography::CAPTION.size))
            .line_height(px(typography::CAPTION.line_height))
            .font_weight(typography::CAPTION.weight)
    }

    fn error_bar(
        &self,
        theme: &StickyThemeColors,
        action: Option<&ActionError>,
        cx: &Context<'_, Self>,
    ) -> Div {
        let message = match action {
            Some(error) => error.message(),
            None if self.save_state.close_failed() => "창을 닫지 못했습니다.",
            None => SAVE_ERROR,
        };
        let retry = |id| {
            Button::new(id)
                .xsmall()
                .rounded(px(radius::CONTROL))
                .custom(sticky_error_action_button(theme, cx))
                .label("다시 시도")
        };
        let bar = Self::status_bar()
            .bg(theme.error_surface())
            .border_color(theme.danger_border)
            .text_color(theme.danger)
            .child(div().flex_1().min_w_0().child(message));
        if action.is_none() {
            return bar.child(
                retry("retry-save").on_click(cx.listener(|this, _, window, cx| {
                    this.retry_save(window, cx);
                })),
            );
        }
        bar.child(
            retry("retry-action").on_click(cx.listener(|this, _, window, cx| {
                this.retry_action(window, cx);
            })),
        )
        .child(
            Button::new("dismiss-action")
                .xsmall()
                .rounded(px(radius::CONTROL))
                .custom(sticky_icon_button(theme, false, cx))
                .icon(IconName::WindowClose)
                .tooltip("알림 닫기")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.action_error = None;
                    cx.notify();
                })),
        )
    }

    /// 오류가 있으면 진행률 대신 작업 오류와 저장 오류를 각각 표시합니다.
    pub(super) fn with_status(
        &self,
        root: Div,
        theme: &StickyThemeColors,
        stats: ChecklistStats,
        cx: &Context<'_, Self>,
    ) -> Div {
        let save_error = self.save_state.close_failed() || self.save_state.save_failed();
        root.when_some(self.action_error.as_ref(), |root, error| {
            root.child(self.error_bar(theme, Some(error), cx))
        })
        .when(save_error, |root| {
            root.child(self.error_bar(theme, None, cx))
        })
        .when(
            stats.total > 0 && !save_error && self.action_error.is_none(),
            |root| {
                root.child(
                    Self::status_bar()
                        .border_color(theme.border)
                        .text_color(theme.muted_text)
                        .child(Icon::new(IconName::ListChecks).xsmall())
                        .child(format!("{}/{} 완료", stats.completed, stats.total)),
                )
            },
        )
    }
}
