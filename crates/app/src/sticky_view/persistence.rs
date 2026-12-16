//! 스티키 창의 본문·좌표 자동 저장과 창 닫기, 색상·고정 변경을 처리합니다.

use std::time::Duration;

use gpui_kit::{App, Context, EntityId, Window};

use sticky_memo_domain::{MIN_STICKY_HEIGHT, MIN_STICKY_WIDTH, StickyColor, WindowBounds};

use super::{
    StickyNoteView,
    save::{PendingEdit, SaveScope},
    status::ActionError,
};

/// 최소화 등으로 표시되지 않는 창은 마지막 유효 좌표를 유지합니다.
fn current_bounds(window: &Window) -> Option<WindowBounds> {
    window
        .is_visible()
        .then(|| window.window_bounds())
        .and_then(bounds_for_save)
}

fn bounds_for_save(state: gpui_kit::WindowBounds) -> Option<WindowBounds> {
    // 최대화와 전체 화면에서도 GPUI가 보관한 일반 창의 복원 좌표를 사용합니다.
    let bounds = state.get_bounds();
    let x = f32::from(bounds.origin.x);
    let y = f32::from(bounds.origin.y);
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if ![x, y, width, height].into_iter().all(f32::is_finite)
        || width < MIN_STICKY_WIDTH
        || height < MIN_STICKY_HEIGHT
    {
        return None;
    }
    Some(WindowBounds {
        x: Some(x),
        y: Some(y),
        width,
        height,
    })
}

impl StickyNoteView {
    /// 앱 종료 시에도 저장소 관찰자에게 알릴 수 있도록 엔티티 ID를 반환합니다.
    pub(crate) fn store_id(&self) -> EntityId {
        self.store.entity_id()
    }

    /// 창을 열 때 저장하지 못한 열림 상태와 보정 좌표를 재시도 대상으로 등록합니다.
    pub(crate) fn open_save_failed(&mut self, bounds: WindowBounds, cx: &mut Context<'_, Self>) {
        self.save_state.mark_open_save_failed(bounds);
        cx.notify();
    }

