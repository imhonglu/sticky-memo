//! 허브와 메모 창의 생성, 등록, 배치를 관리합니다.

use std::collections::{HashMap, HashSet};

use gpui_kit::{
    AnyWindowHandle, App, Bounds, DisplayId, Entity, WeakEntity, WindowId, WindowOptions,
    component::TitleBar, point, px, size,
};

use sticky_memo_domain::{
    MIN_STICKY_HEIGHT, MIN_STICKY_WIDTH, MonitorRect, Note, NoteId, WindowBounds,
    clamp_bounds_to_monitors, target_monitor_index,
};
use sticky_memo_platform::active_monitors;

use crate::sticky_view::StickyNoteView;

/// 중복 생성 여부를 확인할 창을 식별합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum WindowTarget {
    Hub,
    Sticky(NoteId),
}

/// 열림 상태 복원과 전체 메모 열기를 구분합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OpenMode {
    RestoreOpen,
    All,
}

impl OpenMode {
    /// 전체 목록의 역순으로 열 대상 메모를 선택합니다.
    pub(super) fn ids_to_open(self, notes: &[Note]) -> Vec<NoteId> {
        notes
            .iter()
            .rev()
            .filter(|note| self == Self::All || note.is_open)
            .map(|note| note.id)
            .collect()
    }
}

#[derive(Debug)]
struct StickyWindow {
    handle: AnyWindowHandle,
    view: WeakEntity<StickyNoteView>,
    effective_pinned: bool,
}

/// 열린 창과 비동기 생성 중인 창을 함께 추적합니다.
#[derive(Debug, Default)]
pub(super) struct WindowRegistry {
    hub_window: Option<AnyWindowHandle>,
    open_sticky_windows: HashMap<NoteId, StickyWindow>,
    opening: HashSet<WindowTarget>,
}

impl WindowRegistry {
    /// 이미 열린 창을 활성화하고 새 창이 필요할 때만 생성을 예약합니다.
    pub(super) fn begin_open(&mut self, target: WindowTarget, cx: &mut App) -> bool {
        let handle = match target {
            WindowTarget::Hub => self.hub_window,
            WindowTarget::Sticky(id) => self.open_sticky_windows.get(&id).map(|entry| entry.handle),
        };
        if let Some(handle) = handle
            && handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return false;
        }
        self.reserve(target)
    }

    fn reserve(&mut self, target: WindowTarget) -> bool {
        self.opening.insert(target)
    }

    /// 창 생성이 취소되거나 실패한 경우 재시도를 허용합니다.
    pub(super) fn cancel_open(&mut self, target: WindowTarget) {
        self.opening.remove(&target);
    }

    /// 생성한 허브 창을 등록합니다.
    pub(super) fn register_hub(&mut self, handle: AnyWindowHandle) {
        self.opening.remove(&WindowTarget::Hub);
        self.hub_window = Some(handle);
    }

    /// 허브를 닫기 위해 등록된 핸들을 가져옵니다.
    pub(super) fn take_hub(&mut self) -> Option<AnyWindowHandle> {
        self.hub_window.take()
    }

    /// 고정을 복원하기 전의 새 메모 창을 등록합니다.
    pub(super) fn register_sticky(
        &mut self,
        id: NoteId,
        handle: AnyWindowHandle,
        view: WeakEntity<StickyNoteView>,
    ) {
        self.opening.remove(&WindowTarget::Sticky(id));
        self.open_sticky_windows.insert(
            id,
            StickyWindow {
                handle,
                view,
                effective_pinned: false,
            },
        );
    }

    /// 열린 메모 창 수를 반환합니다.
    pub(super) fn sticky_count(&self) -> usize {
        self.open_sticky_windows.len()
    }

    /// 생성 중인 메모 창까지 포함해 새 창의 시작 좌표를 계산합니다.
    pub(super) fn next_position(&self) -> f32 {
        let count = self.sticky_count()
            + self
                .opening
                .iter()
                .filter(|target| matches!(target, WindowTarget::Sticky(_)))
                .count();
        100.0 + 24.0 * f32::from(u8::try_from(count % 10).unwrap_or_default())
    }

    /// 메모 창이 열려 있는지 확인합니다.
    pub(super) fn is_open(&self, id: NoteId) -> bool {
        self.open_sticky_windows.contains_key(&id)
    }

    /// 열린 창에 마지막으로 적용한 고정 상태를 반환합니다.
    pub(super) fn effective_pinned(&self, id: NoteId) -> Option<bool> {
        self.open_sticky_windows
            .get(&id)
            .map(|entry| entry.effective_pinned)
    }

    /// 롤백 결과까지 반영한 실제 고정 상태를 기록합니다.
    pub(super) fn set_effective_pinned(&mut self, id: NoteId, pinned: bool) {
        if let Some(entry) = self.open_sticky_windows.get_mut(&id) {
            entry.effective_pinned = pinned;
        }
    }

    /// 살아 있는 편집기를 반환하고 사라진 창의 등록을 해제합니다.
    pub(super) fn editor(&mut self, id: NoteId) -> Option<Entity<StickyNoteView>> {
        let view = self.open_sticky_windows.get(&id)?.view.upgrade();
        if view.is_none() {
            self.remove_sticky(id);
        }
        view
    }

    /// 편집기 일괄 저장 중 등록이 바뀔 수 있으므로 핸들 목록을 복사합니다.
    pub(super) fn sticky_handles(&self) -> Vec<(NoteId, AnyWindowHandle)> {
        self.open_sticky_windows
            .iter()
            .map(|(&id, entry)| (id, entry.handle))
            .collect()
    }

    /// 메모 창의 등록을 해제하고 핸들을 반환합니다.
    pub(super) fn remove_sticky(&mut self, id: NoteId) -> Option<AnyWindowHandle> {
        self.open_sticky_windows
            .remove(&id)
            .map(|entry| entry.handle)
    }

    /// 제거된 창의 핸들만 정리합니다.
    pub(super) fn forget(&mut self, window: WindowId) {
        if self
            .hub_window
            .is_some_and(|handle| handle.window_id() == window)
        {
            self.hub_window = None;
        }
        self.open_sticky_windows
            .retain(|_, entry| entry.handle.window_id() != window);
    }
}

