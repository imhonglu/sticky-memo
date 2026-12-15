//! 열린 창의 핸들과 생성 예약을 추적해 중복 창을 방지합니다.

use std::collections::{HashMap, HashSet};
use std::ops::DerefMut;

use gpui_kit::{AnyWindowHandle, App, Entity, WeakEntity, WindowId};

use sticky_memo_domain::NoteId;

use super::pin::EffectivePinState;
use crate::sticky_view::StickyNoteView;

/// 중복 생성 여부를 확인할 창을 식별합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum WindowTarget {
    Hub,
    Sticky(NoteId),
}

#[derive(Debug)]
struct StickyWindow {
    handle: AnyWindowHandle,
    view: WeakEntity<StickyNoteView>,
    effective_pinned: EffectivePinState,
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
    pub(super) fn begin_open(
        &mut self,
        target: WindowTarget,
        cx: &mut impl DerefMut<Target = App>,
    ) -> bool {
        let handle = match target {
            WindowTarget::Hub => self.hub_window,
            WindowTarget::Sticky(id) => self.open_sticky_windows.get(&id).map(|entry| entry.handle),
        };
        if let Some(handle) = handle
            && handle
                .update::<App, _>(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return false;
        }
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
                effective_pinned: EffectivePinState::Verified(false),
            },
        );
    }

    /// 열린 메모 창 수를 반환합니다.
    pub(super) fn sticky_count(&self) -> usize {
        self.open_sticky_windows.len()
    }

    /// 새 창의 배치에 반영할 열린 메모 창과 생성 중인 메모 창의 수를 반환합니다.
    pub(super) fn sticky_count_including_opening(&self) -> usize {
        self.sticky_count()
            + self
                .opening
                .iter()
                .filter(|target| matches!(target, WindowTarget::Sticky(_)))
                .count()
    }

    /// 메모 창이 열려 있는지 확인합니다.
    pub(super) fn is_open(&self, id: NoteId) -> bool {
        self.open_sticky_windows.contains_key(&id)
    }

    /// 열린 창의 고정 상태와 검증 여부를 반환합니다.
    pub(super) fn effective_pin_state(&self, id: NoteId) -> Option<EffectivePinState> {
        self.open_sticky_windows
            .get(&id)
            .map(|entry| entry.effective_pinned)
    }

    /// 스티키 창과 허브 창에 표시할 고정 상태를 반환합니다.
    pub(super) fn effective_pinned(&self, id: NoteId) -> Option<bool> {
        self.effective_pin_state(id).map(EffectivePinState::display)
    }

    /// 롤백 결과까지 반영한 고정 상태와 검증 여부를 기록합니다.
    pub(super) fn set_effective_pin_state(&mut self, id: NoteId, state: EffectivePinState) {
        if let Some(entry) = self.open_sticky_windows.get_mut(&id) {
            entry.effective_pinned = state;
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

#[cfg(test)]
mod tests {
    use std::cell::LazyCell;

    use gpui_kit::WindowHandle;

    use super::*;
    use crate::hub_view::NoteHubView;

    #[test]
    fn reservations_reject_duplicates_until_registration_or_cancellation() {
        let mut cx = LazyCell::new(|| -> App {
            panic!("열린 창이 없으면 앱에 접근하지 않습니다.")
        });
        let mut windows = WindowRegistry::default();
        let sticky = WindowTarget::Sticky(NoteId::new());
        for target in [
            WindowTarget::Hub,
            sticky,
            WindowTarget::Sticky(NoteId::new()),
        ] {
            assert!(windows.begin_open(target, &mut cx));
            assert!(!windows.begin_open(target, &mut cx));
        }
        assert_eq!(windows.sticky_count_including_opening(), 2);

        let hub = WindowHandle::<NoteHubView>::new(WindowId::from(1)).into();
        windows.register_hub(hub);
        assert_eq!(windows.take_hub(), Some(hub));
        assert!(windows.begin_open(WindowTarget::Hub, &mut cx));

        windows.cancel_open(sticky);
        assert_eq!(windows.sticky_count_including_opening(), 1);
        assert!(windows.begin_open(sticky, &mut cx));
        assert!(!windows.begin_open(WindowTarget::Hub, &mut cx));
    }
}
