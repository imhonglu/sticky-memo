//! 허브 창 설정 팝오버에 자동 실행 스위치와 단축키 목록을 표시합니다.

use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    popover::Popover,
    switch::Switch,
};
use gpui_kit::{Anchor, Div, assets::IconName, div, prelude::*, px};

use sticky_memo_platform::HotkeyConfig;

use super::{NoteHubView, badge_pill, text_box};
use crate::{
    app_state::AppStore,
    shortcuts::LocalShortcut,
    theme::{HubSurface, layout, radius, space, typography},
};

impl NoteHubView {
    /// 자동 실행 설정과 앱 내부·전역 단축키를 표시합니다.
    pub(super) fn settings_popover(&self, hub: &HubSurface) -> Popover {
        let trigger = Button::new("settings")
            .small()
            .ghost()
            .rounded(px(radius::CONTROL))
            .icon(IconName::Settings)
            .tooltip("설정");
        let store = self.store.clone();
        let hub = *hub;
        Popover::new("settings-popover")
            .anchor(Anchor::TopRight)
            .border_1()
            .border_color(hub.card_border)
            .bg(hub.card)
            .rounded(px(radius::CARD))
            .p(px(layout::POPOVER_PADDING))
            .w(px(layout::SETTINGS_POPOVER_WIDTH))
            .trigger(trigger)
            .content(move |_, _, cx| {
                let enabled = store.read(cx).auto_start_enabled();
                let popover = cx.entity();
                let store = store.clone();
                let switch = Switch::new("auto-start-switch")
                    .small()
                    .checked(enabled)
                    .accessibility_label("시작 시 자동 실행")
                    .on_change(move |_, _, cx| {
                        store.update(cx, AppStore::toggle_auto_start);
                        popover.update(cx, |_, cx| cx.notify());
                    });
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::LG))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(text_box(typography::LABEL, hub.text).child("시작 시 자동 실행"))
                            .child(switch),
                    )
                    .child(
                        div()
                            .h(px(layout::DIVIDER_THICKNESS))
                            .w_full()
                            .bg(hub.card_border),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::SM))
                            .child(
                                text_box(typography::CAPTION_STRONG, hub.muted_text)
                                    .child("단축키"),
                            )
                            .children(shortcut_rows(&hub)),
                    )
            })
    }
}

fn shortcut_rows(hub: &HubSurface) -> [Div; 7] {
    let global = HotkeyConfig::default();
    [
        ("새 메모", LocalShortcut::NewNote.label()),
        ("메모 목록", LocalShortcut::ShowNoteList.label()),
        ("미리보기", LocalShortcut::TogglePreview.label()),
        ("상단 고정", LocalShortcut::ToggleAlwaysOnTop.label()),
        ("메모 검색", LocalShortcut::FocusSearch.label()),
        ("새 메모 (전역)", global.new_note_label.into()),
        ("목록 전환 (전역)", global.toggle_hub_label.into()),
    ]
    .map(|(action, keys)| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(text_box(typography::BODY_SM, hub.secondary_text).child(action))
            .child(badge_pill(hub).child(keys))
    })
}
