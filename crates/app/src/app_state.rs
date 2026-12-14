//! 메모 목록, 창, 플랫폼 이벤트와 허브 오류 표시를 조율합니다.

mod notes;
mod pin;
mod windows;

use std::{fmt, path::PathBuf};

use gpui_kit::{AnyWindowHandle, App, AppContext as _, Context, Window};
use time::{OffsetDateTime, UtcOffset};

use sticky_memo_domain::{Note, NoteFilter, NoteId, NotePatch, StickyColor, WindowBounds};
use sticky_memo_platform::{
    AutoStart, DesktopBridge, OsAutoStart, PlatformEvent, set_window_always_on_top,
};
use sticky_memo_storage::{SqliteNoteRepository, StorageError, StorageMode};

use self::{
    notes::NoteCatalog,
    pin::apply_pin,
    windows::{OpenMode, WindowRegistry, WindowTarget},
};
use crate::{
    hub_view::NoteHubView,
    relative_time,
    sticky_view::{PendingEdit, StickyNoteView},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoreErrorKind {
    CatalogLoad,
    Search,
    AutoStart,
    Pin(NoteId),
    NoteAction(NoteId),
    General,
}

#[derive(Debug)]
struct StoreError {
    kind: StoreErrorKind,
    message: &'static str,
}

/// 메모와 창의 상태를 조율하고 작업별 오류를 관리합니다.
pub(crate) struct AppStore {
    catalog: NoteCatalog<SqliteNoteRepository>,
    windows: WindowRegistry,
    auto_start: OsAutoStart,
    auto_start_enabled: bool,
    storage_mode: StorageMode,
    db_path: PathBuf,
    bridge: DesktopBridge,
    errors: Vec<StoreError>,
    local_offset: UtcOffset,
}

impl fmt::Debug for AppStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppStore")
            .field("note_count", &self.total())
            .field("open_sticky_count", &self.windows.sticky_count())
            .field("storage_mode", &self.storage_mode)
            .finish_non_exhaustive()
    }
}

impl AppStore {
    /// 메모와 자동 실행 설정을 불러오고 조회에 실패한 항목에는 기본값을 사용합니다.
    pub(crate) fn new(
        repo: SqliteNoteRepository,
        storage_mode: StorageMode,
        db_path: PathBuf,
        auto_start: OsAutoStart,
        bridge: DesktopBridge,
        local_offset: UtcOffset,
    ) -> Self {
        let catalog = NoteCatalog::new(repo);
        let enabled = auto_start.is_enabled();
        let mut store = Self {
            catalog,
            windows: WindowRegistry::default(),
            auto_start,
            auto_start_enabled: false,
            storage_mode,
            db_path,
            bridge,
            errors: Vec::new(),
            local_offset,
        };
        match enabled {
            Ok(value) => store.auto_start_enabled = value,
            Err(error) => {
                store.set_error(
                    StoreErrorKind::AutoStart,
                    error,
                    "자동 실행 설정을 확인하지 못했습니다.",
                );
            }
        }
        if store.is_load_failed() {
            store.show_error(
                StoreErrorKind::CatalogLoad,
                "메모 목록을 불러오지 못했습니다.",
            );
        }
        store
    }

    /// 상대 날짜 표시에 사용할 현지 시각을 반환합니다.
    pub(crate) fn now_local(&self) -> OffsetDateTime {
        relative_time::local_now(self.local_offset)
    }

    /// 현재 허브 필터에 맞는 메모 목록을 반환합니다.
    pub(crate) fn notes(&self) -> &[Note] {
        self.catalog.notes()
    }

    /// 필터 적용 전의 메모 수를 반환합니다.
    pub(crate) fn total(&self) -> usize {
        self.catalog.all().len()
    }

    /// 허브 필터와 무관하게 편집할 메모를 조회합니다.
    pub(crate) fn note(&self, id: NoteId) -> Option<&Note> {
        self.catalog.note(id)
    }

    /// 허브에 적용한 검색어와 색상 조건을 반환합니다.
    pub(crate) fn filter(&self) -> &NoteFilter {
        self.catalog.filter()
    }

    /// 현재 저장 모드를 반환합니다.
    pub(crate) fn storage_mode(&self) -> StorageMode {
        self.storage_mode
    }

    /// 로그인 시 자동 실행 여부를 반환합니다.
    pub(crate) fn auto_start_enabled(&self) -> bool {
        self.auto_start_enabled
    }

