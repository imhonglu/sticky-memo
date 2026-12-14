//! 편집기의 저장 범위와 실패 후 재시도할 변경을 관리합니다.

use sticky_memo_domain::WindowBounds;

/// 본문과 좌표의 개별 자동 저장을 일괄 저장과 구분합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SaveScope {
    Body,
    Bounds,
    All,
}

/// 본문을 저장소로 이동한 뒤에도 완료 처리에 필요한 저장 범위를 유지합니다.
#[derive(Debug)]
pub(crate) struct PendingEdit {
    save_body: bool,
    pub(crate) body: Option<String>,
    pub(crate) bounds: Option<WindowBounds>,
    persist_open: bool,
}

/// 아직 저장할 변경과 닫기 재시도 의도를 독립적으로 추적합니다.
#[derive(Debug, Default, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "본문 변경, 열림 미저장, 일반 저장 실패, 닫기 실패는 동시에 발생할 수 있습니다."
)]
pub(super) struct EditorSaveState {
    body_dirty: bool,
    pending_bounds: Option<WindowBounds>,
    open_unsaved: bool,
    save_failed: bool,
    close_failed: bool,
}

impl EditorSaveState {
    /// 새 본문 편집은 이전 닫기 요청을 취소합니다.
    pub(super) fn mark_body_dirty(&mut self) {
        self.body_dirty = true;
        self.close_failed = false;
    }

    /// 마지막으로 확인한 유효 좌표를 저장 대상으로 교체합니다.
    pub(super) fn set_bounds(&mut self, bounds: WindowBounds) {
        self.pending_bounds = Some(bounds);
    }

    /// 닫을 때 현재 좌표를 읽지 못하면 사용할 좌표를 반환합니다.
    pub(super) fn pending_bounds(&self) -> Option<WindowBounds> {
        self.pending_bounds
    }

    /// 창을 열 때 저장하지 못한 열림 상태와 보정 좌표를 함께 기록합니다.
    pub(super) fn mark_open_save_failed(&mut self, bounds: WindowBounds) {
        self.open_unsaved = true;
        self.pending_bounds = Some(bounds);
        self.save_failed = true;
    }

    /// 닫기 재시도에 필요한 마지막 좌표를 보관합니다.
    pub(super) fn mark_close_failed(&mut self, bounds: Option<WindowBounds>) {
        self.pending_bounds = bounds;
        self.close_failed = true;
    }

    /// 일반 저장 실패가 남아 있는지 확인합니다.
    pub(super) fn save_failed(&self) -> bool {
        self.save_failed
    }

    /// 재시도할 때 창 닫기까지 수행할지 확인합니다.
    pub(super) fn close_failed(&self) -> bool {
        self.close_failed
    }

    /// 요청 범위에 변경이 있을 때만 저장할 값을 준비합니다.
    pub(super) fn pending(
        &self,
        scope: SaveScope,
        read_body: impl FnOnce() -> String,
    ) -> Option<PendingEdit> {
        let save_body = scope != SaveScope::Bounds && self.body_dirty;
        let bounds = match scope {
            SaveScope::Body => None,
            SaveScope::Bounds | SaveScope::All => self.pending_bounds,
        };
        let has_changes =
            save_body || bounds.is_some() || (scope == SaveScope::All && self.open_unsaved);
        // 카탈로그는 본문이나 좌표만 저장할 때도 열림 상태를 함께 기록합니다.
        has_changes.then(|| PendingEdit {
            save_body,
            body: save_body.then(read_body),
            bounds,
            persist_open: self.open_unsaved,
        })
    }

    /// 저장에 성공한 항목만 해제하고 닫기 재시도 의도는 유지합니다.
    pub(super) fn complete(&mut self, pending: &PendingEdit, saved: bool) {
        if !saved {
            self.save_failed = true;
            return;
        }
        if pending.save_body {
            self.body_dirty = false;
        }
        if pending.bounds.is_some() {
            self.pending_bounds = None;
        }
        if pending.persist_open {
            self.open_unsaved = false;
        }
        if !self.body_dirty && self.pending_bounds.is_none() && !self.open_unsaved {
            self.save_failed = false;
        }
    }
}

