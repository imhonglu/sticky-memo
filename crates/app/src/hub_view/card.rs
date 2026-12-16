//! 허브 창의 메모 카드에 요약과 체크리스트 진행률, 삭제 버튼을 표시합니다.

use gpui_kit::component::{
    Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    tooltip::Tooltip,
};
use gpui_kit::{Div, SharedString, assets::IconName, div, prelude::*, px};
use time::OffsetDateTime;

use sticky_memo_domain::{CustomColorPreset, Note};

use super::{NoteHubView, badge_pill, text_box};
use crate::{
    relative_time::format_relative_time,
    theme::{
        self, HubSurface, hub_danger_button, layout, open_indicator_on_hub, radius, space,
        typography,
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
            .h(px(layout::HUB_CARD_HEADER_HEIGHT))
            .items_center()
            .gap(px(space::SM))
            .child(
                text_box(typography::TITLE, hub.text)
                    .min_w_0()
                    .truncate()
                    .child(note.title()),
            )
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
                        .p(px(space::XS))
                        .flex_shrink_0()
                        .tooltip(|window, cx| Tooltip::new("화면에 열려 있음").build(window, cx))
                        .child(
                            div()
                                .size(px(layout::OPEN_DOT_SIZE))
                                .rounded_full()
                                .bg(indicator),
                        ),
                )
            })
            .child(
                text_box(typography::CAPTION, hub.muted_text)
                    .flex_shrink_0()
                    .child(format_relative_time(note.updated_at, now)),
            )
    }

    /// 메모 요약과 창 상태를 목록 카드로 표시합니다.
    #[expect(
        clippy::too_many_arguments,
        reason = "카드에 필요한 표시 값만 전달해 AppStore에 직접 의존하지 않습니다."
    )]
    pub(super) fn card(
        note: &Note,
        opened: bool,
        pinned: bool,
        now: OffsetDateTime,
        body_font_family: Option<&str>,
        color_presets: &[CustomColorPreset],
        hub: &HubSurface,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement + use<> {
        let sticky = theme::resolve_sticky_theme(note.color, color_presets);
        let id = note.id;
        let stats = note.checklist_stats();
        let preview = note.preview();
        let content = div()
            .id("note-content")
            .flex_1()
            .min_w_0()
            .px(px(layout::HUB_CARD_X))
            .py(px(layout::HUB_CARD_Y))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.open_sticky_window(id, cx));
            }))
            .child(Self::card_heading(note, opened, pinned, now, &sticky, hub))
            .when(!preview.is_empty(), |card| {
                card.child(
                    text_box(typography::BODY_SM, hub.secondary_text)
                        .when_some(body_font_family, |el, family| {
                            el.font_family(family.to_owned())
                        })
                        .mt(px(space::XS))
                        .truncate()
                        .child(preview),
                )
            })
            .when(stats.total > 0, |card| {
                card.child(
                    div().mt(px(space::SM)).flex().child(
                        badge_pill(hub)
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
                            .gap(px(space::XS))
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
            .flex_shrink_0()
            .rounded(px(radius::CARD))
            .overflow_hidden()
            .border_1()
            .border_color(hub.card_border)
            .bg(hub.card)
            .hover(move |s| s.bg(hub.card_hover).border_color(hub.card_hover_border))
            .child(
                div()
                    .h(px(layout::HUB_CARD_BAR_HEIGHT))
                    .w_full()
                    .bg(sticky.swatch),
            )
            .child(
                div().flex().items_start().child(content).child(
                    div()
                        .pt(px(layout::HUB_CARD_Y))
                        .pr(px(layout::HUB_CARD_X))
                        .child(delete),
                ),
            )
    }
}
