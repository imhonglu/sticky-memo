//! 메모 목록의 빈 상태와 오류·삭제 배너를 표시하고 복구 동작을 제공합니다.

use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
};
use gpui_kit::{Div, Hsla, div, prelude::*, px};

use super::{NoteHubView, text_box};
use crate::{
    app_state::AppStore,
    theme::{HubSurface, layout, radius, space, typography},
};

/// 표시할 메모가 없는 이유를 구분합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EmptyState {
    /// 메모 목록을 불러오지 못한 상태를 나타냅니다.
    LoadFailed,
    /// 첫 메모를 만들기 전의 상태를 나타냅니다.
    NoNotes,
    /// 검색·필터 조건에 맞는 메모가 없는 상태를 나타냅니다.
    NoMatches,
}

impl EmptyState {
    /// 표시할 메모가 없으면 목록 오류를 우선해 안내를 선택합니다.
    pub(super) fn for_list(
        visible: usize,
        total: usize,
        filtered: bool,
        load_failed: bool,
    ) -> Option<Self> {
        if visible > 0 {
            None
        } else if load_failed {
            Some(Self::LoadFailed)
        } else if total == 0 && !filtered {
            Some(Self::NoNotes)
        } else {
            Some(Self::NoMatches)
        }
    }
}

/// 빈 상태에서 이미 안내한 목록 오류만 배너에서 제외합니다.
pub(super) fn banner_error(
    empty: Option<EmptyState>,
    error: Option<&str>,
    is_catalog_load: bool,
) -> Option<&str> {
    error.filter(|_| empty != Some(EmptyState::LoadFailed) || !is_catalog_load)
}

fn banner_frame(bg: Hsla, border: Hsla) -> Div {
    div()
        .rounded(px(radius::SURFACE))
        .border_1()
        .border_color(border)
        .bg(bg)
        .px(px(layout::BANNER_X))
        .py(px(layout::BANNER_Y))
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(space::XS))
}

impl NoteHubView {
    fn reload_button(id: &'static str, cx: &Context<'_, Self>) -> Button {
        Button::new(id)
            .rounded(px(radius::CONTROL))
            .label("다시 불러오기")
            .on_click(cx.listener(|this, _, _, cx| {
                this.store.update(cx, AppStore::reload_notes);
            }))
    }

    /// 오류 배너에 닫기 버튼과 필요한 경우 다시 불러오기 버튼을 표시합니다.
    pub(super) fn error_banner(
        hub: &HubSurface,
        error: &'static str,
        load_failed: bool,
        cx: &Context<'_, Self>,
    ) -> Div {
        banner_frame(hub.danger_bg, hub.danger_border)
            .child(
                text_box(typography::CAPTION, hub.danger)
                    .flex_1()
                    .min_w_0()
                    .child(error),
            )
            .when(load_failed, |banner| {
                banner.child(
                    Self::reload_button("reload-notes", cx)
                        .xsmall()
                        .ghost()
                        .text_color(hub.danger),
                )
            })
            .child(
                Button::new("dismiss-error")
                    .xsmall()
                    .ghost()
                    .rounded(px(radius::CONTROL))
                    .label("닫기")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.update(cx, AppStore::clear_error);
                    })),
            )
    }

    /// 마지막 메모 삭제를 실행 취소하거나 안내를 닫을 수 있도록 합니다.
    pub(super) fn undo_delete_banner(hub: &HubSurface, cx: &Context<'_, Self>) -> Div {
        banner_frame(hub.card, hub.card_border)
            .child(
                text_box(typography::CAPTION, hub.text)
                    .flex_1()
                    .min_w_0()
                    .child("메모를 삭제했습니다."),
            )
            .child(
                Button::new("undo-delete")
                    .xsmall()
                    .ghost()
                    .rounded(px(radius::CONTROL))
                    .label("실행 취소")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.update(cx, AppStore::restore_last_deleted);
                    })),
            )
            .child(
                Button::new("dismiss-delete")
                    .xsmall()
                    .ghost()
                    .rounded(px(radius::CONTROL))
                    .label("닫기")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.update(cx, AppStore::dismiss_deleted);
                    })),
            )
    }

    /// 빈 상태의 원인에 따라 안내 문구와 실행 버튼을 표시합니다.
    pub(super) fn empty_state(state: EmptyState, hub: &HubSurface, cx: &Context<'_, Self>) -> Div {
        let (title, description, color, button) = match state {
            EmptyState::LoadFailed => (
                "메모 목록을 불러오지 못했습니다",
                "잠시 후 다시 시도해 주세요.",
                hub.danger,
                Self::reload_button("reload-empty-notes", cx)
                    .small()
                    .secondary(),
            ),
            EmptyState::NoNotes => (
                "아직 메모가 없습니다",
                "새 메모를 만들어 화면에 붙여 두세요.",
                hub.muted_text,
                Self::new_button("first-note", cx).label("새 메모"),
            ),
            EmptyState::NoMatches => (
                "일치하는 메모가 없습니다",
                "검색어나 필터를 바꾸거나 초기화해 보세요.",
                hub.muted_text,
                Button::new("reset-filters")
                    .small()
                    .secondary()
                    .rounded(px(radius::CONTROL))
                    .label("필터 초기화")
                    .on_click(cx.listener(|this, _, window, cx| this.reset_filters(window, cx))),
            ),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::MD))
            .text_center()
            .child(text_box(typography::TITLE, hub.text).child(title))
            .child(text_box(typography::CAPTION, color).child(description))
            .child(button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::CATALOG_LOAD_ERROR;

    #[test]
    fn only_an_unfiltered_empty_catalog_prompts_for_a_first_note() {
        assert_eq!(
            EmptyState::for_list(0, 0, false, false),
            Some(EmptyState::NoNotes)
        );
        for total in [0, 3] {
            assert_eq!(
                EmptyState::for_list(0, total, true, false),
                Some(EmptyState::NoMatches)
            );
        }
        assert_eq!(EmptyState::for_list(1, 3, true, false), None);
    }

    #[test]
    fn empty_load_failure_only_replaces_the_catalog_error_banner() {
        let empty = EmptyState::for_list(0, 0, true, true);
        assert_eq!(empty, Some(EmptyState::LoadFailed));
        let catalog = Some(CATALOG_LOAD_ERROR);
        let other = Some("작업을 완료하지 못했습니다.");
        assert_eq!(banner_error(empty, catalog, true), None);
        assert_eq!(banner_error(empty, other, true), None);
        assert_eq!(banner_error(empty, catalog, false), catalog);
        assert_eq!(banner_error(empty, other, false), other);
        assert_eq!(banner_error(empty, None, false), None);

        let populated = EmptyState::for_list(1, 1, false, true);
        assert_eq!(populated, None);
        for state in [
            Some(EmptyState::NoNotes),
            Some(EmptyState::NoMatches),
            populated,
        ] {
            assert_eq!(banner_error(state, catalog, true), catalog);
            assert_eq!(banner_error(state, other, false), other);
            assert_eq!(banner_error(state, None, false), None);
        }
    }
}
