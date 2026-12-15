//! 메모 창의 단일 타이틀바와 색상 선택기를 구성합니다.

use gpui_kit::component::{
    Icon, Selectable as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    popover::Popover,
};
use gpui_kit::{Anchor, Context, assets::IconName, div, prelude::*, px, transparent_black};

use sticky_memo_domain::StickyColor;

use super::StickyNoteView;
use crate::{
    shortcuts::LocalShortcut,
    theme::{
        StickyThemeColors, radius, spacing, sticky_danger_button, sticky_icon_button, sticky_theme,
    },
};

impl StickyNoteView {
    fn picker(selected: StickyColor, theme: &StickyThemeColors, cx: &Context<'_, Self>) -> Popover {
        let trigger = Button::new("color")
            .small()
            .rounded(px(radius::CONTROL))
            .custom(sticky_icon_button(theme, false, cx))
            .compact()
            .w_6()
            .p_0()
            .tooltip("메모 색상")
            .child(
                div()
                    .size(px(spacing::SWATCH_COMPACT))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.muted_text)
                    .bg(theme.swatch),
            );
        let view = cx.weak_entity();
        let ring = theme.text;
        let hover_ring = theme.muted_text.opacity(0.6);
        Popover::new("color-popover")
            .anchor(Anchor::TopRight)
            .rounded(px(radius::CARD))
            .border_color(theme.border)
            .bg(theme.background)
            .p_2()
            .trigger(trigger)
            .content(move |_, _, cx| {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(StickyColor::ALL.map(|color| {
                        let view = view.clone();
                        let option = sticky_theme(color);
                        let checked = color == selected;
                        let swatch = div()
                            .size(px(spacing::SWATCH_POPOVER))
                            .rounded_full()
                            .border_1()
                            .border_color(option.border)
                            .bg(option.swatch)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(option.text)
                            .when(checked, |dot| {
                                dot.child(Icon::new(IconName::Check).xsmall())
                            });
                        div()
                            .id(color.as_str())
                            .flex_shrink_0()
                            .p(px(2.0))
                            .rounded_full()
                            .border_2()
                            .border_color(if checked { ring } else { transparent_black() })
                            .when(!checked, |ring| ring.hover(|s| s.border_color(hover_ring)))
                            .cursor_pointer()
                            .child(swatch)
                            .on_click(cx.listener(move |state, _, window, cx| {
                                if let Ok(true) =
                                    view.update(cx, |view, cx| view.set_color(color, cx))
                                {
                                    state.dismiss(window, cx);
                                }
                            }))
                    }))
            })
    }

    /// 창 이동 영역과 양쪽 버튼 그룹을 분리해 표시합니다.
    pub(super) fn header(
        &self,
        theme: &StickyThemeColors,
        color: StickyColor,
        pinned: bool,
        cx: &Context<'_, Self>,
    ) -> TitleBar {
        let button = |id: &'static str, active| {
            Button::new(id)
                .small()
                .rounded(px(radius::CONTROL))
                .custom(sticky_icon_button(theme, active, cx))
        };
        let pin = button("pin", pinned)
            .selected(pinned)
            .toggled(pinned)
            .icon(if pinned {
                IconName::Pin
            } else {
                IconName::PinOff
            })
            .tooltip(format!(
                "항상 위에 표시 ({})",
                LocalShortcut::ToggleAlwaysOnTop.label()
            ))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_pin(window, cx)));
        let preview = button("preview", self.preview_body.is_some())
            .selected(self.preview_body.is_some())
            .toggled(self.preview_body.is_some())
            .icon(if self.preview_body.is_some() {
                IconName::Pencil
            } else {
                IconName::Eye
            })
            .tooltip(format!(
                "{} ({})",
                if self.preview_body.is_some() {
                    "편집하기"
                } else {
                    "미리보기"
                },
                LocalShortcut::TogglePreview.label()
            ))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_preview(window, cx)));
        let delete = Button::new("delete")
            .small()
            .rounded(px(radius::CONTROL))
            .custom(sticky_danger_button(theme, cx))
            .icon(IconName::Trash)
            .tooltip("삭제")
            .on_click(cx.listener(|this, _, _, cx| {
                // 현재 편집기의 이벤트 처리가 끝난 뒤 저장소에서 같은 편집기를 갱신합니다.
                let store = this.store.clone();
                let id = this.note_id;
                cx.defer(move |cx| store.update(cx, |store, cx| store.soft_delete_note(id, cx)));
            }));
        // Windows에서 버튼 아래의 Drag 히트박스가 마우스 해제를 가로채지 않도록 합니다.
        let new_note = div().flex().items_center().occlude().child(
            button("new", false)
                .icon(IconName::Plus)
                .tooltip(format!("새 메모 ({})", LocalShortcut::NewNote.label()))
                .on_click(cx.listener(|this, _, _, cx| this.new_note(cx))),
        );
        let tools = div()
            .flex()
            .items_center()
            .gap_1()
            .pr_2()
            .occlude()
            .child(Self::picker(color, theme, cx))
            .child(pin)
            .child(preview)
            .child(delete);
        #[cfg(not(target_os = "macos"))]
        let tools = tools
            .child(div().w(px(1.0)).h(px(14.0)).mx_0p5().bg(theme.border))
            .child(
                Button::new("close")
                    .small()
                    .rounded(px(radius::CONTROL))
                    .custom(sticky_danger_button(theme, cx))
                    .icon(IconName::WindowClose)
                    .tooltip("닫기")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.close(window, cx) {
                            window.remove_window();
                        }
                    })),
            );
        TitleBar::new()
            .window_controls(false)
            .when(cfg!(not(target_os = "macos")), Styled::pl_2)
            .bg(theme.header)
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .child(new_note)
                    .child(div().flex_1().h_full())
                    .child(tools),
            )
    }
}
