//! 메모와 편집기 변경을 저장하고 설정과 목록을 갱신합니다.

use gpui_kit::{App, Context, Window};

use sticky_memo_domain::{NoteId, NotePatch, StickyColor};
use sticky_memo_platform::{AutoStart, set_window_always_on_top};
use sticky_memo_storage::StorageError;

use super::{
    AppStore, COLOR_SAVE_ERROR, SAVE_ERROR,
    errors::{NoteErrorAction, StoreErrorKind},
    pin::apply_pin,
};
use crate::sticky_view::PendingEdit;

impl AppStore {
    /// 전체 목록을 다시 불러오고 현재 허브 필터를 적용합니다.
    pub(crate) fn reload_notes(&mut self, cx: &mut Context<'_, Self>) {
        let result = self.catalog.reload();
        self.finish_search(result);
        cx.notify();
    }

    /// 검색 실패가 이미 완료된 저장의 성공 여부를 바꾸지 않도록 분리합니다.
    pub(super) fn refresh(&mut self) {
        let result = self.catalog.refresh();
        self.finish_search(result);
    }

    /// 성공한 작업의 오류만 해제하고 실패하면 메모와 작업별로 오류를 기록합니다.
    pub(super) fn finish_note_action(
        &mut self,
        id: NoteId,
        action: NoteErrorAction,
        result: Result<(), StorageError>,
    ) -> bool {
        let kind = StoreErrorKind::NoteAction(id, action);
        match result {
            Ok(()) => {
                self.resolve(kind);
                self.refresh();
                true
            }
            Err(error) => {
                let message = match action {
                    NoteErrorAction::Save => SAVE_ERROR,
                    NoteErrorAction::Color => COLOR_SAVE_ERROR,
                    NoteErrorAction::Delete => "메모를 삭제하지 못했습니다.",
                };
                self.set_error(kind, error, message);
                false
            }
        }
    }

    /// 창의 열림 상태와 위치를 저장하고 결과를 알립니다.
    pub(super) fn save(
        &mut self,
        id: NoteId,
        patch: &NotePatch,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let result = self.catalog.update(id, patch);
        let saved = self.finish_note_action(id, NoteErrorAction::Save, result);
        cx.notify();
        saved
    }

    /// 첫 실행 시 환영 메모를 생성해 목록에 반영합니다.
    pub(crate) fn seed_welcome_note_if_empty(&mut self, cx: &mut Context<'_, Self>) {
        match self.catalog.seed_welcome() {
            Ok(true) => {
                self.refresh();
                cx.notify();
            }
            Ok(false) => (),
            Err(error) => self.report(error, cx),
        }
    }

    /// 편집기의 변경 사항을 한 번에 저장하고 열림 상태를 유지합니다.
    pub(crate) fn save_editor(&mut self, id: NoteId, pending: &mut PendingEdit) -> bool {
        // 창 제거 직전의 이동 이벤트가 닫힘 또는 삭제 상태를 되돌리지 않도록 합니다.
        if !self.is_window_open(id) {
            return true;
        }
        let result = self
            .catalog
            .save_editor(id, pending.body.take(), pending.bounds);
        if matches!(result, Ok(false)) {
            return true;
        }
        self.finish_note_action(id, NoteErrorAction::Save, result.map(|_| ()))
    }

    /// 열린 편집기의 대기 중인 변경을 저장합니다.
    pub(super) fn flush_window(&mut self, id: NoteId, cx: &mut App) -> bool {
        let Some(view) = self.windows.editor(id) else {
            return true;
        };
        let Some(mut pending) = view.update(cx, |view, cx| view.prepare_flush(cx)) else {
            return true;
        };
        let saved = self.save_editor(id, &mut pending);
        cx.notify(view.read(cx).store_id());
        view.update(cx, |view, cx| view.complete_save(&pending, saved, cx));
        saved
    }

    /// 한 창에서 실패해도 나머지 창의 저장을 계속합니다.
    pub(crate) fn flush_all(&mut self, cx: &mut App) -> bool {
        let mut failed = None;
        for (id, handle) in self.windows.sticky_handles() {
            if !self.flush_window(id, cx) {
                failed = Some(handle);
            }
        }
        if let Some(handle) = failed {
            if let Err(error) = handle.update(cx, |_, window, _| window.activate_window()) {
                tracing::error!(%error, "저장에 실패한 메모 창을 활성화하지 못했습니다.");
            }
            return false;
        }
        true
    }

    /// 메모 색상을 저장하고 성공 여부를 반환합니다.
    pub(crate) fn update_color(
        &mut self,
        id: NoteId,
        color: StickyColor,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let result = self.catalog.update(
            id,
            &NotePatch {
                color: Some(color),
                ..Default::default()
            },
        );
        let saved = self.finish_note_action(id, NoteErrorAction::Color, result);
        cx.notify();
        saved
    }

    /// 재시도해도 같은 상태가 되도록 고정 여부를 명시적으로 적용합니다.
    ///
    /// # Errors
    /// 창 제어, 설정 저장 또는 복구에 실패하면 메모와 허브에 표시할 메시지를 반환합니다.
    pub(crate) fn set_always_on_top(
        &mut self,
        id: NoteId,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Result<bool, &'static str> {
        let result = self.change_pin(id, enabled, |value| {
            set_window_always_on_top(window, value)
                .inspect_err(|error| tracing::error!(%error, %id, value, "창 고정 적용 실패"))
                .is_ok()
        });
        cx.notify();
        result
    }

    fn change_pin(
        &mut self,
        id: NoteId,
        enabled: bool,
        apply: impl FnMut(bool) -> bool,
    ) -> Result<bool, &'static str> {
        let kind = StoreErrorKind::Pin(id);
        let Some(effective) = self.windows.effective_pinned(id) else {
            return Err(self.set_error(kind, id, "고정할 메모 창을 찾지 못했습니다."));
        };
        let Some(note) = self.note(id) else {
            return Err(self.set_error(
                kind,
                StorageError::NoteNotFound(id),
                "메모를 찾지 못했습니다.",
            ));
        };
        let saved = note.always_on_top;
        let outcome = apply_pin(saved, effective, enabled, apply, |value| {
            let patch = NotePatch {
                always_on_top: Some(value),
                ..Default::default()
            };
            self.catalog
                .update(id, &patch)
                .inspect_err(|error| tracing::error!(%error, %id, "창 고정 저장 실패"))
                .is_ok()
        });
        self.windows.set_effective_pinned(id, outcome.effective);
        if let Some(failure) = outcome.failure {
            self.show_error(kind, failure.message());
            return Err(failure.message());
        }
        self.resolve(kind);
        if saved != enabled {
            self.refresh();
        }
        Ok(outcome.effective)
    }

    /// 자동 실행 설정을 전환하고 성공하면 화면에 반영합니다.
    pub(crate) fn toggle_auto_start(&mut self, cx: &mut Context<'_, Self>) {
        let enabled = !self.auto_start_enabled;
        match self.auto_start.set_enabled(enabled) {
            Ok(()) => {
                self.auto_start_enabled = enabled;
                self.resolve(StoreErrorKind::AutoStart);
                cx.notify();
            }
            Err(error) => {
                self.set_error(
                    StoreErrorKind::AutoStart,
                    error,
                    "자동 실행 설정을 변경하지 못했습니다.",
                );
                cx.notify();
            }
        }
    }
}
