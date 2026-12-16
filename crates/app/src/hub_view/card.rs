//! 허브 창의 메모 카드에 요약과 체크리스트 진행률, 삭제 버튼을 표시합니다.

use gpui_kit::component::{
    Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    tooltip::Tooltip,
};
use gpui_kit::{Div, SharedString, assets::IconName, div, prelude::*, px};
use time::OffsetDateTime;

use sticky_memo_domain::Note;

use super::{NoteHubView, caption, card_title, preview_text};
use crate::{
    relative_time::format_relative_time,
    theme::{
        self, HubSurface, hub_danger_button, open_indicator_on_hub, radius, spacing, sticky_theme,
    },
};

impl NoteHubView {
    fn card_heading(
        note: &Note,
        opened: bool,
        pinned: bool,
        now: OffsetDateTime,
        sticky: &theme::StickyThemeColors,
        hub: &HubSurface,
    ) -> Div {
        div()
            .flex()
            .h_6()
            .items_center()
            .gap_1p5()
            .child(card_title(hub).min_w_0().truncate().child(note.title()))
            .when(pinned, |row| {
                row.child(
                    div()
                        .id(SharedString::from(format!("pin-{}", note.id)))
                        .tooltip(|window, cx| Tooltip::new("상단 고정됨").build(window, cx))
                        .child(Icon::new(IconName::Pin).xsmall().text_color(hub.muted_text)),
                )
            })
            .child(div().flex_1())
            .when(opened, |row| {
                let indicator = open_indicator_on_hub(sticky.swatch, hub);
                row.child(
                    div()
                        .id(SharedString::from(format!("open-{}", note.id)))
                        .p_1()
                        .flex_shrink_0()
                        .tooltip(|window, cx| Tooltip::new("화면에 열려 있음").build(window, cx))
                        .child(
                            div()
                                .size(px(spacing::OPEN_DOT_SIZE))
                                .rounded_full()
                                .bg(indicator),
                        ),
                )
            })
            .child(
                caption()
                    .flex_shrink_0()
                    .text_color(hub.muted_text)
                    .child(format_relative_time(note.updated_at, now)),
            )
    }

    /// 메모 요약과 창 상태를 목록 카드로 표시합니다.
    pub(super) fn card(
        note: &Note,
        opened: bool,
        pinned: bool,
        now: OffsetDateTime,
        hub: &HubSurface,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement + use<> {
        let sticky = sticky_theme(note.color);
        let id = note.id;
        let stats = note.checklist_stats();
        let preview = note.preview();
        let content = div()
            .id("note-content")
            .flex_1()
            .min_w_0()
            .px_3()
            .py_2p5()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.open_sticky_window(id, cx));
            }))
            .child(Self::card_heading(note, opened, pinned, now, &sticky, hub))
            .when(!preview.is_empty(), |card| {
                card.child(preview_text(hub).mt_1().truncate().child(preview))
            })
            .when(stats.total > 0, |card| {
                card.child(
                    div().mt_1p5().flex().child(
                        caption()
                            .id(SharedString::from(format!("checklist-{}", note.id)))
                            .tooltip(move |window, cx| {
                                Tooltip::new(format!(
                                    "체크리스트 {}/{} 완료",
                                    stats.completed, stats.total
                                ))
                                .build(window, cx)
                            })
                            .flex()
                            .items_center()
                            .gap_1()
                            .bg(hub.badge_bg)
                            .text_color(hub.badge_text)
                            .rounded(px(radius::CONTROL))
                            .px_1p5()
                            .py_0p5()
                            .child(Icon::new(IconName::Check).xsmall())
                            .child(format!("{}/{}", stats.completed, stats.total)),
                    ),
                )
            });
        let delete = Button::new(SharedString::from(format!("delete-{id}")))
            .small()
            .custom(hub_danger_button(hub, cx))
            .rounded(px(radius::CONTROL))
            .icon(IconName::Trash)
            .tooltip("삭제")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.soft_delete_note(id, cx));
            }));
        div()
            .id(*note.id.as_uuid())
            .mb_2()
            .rounded(px(radius::CARD))
            .overflow_hidden()
            .border_1()
            .border_color(hub.card_border)
            .bg(hub.card)
            .hover(move |s| s.bg(hub.card_hover).border_color(hub.card_hover_border))
            .child(
                div()
                    .h(px(spacing::HUB_CARD_BAR_HEIGHT))
                    .w_full()
                    .bg(sticky.swatch),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .child(content)
                    .child(div().pt_2p5().pr_2p5().child(delete)),
            )
    }
}