    /// 허브에 표시할 마지막 오류 메시지를 반환합니다.
    pub(crate) fn last_error(&self) -> Option<&'static str> {
        self.errors.last().map(|error| error.message)
    }

    /// 메모 창이 열려 있는지 확인합니다.
    pub(crate) fn is_window_open(&self, id: NoteId) -> bool {
        self.windows.is_open(id)
    }

    /// 열린 창은 마지막으로 적용된 고정 상태를, 닫힌 메모는 저장된 설정을 표시합니다.
    pub(crate) fn effective_pinned(&self, note: &Note) -> bool {
        self.windows
            .effective_pinned(note.id)
            .unwrap_or(note.always_on_top)
    }

    /// 오류를 기록하고 허브에 표시할 메시지를 갱신합니다.
    pub(crate) fn report(&mut self, error: impl fmt::Display, cx: &mut Context<'_, Self>) {
        self.set_error(
            StoreErrorKind::General,
            error,
            "작업을 완료하지 못했습니다.",
        );
        cx.notify();
    }

    fn set_error(
        &mut self,
        kind: StoreErrorKind,
        error: impl fmt::Display,
        message: &'static str,
    ) -> &'static str {
        tracing::error!(%error, ?kind, db = %self.db_path.display());
        self.show_error(kind, message);
        message
    }

    fn show_error(&mut self, kind: StoreErrorKind, message: &'static str) {
        self.resolve(kind);
        self.errors.push(StoreError { kind, message });
    }

    fn resolve(&mut self, kind: StoreErrorKind) {
        self.errors.retain(|error| error.kind != kind);
    }

    /// 사용자가 닫은 오류만 해제하고 허브를 갱신합니다.
    pub(crate) fn clear_error(&mut self, cx: &mut Context<'_, Self>) {
        if self.errors.pop().is_some() {
            cx.notify();
        }
    }

    /// 전체 목록 조회가 실패한 상태인지 확인합니다.
    pub(crate) fn is_load_failed(&self) -> bool {
        self.catalog.is_load_failed()
    }

    /// 전체 목록을 다시 불러오고 현재 허브 필터를 적용합니다.
    pub(crate) fn reload_notes(&mut self, cx: &mut Context<'_, Self>) {
        let result = self.catalog.reload();
        self.finish_search(result);
        cx.notify();
    }

    fn finish_search(&mut self, result: Result<(), StorageError>) {
        if !self.is_load_failed() {
            self.resolve(StoreErrorKind::CatalogLoad);
        }
        match result {
            Ok(()) => self.resolve(StoreErrorKind::Search),
            Err(error) if self.is_load_failed() => {
                self.set_error(
                    StoreErrorKind::CatalogLoad,
                    error,
                    "메모 목록을 불러오지 못했습니다.",
                );
            }
            Err(error) => {
                self.set_error(StoreErrorKind::Search, error, "메모를 검색하지 못했습니다.");
            }
        }
    }

    /// 검색 실패가 이미 완료된 저장의 성공 여부를 바꾸지 않도록 분리합니다.
    fn refresh(&mut self) {
        let result = self.catalog.refresh();
        self.finish_search(result);
    }

    fn finish_note_action(
        &mut self,
        id: NoteId,
        result: Result<(), StorageError>,
        message: &'static str,
    ) -> bool {
        let kind = StoreErrorKind::NoteAction(id);
        match result {
            Ok(()) => {
                self.resolve(kind);
                self.refresh();
                true
            }
            Err(error) => {
                self.set_error(kind, error, message);
                false
            }
        }
    }

    fn save(&mut self, id: NoteId, patch: &NotePatch, cx: &mut Context<'_, Self>) -> bool {
        let result = self.catalog.update(id, patch);
        let saved = self.finish_note_action(id, result, "저장하지 못했습니다.");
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

    /// 검색어를 변경하고 허브 목록을 갱신합니다.
    pub(crate) fn set_search(&mut self, query: String, cx: &mut Context<'_, Self>) {
        let result = self.catalog.set_search(query);
        self.finish_search(result);
        cx.notify();
    }

    /// 색상 조건을 변경하고 허브 목록을 갱신합니다.
    pub(crate) fn set_color_filter(
        &mut self,
        color: Option<StickyColor>,
        cx: &mut Context<'_, Self>,
    ) {
        let result = self.catalog.set_color_filter(color);
        self.finish_search(result);
        cx.notify();
    }

    /// 열린 메모 창과 생성 중인 메모 창의 수에 따라 위치를 조정해 새 메모를 엽니다.
    pub(crate) fn create_and_open_note(&mut self, color: StickyColor, cx: &mut Context<'_, Self>) {
        let mut note = Note::new("", color, OffsetDateTime::now_utc());
        let position = self.windows.next_position();
        note.bounds.x = Some(position);
        note.bounds.y = Some(position);
        note.is_open = false;
        match self.catalog.create(&note) {
            Ok(id) => {
                if self.is_load_failed() {
                    self.reload_notes(cx);
                } else {
                    self.refresh();
                    cx.notify();
                }
                self.open_sticky_window(id, cx);
            }
            Err(error) => self.report(error, cx),
        }
    }

    /// 비동기 창 생성에 실패하면 재시도를 허용하고 오류를 보고합니다.
    fn watch_open<V: gpui_kit::Render>(
        target: WindowTarget,
        task: gpui_kit::Task<anyhow::Result<(AnyWindowHandle, gpui_kit::Entity<V>)>>,
        cx: &Context<'_, Self>,
    ) {
        cx.spawn(async move |store, cx| {
            if let Err(error) = task.await {
                let _ = store.update(cx, |store, cx| {
                    store.windows.cancel_open(target);
                    store.report(error, cx);
                });
            }
        })
        .detach();
    }

    /// 기존 메모 창을 활성화하거나 현재 모니터에 맞게 위치를 조정해 엽니다.
    pub(crate) fn open_sticky_window(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        let Some(note) = self.note(id) else { return };
        let bounds = note.bounds;
        let target = WindowTarget::Sticky(id);
        if !self.windows.begin_open(target, cx) {
            return;
        }
        let (options, bounds) = windows::sticky_options(bounds, cx);
        let store = cx.entity();
        let task = gpui_kit::open_window(options, cx, move |window, cx| {
            let view = cx.new(|cx| StickyNoteView::new(store.clone(), id, window, cx));
            store.update(cx, |store, cx| {
                let Some(note) = store.note(id) else {
                    store.windows.cancel_open(target);
                    window.remove_window();
                    return;
                };
                let pinned = note.always_on_top;
                let changed = !note.is_open || note.bounds != bounds;
                store
                    .windows
                    .register_sticky(id, window.window_handle(), view.downgrade());
                if changed
                    && !store.save(
                        id,
                        &NotePatch {
                            is_open: Some(true),
                            bounds: Some(bounds),
                            ..Default::default()
                        },
                        cx,
                    )
                {
                    view.update(cx, |view, cx| view.open_save_failed(bounds, cx));
                }
                if pinned && let Err(message) = store.set_always_on_top(id, true, window, cx) {
                    view.update(cx, |view, cx| view.pin_failed(true, message, cx));
                }
                cx.notify();
            });
            view
        });
        Self::watch_open(target, task, cx);
    }

    fn open_notes(&mut self, mode: OpenMode, cx: &mut Context<'_, Self>) {
        for id in mode.ids_to_open(self.catalog.all()) {
            self.open_sticky_window(id, cx);
        }
    }

    /// 이전에 열린 상태로 저장된 메모 창을 복원합니다.
    pub(crate) fn open_all_restored_notes(&mut self, cx: &mut Context<'_, Self>) {
        self.open_notes(OpenMode::RestoreOpen, cx);
    }

    /// 허브 창을 열거나 기존 창을 활성화합니다.
    pub(crate) fn open_or_focus_hub(&mut self, cx: &mut Context<'_, Self>) {
        if !self.windows.begin_open(WindowTarget::Hub, cx) {
            return;
        }
        let options = windows::hub_options(cx);
        let store = cx.entity();
        let task = gpui_kit::open_window(options, cx, move |window, cx| {
            store.update(cx, |store, _| {
                store.windows.register_hub(window.window_handle());
            });
            cx.new(|cx| NoteHubView::new(store, window, cx))
        });
        Self::watch_open(WindowTarget::Hub, task, cx);
    }

    /// 닫힘 상태와 마지막 유효 좌표를 저장한 후에만 창 추적을 종료합니다.
    pub(crate) fn close_sticky_window(
        &mut self,
        id: NoteId,
        bounds: Option<WindowBounds>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if !self.windows.is_open(id) {
            return true;
        }
        let patch = NotePatch {
            is_open: Some(false),
            bounds,
            ..Default::default()
        };
        if !self.save(id, &patch, cx) {
            return false;
        }
        self.windows.remove_sticky(id);
        true
    }

    /// 창이 직접 제거된 경우에도 이전 창의 핸들을 정리합니다.
    pub(crate) fn forget_window(&mut self, window: gpui_kit::WindowId, cx: &mut Context<'_, Self>) {
        self.windows.forget(window);
        cx.notify();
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
        self.finish_note_action(id, result.map(|_| ()), "저장하지 못했습니다.")
    }

    /// 열린 편집기의 대기 중인 변경을 저장합니다.
    fn flush_window(&mut self, id: NoteId, cx: &mut App) -> bool {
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

    /// 모든 편집기를 저장한 경우에만 앱을 종료합니다.
    fn request_quit(&mut self, cx: &mut App) {
        if self.flush_all(cx) {
            cx.quit();
        }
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
        let saved = self.finish_note_action(id, result, "메모 색상을 저장하지 못했습니다.");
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

    /// 메모를 소프트 삭제하고 열린 편집기 창을 닫습니다.
    pub(crate) fn soft_delete_note(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        if !self.flush_window(id, cx) {
            return;
        }
        let result = self.catalog.soft_delete(id);
        if !self.finish_note_action(id, result, "메모를 삭제하지 못했습니다.") {
            cx.notify();
            return;
        }
        self.resolve(StoreErrorKind::Pin(id));
        if let Some(handle) = self.windows.remove_sticky(id) {
            // 삭제 버튼을 누른 창 자체의 이벤트 처리가 끝난 뒤 닫습니다.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            });
        }
        cx.notify();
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

    /// 트레이와 전역 단축키에서 전달된 이벤트를 순서대로 처리합니다.
    pub(crate) fn poll_platform_events(&mut self, cx: &mut Context<'_, Self>) {
        for event in self.bridge.poll_events() {
            match event {
                PlatformEvent::NewNote => self.create_and_open_note(StickyColor::default(), cx),
                PlatformEvent::ShowHub => self.open_or_focus_hub(cx),
                PlatformEvent::ToggleHub => {
                    if let Some(handle) = self.windows.take_hub()
                        && handle
                            .update(cx, |_, window, _| window.remove_window())
                            .is_ok()
                    {
                        continue;
                    }
                    self.open_or_focus_hub(cx);
                }
                PlatformEvent::ShowAllNotes => self.open_notes(OpenMode::All, cx),
                PlatformEvent::Quit => {
                    self.request_quit(cx);
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_store(repo: SqliteNoteRepository) -> AppStore {
        AppStore::new(
            repo,
            StorageMode::Standard,
            PathBuf::new(),
            OsAutoStart::new("sticky-memo-test", PathBuf::new()),
            DesktopBridge::inactive(),
            UtcOffset::UTC,
        )
    }

    #[test]
    fn search_and_auto_start_resolve_only_their_own_errors() -> anyhow::Result<()> {
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?);
        store.show_error(StoreErrorKind::AutoStart, "자동 실행");
        store.finish_search(Err(StorageError::DataDirUnavailable));
        assert_eq!(store.last_error(), Some("메모를 검색하지 못했습니다."));
        store.refresh();
        assert_eq!(store.last_error(), Some("자동 실행"));
        store.show_error(StoreErrorKind::General, "일반");
        store.resolve(StoreErrorKind::AutoStart);
        assert_eq!(store.last_error(), Some("일반"));
        Ok(())
    }

    #[test]
    fn resolving_a_pin_preserves_other_notes_and_actions() -> anyhow::Result<()> {
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?);
        let first = NoteId::new();
        let second = NoteId::new();
        store.show_error(StoreErrorKind::NoteAction(first), "저장");
        store.show_error(StoreErrorKind::Pin(second), "다른 창");
        store.show_error(StoreErrorKind::Pin(first), "복원");
        store.show_error(StoreErrorKind::Pin(first), "재시도");
        store.resolve(StoreErrorKind::Pin(first));
        assert_eq!(store.last_error(), Some("다른 창"));
        store.resolve(StoreErrorKind::Pin(second));
        assert_eq!(store.last_error(), Some("저장"));
        Ok(())
    }
}
