//! 메모 창의 단일 타이틀바와 삭제 확인 팝오버를 구성합니다.

use gpui_kit::component::{
    Selectable as _, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    popover::Popover,
};
use gpui_kit::{Anchor, AnyElement, App, assets::IconName, div, prelude::*, px};

use sticky_memo_domain::NoteColor;

use super::StickyNoteView;
use crate::{
    shortcuts::LocalShortcut,
    theme::{
        StickyThemeColors, layout, radius, space, sticky_danger_button, sticky_error_action_button,
        sticky_icon_button, typography,
    },
};

impl StickyNoteView {
    fn delete_button(&self, theme: &StickyThemeColors, cx: &Context<'_, Self>) -> AnyElement {
        let trigger = Button::new("delete")
            .small()
            .rounded(px(radius::CONTROL))
            .custom(sticky_danger_button(theme, cx))
            .icon(IconName::Trash)
            .tooltip("삭제");
        let theme = *theme;
        let store = self.store.clone();
        let id = self.note_id;
        // 버튼이나 팝오버의 이벤트 처리가 끝난 뒤 편집기를 저장하고 닫습니다.
        let delete = move |cx: &mut App| {
            let store = store.clone();
            cx.defer(move |cx| {
                store.update(cx, |store, cx| store.soft_delete_note(id, cx));
            });
        };
        if self.editor.read(cx).value().trim().is_empty() {
            return trigger
                .on_click(move |_, _, cx| delete(cx))
                .into_any_element();
        }
        Popover::new("delete-popover")
            .anchor(Anchor::TopRight)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .rounded(px(radius::CARD))
            .p(px(layout::POPOVER_PADDING))
            .min_w(px(layout::CONFIRM_POPOVER_MIN_WIDTH))
            .trigger(trigger)
            .content(move |_, _, cx| {
                let cancel = Button::new("cancel-delete")
                    .xsmall()
                    .rounded(px(radius::CONTROL))
                    .custom(sticky_icon_button(&theme, false, cx))
                    .label("취소")
                    .on_click(cx.listener(|state, _, window, cx| state.dismiss(window, cx)));
                let delete = delete.clone();
                let confirm = Button::new("confirm-delete")
                    .xsmall()
                    .rounded(px(radius::CONTROL))
                    .custom(sticky_error_action_button(&theme, cx))
                    .border_1()
                    .border_color(theme.danger_border)
                    .label("삭제")
                    .on_click(cx.listener(move |state, _, window, cx| {
                        state.dismiss(window, cx);
                        delete(cx);
                    }));
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::MD))
                    .child(
                        div()
                            .text_size(px(typography::LABEL.size))
                            .line_height(px(typography::LABEL.line_height))
                            .font_weight(typography::LABEL.weight)
                            .text_color(theme.text)
                            .child("이 메모를 삭제할까요?"),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(space::XS))
                            .child(cancel)
                            .child(confirm),
                    )
            })
            .into_any_element()
    }

    /// 창 이동 영역과 양쪽 버튼 그룹을 분리해 표시합니다.
    pub(super) fn header(
        &self,
        theme: &StickyThemeColors,
        color: NoteColor,
        pinned: bool,
        cx: &Context<'_, Self>,
    ) -> TitleBar {
        let button = |id: &'static str, active| {
            Button::new(id)
                .small()
                .rounded(px(radius::CONTROL))
                .custom(sticky_icon_button(theme, active, cx))
        };
        let (pin_icon, pin_label) = if pinned {
            (IconName::Pin, "상단 고정 해제")
        } else {
            (IconName::PinOff, "상단 고정")
        };
        let pin = button("pin", pinned)
            .selected(pinned)
            .toggled(pinned)
            .icon(pin_icon)
            .tooltip(format!(
                "{pin_label} ({})",
                LocalShortcut::ToggleAlwaysOnTop.label()
            ))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_pin(window, cx)));
        // Windows에서 버튼 아래의 Drag 히트박스가 마우스 해제를 가로채지 않도록 합니다.
        let note_actions = div()
            .flex()
            .items_center()
            .gap(px(space::XS))
            .occlude()
            .child(
                button("new", false)
                    .icon(IconName::Plus)
                    .tooltip(format!("새 메모 ({})", LocalShortcut::NewNote.label()))
                    .on_click(cx.listener(|this, _, _, cx| this.new_note(cx))),
            );
        let tools = div()
            .flex()
            .items_center()
            .gap(px(space::XS))
            .pr(px(space::MD))
            .occlude()
            .child(self.color_popover(color, theme, cx))
            .child(pin)
            .child(
                button("note-list", false)
                    .icon(IconName::LayoutList)
                    .tooltip(format!(
                        "메모 목록 ({})",
                        LocalShortcut::ShowNoteList.label()
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.open_note_list(cx))),
            )
            .child(self.delete_button(theme, cx));
        #[cfg(not(target_os = "macos"))]
        let tools = tools
            .child(
                div()
                    .w(px(layout::DIVIDER_THICKNESS))
                    .h(px(layout::TITLE_BAR_DIVIDER_HEIGHT))
                    .mx(px(space::XXS))
                    .bg(theme.border),
            )
            .child(
                button("close", false)
                    .icon(IconName::WindowClose)
                    .tooltip("창 닫기")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.close(window, cx) {
                            window.remove_window();
                        }
                    })),
            );
        TitleBar::new()
            .window_controls(false)
            .when(cfg!(not(target_os = "macos")), |bar| bar.pl(px(space::MD)))
            .bg(theme.header)
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .child(note_actions)
                    .child(div().flex_1().h_full())
                    .child(tools),
            )
    }
}