    /// 새 편집으로 닫기 재시도를 취소하고 본문 저장 타이머를 다시 시작합니다.
    pub(super) fn schedule_body_save(&mut self, cx: &mut Context<'_, Self>) {
        self.save_state.mark_body_dirty();
        // 자동 저장 전에 삭제를 눌러도 현재 본문에 맞게 확인 여부를 갱신합니다.
        cx.notify();
        self.body_task = Some(cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = view.update(cx, |this, cx| this.flush(SaveScope::Body, cx));
        }));
    }

    /// 창이 표시되고 좌표가 유효할 때만 저장 타이머를 다시 시작합니다.
    pub(super) fn schedule_bounds_save(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(bounds) = current_bounds(window) {
            self.save_state.set_bounds(bounds);
            self.bounds_task = Some(cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let _ = view.update(cx, |this, cx| this.flush(SaveScope::Bounds, cx));
            }));
        }
    }

    fn pending_edit(&self, scope: SaveScope, cx: &App) -> Option<PendingEdit> {
        self.save_state
            .pending(scope, || self.editor.read(cx).text().to_string())
    }

    /// 두 타이머를 취소하고 아직 저장하지 않은 변경만 반환합니다.
    pub(crate) fn prepare_flush(&mut self, cx: &App) -> Option<PendingEdit> {
        self.body_task = None;
        self.bounds_task = None;
        self.pending_edit(SaveScope::All, cx)
    }

    /// 동기 저장의 결과를 해당 변경에만 반영하고 오류 표시를 갱신합니다.
    pub(crate) fn complete_save(
        &mut self,
        pending: &PendingEdit,
        saved: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.save_state.complete(pending, saved);
        cx.notify();
    }

    /// 지정한 범위에 남은 변경을 동기 저장합니다.
    pub(super) fn flush(&mut self, scope: SaveScope, cx: &mut Context<'_, Self>) -> bool {
        let pending = match scope {
            SaveScope::All => self.prepare_flush(cx),
            SaveScope::Body | SaveScope::Bounds => self.pending_edit(scope, cx),
        };
        let Some(mut pending) = pending else {
            return true;
        };
        self.save_pending(&mut pending, cx)
    }

    fn save_pending(&mut self, pending: &mut PendingEdit, cx: &mut Context<'_, Self>) -> bool {
        let saved = self.store.update(cx, |store, cx| {
            let saved = store.save_editor(self.note_id, pending);
            cx.notify();
            saved
        });
        self.complete_save(pending, saved, cx);
        saved
    }

    /// 빈 메모는 영구 삭제하고 내용이 있으면 본문과 마지막 좌표, 닫힘 상태를 저장합니다.
    pub(super) fn close(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> bool {
        self.body_task = None;
        self.bounds_task = None;
        let bounds = current_bounds(window).or(self.save_state.pending_bounds());
        let closed = if self.editor.read(cx).value().trim().is_empty() {
            self.store.update(cx, |store, cx| {
                store.purge_empty_sticky_window(self.note_id, cx)
            })
        } else {
            self.flush(SaveScope::Body, cx)
                && self.store.update(cx, |store, cx| {
                    store.close_sticky_window(self.note_id, bounds, cx)
                })
        };
        if !closed {
            self.save_state.mark_close_failed(bounds);
            cx.notify();
        }
        closed
    }

    /// 닫기에 실패한 경우에는 창 닫기까지 다시 시도합니다.
    pub(super) fn retry_save(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.save_state.close_failed() {
            if self.close(window, cx) {
                window.remove_window();
            }
        } else {
            self.flush(SaveScope::All, cx);
        }
    }

    /// 창을 복원하거나 고정 상태를 변경하지 못하면 같은 설정으로 재시도할 수 있게 합니다.
    pub(crate) fn pin_failed(
        &mut self,
        enabled: bool,
        message: &'static str,
        cx: &mut Context<'_, Self>,
    ) {
        self.action_error = Some(ActionError::Pin { enabled, message });
        cx.notify();
    }

    /// 고정 상태 변경에 실패하면 요청한 값을 재시도 대상으로 남깁니다.
    pub(super) fn set_pin(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let result = self.store.update(cx, |store, cx| {
            store.set_always_on_top(self.note_id, enabled, window, cx)
        });
        if let Err(message) = result {
            self.pin_failed(enabled, message, cx);
        } else if matches!(self.action_error, Some(ActionError::Pin { .. })) {
            self.action_error = None;
            cx.notify();
        }
    }

    /// 현재 창에 적용된 고정 상태를 반전합니다.
    pub(super) fn toggle_pin(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let store = self.store.read(cx);
        if let Some(note) = store.note(self.note_id) {
            self.set_pin(!store.effective_pinned(note), window, cx);
        }
    }

    /// 메모 색상을 저장하고 색상 선택기를 닫아도 되는지 반환합니다.
    pub(super) fn set_color(&mut self, color: StickyColor, cx: &mut Context<'_, Self>) -> bool {
        let saved = self
            .store
            .update(cx, |store, cx| store.update_color(self.note_id, color, cx));
        if !saved {
            self.action_error = Some(ActionError::Color(color));
        } else if matches!(self.action_error, Some(ActionError::Color(_))) {
            self.action_error = None;
        }
        cx.notify();
        saved
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, WindowBounds as GpuiBounds, point, px, size};

    use sticky_memo_domain::WindowBounds;

    use super::bounds_for_save;

    #[test]
    fn saved_bounds_use_normal_geometry_for_every_window_state() {
        let normal = Bounds::new(point(px(-840.0), px(40.0)), size(px(320.0), px(380.0)));
        for state in [
            GpuiBounds::Windowed(normal),
            GpuiBounds::Maximized(normal),
            GpuiBounds::Fullscreen(normal),
        ] {
            assert_eq!(
                bounds_for_save(state),
                Some(WindowBounds {
                    x: Some(-840.0),
                    y: Some(40.0),
                    width: 320.0,
                    height: 380.0,
                })
            );
        }
    }

    #[test]
    fn invalid_bounds_cannot_replace_saved_geometry() {
        for (x, width, height) in [
            (0.0, 0.0, 0.0),
            (0.0, 320.0, 10.0),
            (0.0, f32::INFINITY, 360.0),
            (f32::NAN, 320.0, 360.0),
        ] {
            let bounds = Bounds::new(point(px(x), px(20.0)), size(px(width), px(height)));
            assert_eq!(bounds_for_save(GpuiBounds::Windowed(bounds)), None);
        }
    }
}
