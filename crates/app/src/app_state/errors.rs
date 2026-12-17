//! 허브 오류를 작업과 메모별로 구분해 기록하고 해제합니다.

use std::fmt;

use gpui_kit::Context;

use sticky_memo_domain::NoteId;
use sticky_memo_storage::StorageError;

use super::AppStore;

/// 전체 메모 목록 조회 실패를 안내합니다.
pub(crate) const CATALOG_LOAD_ERROR: &str = "메모 목록을 불러오지 못했습니다.";
/// 메모 저장 실패를 안내합니다.
pub(crate) const SAVE_ERROR: &str = "메모를 저장하지 못했습니다.";
/// 메모 색상 저장 실패를 안내합니다.
pub(crate) const COLOR_SAVE_ERROR: &str = "메모 색상을 저장하지 못했습니다.";

/// 같은 메모에서 서로 독립적으로 재시도할 작업을 구분합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoteErrorAction {
    /// 본문이나 창 상태를 저장합니다.
    Save,
    /// 메모 색상을 변경합니다.
    Color,
    /// 메모를 휴지통으로 이동합니다.
    Delete,
    /// 휴지통에서 메모를 복원합니다.
    Restore,
}

/// 같은 작업의 재시도에서 갱신하거나 해제할 오류를 식별합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StoreErrorKind {
    /// 전체 메모 목록을 불러오지 못했습니다.
    CatalogLoad,
    /// 현재 필터로 메모를 검색하지 못했습니다.
    Search,
    /// 자동 실행 설정을 조회하거나 변경하지 못했습니다.
    AutoStart,
    /// 본문 글꼴과 크기 설정을 불러오거나 저장하지 못했습니다.
    Settings,
    /// 사용자 색상 목록을 불러오거나 변경하지 못했습니다.
    ColorPresets,
    /// 메모 창의 고정 상태를 적용하거나 저장하지 못했습니다.
    Pin(NoteId),
    /// 메모 식별자와 실패한 작업을 함께 기록합니다.
    NoteAction(NoteId, NoteErrorAction),
    /// 특정 작업에 속하지 않는 오류를 표시합니다.
    General,
}

/// 허브에 표시할 메시지와 해제 기준을 함께 보관합니다.
#[derive(Debug)]
pub(super) struct StoreError {
    kind: StoreErrorKind,
    message: &'static str,
}