/// 본문이 변경된 경우 저장에 성공해야 미리보기 전환을 허용합니다.
pub(super) fn preview_target(
    previewing: bool,
    state: &EditorSaveState,
    save: impl FnOnce(SaveScope) -> bool,
) -> Option<bool> {
    (!state.body_dirty || save(SaveScope::Body)).then_some(!previewing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_autosave_preserves_close_retry() {
        let mut state = EditorSaveState::default();
        state.mark_close_failed(Some(WindowBounds::default()));
        state.set_bounds(WindowBounds {
            x: Some(80.0),
            ..WindowBounds::default()
        });
        let pending = state.pending(SaveScope::Bounds, String::new).unwrap();
        state.complete(&pending, true);
        assert!(state.close_failed());
        assert!(!state.save_failed());
        assert_eq!(state.pending_bounds(), None);
    }

    #[test]
    fn new_body_edit_cancels_close_retry() {
        let mut state = EditorSaveState::default();
        state.mark_close_failed(None);
        state.mark_body_dirty();
        assert!(!state.close_failed());
        assert!(state.body_dirty);
    }

    #[test]
    fn bounds_success_preserves_failed_body() {
        let mut state = EditorSaveState::default();
        state.mark_body_dirty();
        let body = state.pending(SaveScope::Body, String::new).unwrap();
        state.complete(&body, false);
        state.set_bounds(WindowBounds::default());
        let bounds = state.pending(SaveScope::Bounds, String::new).unwrap();
        assert_eq!(bounds.body, None);
        state.complete(&bounds, true);
        assert!(state.body_dirty);
        assert!(state.save_failed());
    }

    #[test]
    fn body_success_preserves_failed_bounds() {
        let mut state = EditorSaveState::default();
        state.set_bounds(WindowBounds::default());
        let bounds = state.pending(SaveScope::Bounds, String::new).unwrap();
        state.complete(&bounds, false);
        state.mark_body_dirty();
        let mut body = state.pending(SaveScope::Body, || "수정".into()).unwrap();
        assert_eq!(body.bounds, None);
        assert_eq!(body.body.take().as_deref(), Some("수정"));
        state.complete(&body, true);
        assert!(!state.body_dirty);
        assert_eq!(state.pending_bounds(), bounds.bounds);
        assert!(state.save_failed());
    }

    #[test]
    fn retry_persists_open_state_and_corrected_bounds() {
        let mut state = EditorSaveState::default();
        let bounds = WindowBounds::default();
        state.mark_open_save_failed(bounds);
        assert!(state.save_failed());
        let retry = state.pending(SaveScope::All, String::new).unwrap();
        assert!(retry.persist_open);
        assert_eq!(retry.bounds, Some(bounds));
        assert_eq!(retry.body, None);
        state.complete(&retry, true);
        assert!(!state.open_unsaved);
        assert!(!state.save_failed());
        assert!(state.pending(SaveScope::All, String::new).is_none());
    }

    #[test]
    fn failed_flush_retries_with_latest_body_and_bounds() {
        let mut state = EditorSaveState::default();
        state.mark_open_save_failed(WindowBounds::default());
        state.mark_body_dirty();
        let mut first = state.pending(SaveScope::All, || "처음".into()).unwrap();
        assert_eq!(first.body.take().as_deref(), Some("처음"));
        state.complete(&first, false);

        let moved = WindowBounds {
            x: Some(120.0),
            ..WindowBounds::default()
        };
        state.set_bounds(moved);
        let mut retry = state.pending(SaveScope::All, || "최신".into()).unwrap();
        assert_eq!(retry.body.take().as_deref(), Some("최신"));
        assert_eq!(retry.bounds, Some(moved));
        assert!(retry.persist_open);
        state.complete(&retry, true);
        assert!(!state.save_failed());
        assert!(state.pending(SaveScope::All, String::new).is_none());
    }

    #[test]
    fn preview_only_waits_for_dirty_body_in_either_direction() {
        for previewing in [true, false] {
            let mut state = EditorSaveState::default();
            state.mark_open_save_failed(WindowBounds::default());
            let mut saves = 0;
            let target = preview_target(previewing, &state, |_| {
                saves += 1;
                false
            });
            assert_eq!(target, Some(!previewing));
            assert_eq!(saves, 0);
            state.mark_body_dirty();
            assert_eq!(preview_target(previewing, &state, |_| false), None);
            assert_eq!(
                preview_target(previewing, &state, |scope| scope == SaveScope::Body),
                Some(!previewing)
            );
        }
    }
}
