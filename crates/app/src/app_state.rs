//! 메모 목록과 창의 공유 상태를 소유하고 허브 필터와 플랫폼 폴링을 조율합니다.

mod colors;
mod errors;
mod lifecycle;
mod notes;
mod persistence;
mod pin;
mod placement;
mod settings;
#[cfg(test)]
pub(crate) mod test_support;
mod windows;

use std::{
    fmt,
    path::{Path, PathBuf},
};

use gpui_kit::Context;
use time::{OffsetDateTime, UtcOffset};

use sticky_memo_domain::{AppSettings, CustomColorPreset, Note, NoteColor, NoteFilter, NoteId};
use sticky_memo_platform::{AutoStart, DesktopBridge};
use sticky_memo_storage::{
    ColorPresetRepository, SettingsRepository, SqliteNoteRepository, StorageMode,
};

use self::{
    errors::{StoreError, StoreErrorKind},
    notes::NoteCatalog,
    windows::WindowRegistry,
};
use crate::relative_time;
pub(crate) use errors::{CATALOG_LOAD_ERROR, COLOR_SAVE_ERROR, SAVE_ERROR};

/// 메모와 창의 상태를 조율하고 작업별 오류를 관리합니다.
pub(crate) struct AppStore {
    catalog: NoteCatalog<SqliteNoteRepository>,
    color_presets: Vec<CustomColorPreset>,
    settings: AppSettings,
    windows: WindowRegistry,
    auto_start: Box<dyn AutoStart>,
    auto_start_enabled: bool,
    storage_mode: StorageMode,
    db_path: PathBuf,
    bridge: DesktopBridge,
    errors: Vec<StoreError>,
    last_deleted: Option<NoteId>,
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
    /// 메모와 사용자 색상, 본문·자동 실행 설정을 불러오고 조회에 실패한 항목에는 기본값을 사용합니다.
    pub(crate) fn new(
        repo: SqliteNoteRepository,
        storage_mode: StorageMode,
        db_path: PathBuf,
        auto_start: impl AutoStart + 'static,
        bridge: DesktopBridge,
        local_offset: UtcOffset,
    ) -> Self {
        let catalog = NoteCatalog::new(repo);
        let enabled = auto_start.is_enabled();
        let mut store = Self {
            catalog,
            color_presets: Vec::new(),
            settings: AppSettings::default(),
            windows: WindowRegistry::default(),
            auto_start: Box::new(auto_start),
            auto_start_enabled: false,
            storage_mode,
            db_path,
            bridge,
            errors: Vec::new(),
            last_deleted: None,
            local_offset,
        };
        match enabled {
            Ok(value) => store.auto_start_enabled = value,
            Err(error) => {
                store.set_error(
                    StoreErrorKind::AutoStart,
                    error,
                    "시작 시 자동 실행을 확인하지 못했습니다.",
                );
            }
        }
        match store.catalog.repo().load_settings() {
            Ok(settings) => store.settings = settings,
            Err(error) => {
                store.set_error(
                    StoreErrorKind::Settings,
                    error,
                    "설정을 불러오지 못했습니다.",
                );
            }
        }
        match store.catalog.repo().list_color_presets() {
            Ok(presets) => store.color_presets = presets,
            Err(error) => {
                store.set_error(
                    StoreErrorKind::ColorPresets,
                    error,
                    "사용자 색상을 불러오지 못했습니다.",
                );
            }
        }
        if store.is_load_failed() {
            store.show_error(StoreErrorKind::CatalogLoad, CATALOG_LOAD_ERROR);
        }
        store
    }

    /// 모든 메모에 적용할 본문 설정을 반환합니다.
    pub(crate) fn settings(&self) -> &AppSettings {
        &self.settings
    }

    /// 화면에 표시할 순서로 사용자 색상을 반환합니다.
    pub(crate) fn color_presets(&self) -> &[CustomColorPreset] {
        &self.color_presets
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

    /// 삭제를 실행 취소할 수 있는 마지막 메모의 식별자를 반환합니다.
    pub(crate) fn last_deleted(&self) -> Option<NoteId> {
        self.last_deleted
    }

    /// 삭제 안내를 닫고 실행 취소 대상을 해제합니다.
    pub(crate) fn dismiss_deleted(&mut self, cx: &mut Context<'_, Self>) {
        if self.last_deleted.take().is_some() {
            cx.notify();
        }
    }

    /// 허브에 적용한 검색어와 색상 조건을 반환합니다.
    pub(crate) fn filter(&self) -> &NoteFilter {
        self.catalog.filter()
    }

    /// DB와 같은 디렉터리에 복구 파일을 저장하도록 빈 경로를 제외합니다.
    fn data_dir(&self) -> Option<&Path> {
        self.db_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
    }

    /// 메모별 첨부 파일을 관리할 데이터 디렉터리를 반환합니다.
    pub(crate) fn attachment_data_dir(&self) -> Option<&Path> {
        self.data_dir()
    }

    /// 시작 시 자동 실행 여부를 반환합니다.
    pub(crate) fn auto_start_enabled(&self) -> bool {
        self.auto_start_enabled
    }

    /// 메모 창이 열려 있는지 확인합니다.
    pub(crate) fn is_window_open(&self, id: NoteId) -> bool {
        self.windows.is_open(id)
    }

    /// 열린 창은 마지막으로 확인한 고정 상태를 표시하고 조회에 실패하면 직전 표시값을 유지합니다.
    /// 닫힌 메모는 저장된 설정을 표시합니다.
    pub(crate) fn effective_pinned(&self, note: &Note) -> bool {
        self.windows
            .effective_pinned(note.id)
            .unwrap_or(note.always_on_top)
    }

    /// 검색어를 변경하고 허브 목록을 갱신합니다.
    pub(crate) fn set_search(&mut self, query: String, cx: &mut Context<'_, Self>) {
        let result = self.catalog.set_filter(|filter| filter.search = query);
        self.finish_search(result);
        cx.notify();
    }

    /// 색상 조건을 변경하고 허브 목록을 갱신합니다.
    pub(crate) fn set_color_filter(
        &mut self,
        color: Option<NoteColor>,
        cx: &mut Context<'_, Self>,
    ) {
        let result = self.catalog.set_filter(|filter| filter.color = color);
        self.finish_search(result);
        cx.notify();
    }

    /// 색상과 검색어를 함께 초기화하고 허브 목록을 한 번만 갱신합니다.
    pub(crate) fn reset_filters(&mut self, cx: &mut Context<'_, Self>) {
        let result = self.catalog.set_filter(|filter| {
            filter.color = None;
            filter.search.clear();
        });
        self.finish_search(result);
        cx.notify();
    }

    /// 트레이와 전역 단축키에서 전달된 이벤트를 순서대로 처리합니다.
    pub(crate) fn poll_platform_events(&mut self, cx: &mut Context<'_, Self>) {
        for event in self.bridge.poll_events() {
            if self.handle_platform_event(event, cx).is_break() {
                break;
            }
        }
    }
}