impl AppStore {
    /// 허브에 표시할 마지막 오류 메시지를 반환합니다.
    pub(crate) fn last_error(&self) -> Option<&'static str> {
        self.errors.last().map(|error| error.message)
    }

    /// 마지막 오류가 전체 메모 목록 조회 실패인지 확인합니다.
    pub(crate) fn is_last_error_catalog_load(&self) -> bool {
        self.errors
            .last()
            .is_some_and(|error| error.kind == StoreErrorKind::CatalogLoad)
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

    /// 상세 오류를 기록하고 사용자에게 표시할 메시지를 반환합니다.
    pub(super) fn set_error(
        &mut self,
        kind: StoreErrorKind,
        error: impl fmt::Display,
        message: &'static str,
    ) -> &'static str {
        tracing::error!(%error, ?kind, db = %self.db_path.display());
        self.show_error(kind, message);
        message
    }

    /// 같은 작업의 이전 오류를 최신 메시지로 교체합니다.
    pub(super) fn show_error(&mut self, kind: StoreErrorKind, message: &'static str) {
        self.resolve(kind);
        self.errors.push(StoreError { kind, message });
    }

    /// 완료한 작업의 오류만 해제합니다.
    pub(super) fn resolve(&mut self, kind: StoreErrorKind) {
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

    /// 전체 목록 조회와 필터 검색의 성공 여부를 구분해 오류를 갱신합니다.
    pub(super) fn finish_search(&mut self, result: Result<(), StorageError>) {
        if !self.is_load_failed() {
            self.resolve(StoreErrorKind::CatalogLoad);
        }
        match result {
            Ok(()) => self.resolve(StoreErrorKind::Search),
            Err(error) if self.is_load_failed() => {
                self.set_error(StoreErrorKind::CatalogLoad, error, CATALOG_LOAD_ERROR);
            }
            Err(error) => {
                self.set_error(StoreErrorKind::Search, error, "메모를 검색하지 못했습니다.");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use sticky_memo_storage::SqliteNoteRepository;

    use super::*;
    use crate::app_state::test_support::{FakeAutoStart, test_store, test_store_with_auto_start};

    #[test]
    fn startup_loads_enabled_auto_start() -> anyhow::Result<()> {
        let store = test_store_with_auto_start(
            SqliteNoteRepository::open_in_memory()?,
            PathBuf::new(),
            FakeAutoStart::enabled(true),
        );
        assert!(store.auto_start_enabled());
        assert_eq!(store.last_error(), None);
        Ok(())
    }

    #[test]
    fn failed_startup_query_leaves_auto_start_disabled_and_records_error() -> anyhow::Result<()> {
        let store = test_store_with_auto_start(
            SqliteNoteRepository::open_in_memory()?,
            PathBuf::new(),
            FakeAutoStart::failing_query(),
        );
        assert!(!store.auto_start_enabled());
        assert_eq!(
            store.errors.last().map(|error| error.kind),
            Some(StoreErrorKind::AutoStart)
        );
        Ok(())
    }

    #[test]
    fn last_catalog_error_depends_on_kind_even_with_identical_messages() -> anyhow::Result<()> {
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?, PathBuf::new());
        assert!(!store.is_last_error_catalog_load());
        store.show_error(StoreErrorKind::CatalogLoad, CATALOG_LOAD_ERROR);
        assert!(store.is_last_error_catalog_load());
        store.show_error(StoreErrorKind::General, CATALOG_LOAD_ERROR);
        assert!(!store.is_last_error_catalog_load());
        store.resolve(StoreErrorKind::General);
        assert!(store.is_last_error_catalog_load());
        Ok(())
    }

    #[test]
    fn search_and_auto_start_resolve_only_their_own_errors() -> anyhow::Result<()> {
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?, PathBuf::new());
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
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?, PathBuf::new());
        let first = NoteId::new();
        let second = NoteId::new();
        store.show_error(
            StoreErrorKind::NoteAction(first, NoteErrorAction::Save),
            SAVE_ERROR,
        );
        store.show_error(StoreErrorKind::Pin(second), "다른 창");
        store.show_error(StoreErrorKind::Pin(first), "복원");
        store.show_error(StoreErrorKind::Pin(first), "재시도");
        store.resolve(StoreErrorKind::Pin(first));
        assert_eq!(store.last_error(), Some("다른 창"));
        store.resolve(StoreErrorKind::Pin(second));
        assert_eq!(store.last_error(), Some(SAVE_ERROR));
        Ok(())
    }

    #[test]
    fn retry_resolves_only_the_matching_action_on_the_same_note() -> anyhow::Result<()> {
        use NoteErrorAction::{Color, Delete, Restore, Save};

        let mut store = test_store(SqliteNoteRepository::open_in_memory()?, PathBuf::new());
        let id = NoteId::new();
        let previous = store.last_error();
        for action in [Color, Delete, Restore, Save] {
            assert!(!store.finish_note_action(id, action, Err(StorageError::NoteNotFound(id))));
        }
        assert_eq!(store.last_error(), Some(SAVE_ERROR));
        assert!(store.finish_note_action(id, Save, Ok(())));
        assert_eq!(store.last_error(), Some("메모를 복원하지 못했습니다."));
        assert!(store.finish_note_action(id, Restore, Ok(())));
        assert_eq!(
            store.errors.last().map(|error| error.kind),
            Some(StoreErrorKind::NoteAction(id, Delete))
        );
        assert!(store.finish_note_action(id, Delete, Ok(())));
        assert_eq!(store.last_error(), Some(COLOR_SAVE_ERROR));
        assert!(store.finish_note_action(id, Color, Ok(())));
        assert_eq!(store.last_error(), previous);
        Ok(())
    }
}