/// 논리 좌표로 복원 위치를 보정하고 창 중심이 놓일 디스플레이를 선택합니다.
fn placement_for_open(
    bounds: WindowBounds,
    displays: &[(DisplayId, MonitorRect)],
) -> (WindowBounds, Option<DisplayId>) {
    if displays.is_empty() {
        return (clamp_bounds_to_monitors(bounds, &active_monitors()), None);
    }
    let monitors = displays.iter().map(|(_, rect)| *rect).collect::<Vec<_>>();
    let bounds = clamp_bounds_to_monitors(bounds, &monitors);
    let display = target_monitor_index(&bounds, &monitors).map(|index| displays[index].0);
    (bounds, display)
}

/// 현재 디스플레이에 맞게 메모 창 옵션과 저장할 위치를 구성합니다.
pub(super) fn sticky_options(bounds: WindowBounds, cx: &App) -> (WindowOptions, WindowBounds) {
    let displays = cx
        .displays()
        .into_iter()
        .map(|display| {
            let area = display.visible_bounds();
            (
                display.id(),
                MonitorRect {
                    x: area.origin.x.into(),
                    y: area.origin.y.into(),
                    width: area.size.width.into(),
                    height: area.size.height.into(),
                },
            )
        })
        .collect::<Vec<_>>();
    let (bounds, display_id) = placement_for_open(bounds, &displays);
    let options = WindowOptions {
        display_id,
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(Bounds::new(
            point(
                px(bounds.x.unwrap_or_default()),
                px(bounds.y.unwrap_or_default()),
            ),
            size(px(bounds.width), px(bounds.height)),
        ))),
        window_min_size: Some(size(px(MIN_STICKY_WIDTH), px(MIN_STICKY_HEIGHT))),
        ..TitleBar::window_options()
    };
    (options, bounds)
}

/// 허브 창의 초기 위치와 최소 크기를 지정합니다.
pub(super) fn hub_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::centered(
            None,
            size(px(380.0), px(580.0)),
            cx,
        )),
        window_min_size: Some(size(px(320.0), px(400.0))),
        ..TitleBar::window_options()
    }
}

#[cfg(test)]
mod tests {
    use time::OffsetDateTime;

    use sticky_memo_domain::StickyColor;

    use super::*;

    #[test]
    fn reservations_reject_duplicate_windows_until_cancelled() {
        let mut windows = WindowRegistry::default();
        let sticky = WindowTarget::Sticky(NoteId::new());
        assert!(windows.reserve(WindowTarget::Hub));
        assert!(!windows.reserve(WindowTarget::Hub));
        assert_eq!(windows.next_position(), 100.0);
        assert!(windows.reserve(sticky));
        assert!(!windows.reserve(sticky));
        assert!(windows.reserve(WindowTarget::Sticky(NoteId::new())));
        assert_eq!(windows.next_position(), 148.0);
        windows.cancel_open(sticky);
        assert!(windows.reserve(sticky));
        assert!(!windows.reserve(WindowTarget::Hub));
    }

    #[test]
    fn restore_skips_closed_notes_and_opens_oldest_first() {
        let open = Note::new("열림", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        let mut closed = Note::new("닫힘", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        closed.is_open = false;
        let notes = [closed, open];
        assert_eq!(OpenMode::RestoreOpen.ids_to_open(&notes), [notes[1].id]);
        assert_eq!(
            OpenMode::All.ids_to_open(&notes),
            [notes[1].id, notes[0].id]
        );
    }

    #[test]
    fn restored_center_selects_the_logical_display_after_clamping() {
        let primary = MonitorRect {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let left = MonitorRect {
            x: -1280.0,
            y: 0.0,
            width: 1280.0,
            height: 720.0,
        };
        let displays = [(DisplayId::new(1), primary), (DisplayId::new(2), left)];
        let mut bounds = WindowBounds {
            x: Some(-400.0),
            y: Some(30.0),
            ..WindowBounds::default()
        };
        assert_eq!(
            placement_for_open(bounds, &displays),
            (bounds, Some(displays[1].0))
        );
        bounds.x = Some(-80.0);
        assert_eq!(
            placement_for_open(bounds, &displays),
            (bounds, Some(displays[0].0))
        );
        bounds.x = Some(-3000.0);
        let (clamped, display) = placement_for_open(bounds, &displays);
        assert_eq!(clamped.x, Some(0.0));
        assert_eq!(display, Some(displays[0].0));
    }
}
