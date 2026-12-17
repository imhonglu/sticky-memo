//! 메모와 편집기 변경을 저장하고 설정과 목록을 갱신합니다.

use gpui_kit::{App, Context, Window};
use time::OffsetDateTime;

use sticky_memo_domain::{
    AppSettings, BodyFontSize, ColorPresetError, ColorPresetId, CustomColorPreset, NoteColor,
    NoteId, NotePatch, WindowBounds,
};
use sticky_memo_platform::{AutoStart, TopmostApplyOutcome, set_window_always_on_top};
use sticky_memo_storage::{
    ColorPresetRepository, SettingsRepository, StorageError, UnsavedNoteRecovery,
    save_unsaved_recovery,
};

use super::{
    AppStore, COLOR_SAVE_ERROR, SAVE_ERROR,
    errors::{NoteErrorAction, StoreErrorKind},
    pin::apply_pin,
};
use crate::sticky_view::PendingEdit;

/// 모든 창을 순회하고 실패한 메모 ID와 마지막으로 저장에 실패한 창을 반환합니다.
fn flush_windows<H>(
    windows: impl IntoIterator<Item = (NoteId, H)>,
    mut flush: impl FnMut(NoteId) -> bool,
) -> Option<(Vec<NoteId>, H)> {
    let mut failed_ids = Vec::new();
    let mut failed_window = None;
    for (id, handle) in windows {
        if !flush(id) {
            failed_ids.push(id);
            failed_window = Some(handle);
        }
    }
    failed_window.map(|handle| (failed_ids, handle))
}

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
                    NoteErrorAction::Restore => "메모를 복원하지 못했습니다.",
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

    /// 모든 창의 저장을 시도하고 실패한 창이 있으면 하나를 활성화한 뒤 종료를 중단합니다.
    pub(super) fn flush_all_interactive(&mut self, cx: &mut App) -> bool {
        let windows = self.windows.sticky_handles();
        if let Some((failed_ids, handle)) = flush_windows(windows, |id| self.flush_window(id, cx)) {
            tracing::error!(
                count = failed_ids.len(),
                ?failed_ids,
                "메모 저장 실패로 종료를 중단합니다."
            );
            if let Err(error) = handle.update(cx, |_, window, _| window.activate_window()) {
                tracing::error!(%error, "저장에 실패한 메모 창을 활성화하지 못했습니다.");
            }
            return false;
        }
        true
    }

    /// 종료를 취소할 수 없을 때 열린 창의 변경을 저장하고 실패한 항목만 함께 백업합니다.
    pub(crate) fn flush_all_for_quit(&mut self, cx: &mut Context<'_, Self>) {
        let mut unsaved = Vec::new();
        for (id, _) in self.windows.sticky_handles() {
            let Some(view) = self.windows.editor(id) else {
                continue;
            };
            let Some(mut pending) = view.update(cx, |view, cx| view.prepare_flush(cx)) else {
                continue;
            };
            if let Some(entry) = self.save_editor_for_quit(id, &mut pending.body, pending.bounds) {
                unsaved.push(entry);
            }
        }
        self.backup_unsaved(&unsaved);
    }

    /// 저장소로 본문을 이동하기 전에 기준 본문과 변경 내용을 보존합니다.
    fn save_editor_for_quit(
        &mut self,
        id: NoteId,
        body: &mut Option<String>,
        bounds: Option<WindowBounds>,
    ) -> Option<UnsavedNoteRecovery> {
        let snapshot = UnsavedNoteRecovery {
            note_id: id,
            base_body: self.note(id).map(|note| note.body.clone()),
            body: body.clone(),
            bounds,
        };
        // 종료 중에는 허브 검색과 편집기 상태를 갱신하지 않고 저장 결과만 확인합니다.
        match self.catalog.save_editor(id, body.take(), bounds) {
            Ok(_) => None,
            Err(error) => {
                tracing::error!(%error, %id, "종료 중 메모를 저장하지 못했습니다.");
                Some(snapshot)
            }
        }
    }

    fn backup_unsaved(&self, unsaved: &[UnsavedNoteRecovery]) {
        if unsaved.is_empty() {
            return;
        }
        let failed_ids: Vec<_> = unsaved.iter().map(|entry| entry.note_id).collect();
        let result = self
            .data_dir()
            .ok_or(StorageError::DataDirUnavailable)
            .and_then(|dir| save_unsaved_recovery(dir, unsaved));
        match result {
            Ok(()) => tracing::warn!(
                count = unsaved.len(),
                ?failed_ids,
                "미저장 메모를 백업했습니다."
            ),
            Err(error) => tracing::error!(
                %error,
                count = unsaved.len(),
                ?failed_ids,
                "미저장 메모를 백업하지 못했습니다."
            ),
        }
    }

    /// 메모 색상을 저장하고 성공 여부를 반환합니다.
    pub(crate) fn update_color(
        &mut self,
        id: NoteId,
        color: NoteColor,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let saved = self.update_color_state(id, color);
        cx.notify();
        saved
    }

    fn update_color_state(&mut self, id: NoteId, color: NoteColor) -> bool {
        let result = self.catalog.update(
            id,
            &NotePatch {
                color: Some(color),
                ..Default::default()
            },
        );
        self.finish_note_action(id, NoteErrorAction::Color, result)
    }

    /// 새 사용자 색상을 목록 끝에 저장합니다.
    pub(crate) fn create_color_preset(
        &mut self,
        name: &str,
        background_rgb: u32,
        cx: &mut Context<'_, Self>,
    ) -> Option<CustomColorPreset> {
        let preset = self.create_color_preset_state(name, background_rgb);
        cx.notify();
        preset
    }

    fn create_color_preset_state(
        &mut self,
        name: &str,
        background_rgb: u32,
    ) -> Option<CustomColorPreset> {
        let last = self.color_presets.iter().map(|p| p.sort_order).max();
        let Some(sort_order) = last.unwrap_or(-1).checked_add(1) else {
            self.show_error(
                StoreErrorKind::ColorPresets,
                "사용자 색상을 더 추가할 수 없습니다.",
            );
            return None;
        };
        let preset = self.save_color_preset(CustomColorPreset::new(
            name,
            background_rgb,
            sort_order,
            OffsetDateTime::now_utc(),
        ))?;
        self.color_presets.push(preset.clone());
        Some(preset)
    }

    /// 기존 사용자 색상의 표시 순서와 생성 시각을 보존합니다.
    pub(crate) fn update_color_preset(
        &mut self,
        id: ColorPresetId,
        name: &str,
        background_rgb: u32,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let saved = self.update_color_preset_state(id, name, background_rgb);
        cx.notify();
        saved
    }

    fn update_color_preset_state(
        &mut self,
        id: ColorPresetId,
        name: &str,
        background_rgb: u32,
    ) -> bool {
        let Some(index) = self.color_presets.iter().position(|p| p.id == id) else {
            self.set_error(
                StoreErrorKind::ColorPresets,
                id,
                "사용자 색상을 찾지 못했습니다.",
            );
            return false;
        };
        let current = &self.color_presets[index];
        let next = CustomColorPreset::with_id(
            id,
            name,
            background_rgb,
            current.sort_order,
            current.created_at,
        );
        let Some(preset) = self.save_color_preset(next) else {
            return false;
        };
        self.color_presets[index] = preset;
        true
    }

    /// 검증과 저장에 모두 성공한 색상만 메모리에 반영하도록 반환합니다.
    fn save_color_preset(
        &mut self,
        preset: Result<CustomColorPreset, ColorPresetError>,
    ) -> Option<CustomColorPreset> {
        let kind = StoreErrorKind::ColorPresets;
        let preset = preset
            .inspect_err(|error| {
                self.set_error(kind, error, "사용자 색상 이름을 확인해 주세요.");
            })
            .ok()?;
        if let Err(error) = self.catalog.repo().upsert_color_preset(&preset) {
            self.set_error(kind, error, "사용자 색상을 저장하지 못했습니다.");
            return None;
        }
        self.resolve(kind);
        Some(preset)
    }

    /// 사용자 색상을 삭제하고 기본 색상으로 돌아간 메모를 다시 불러옵니다.
    pub(crate) fn delete_color_preset(
        &mut self,
        id: ColorPresetId,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let removed = self.delete_color_preset_state(id);
        cx.notify();
        removed
    }

    fn delete_color_preset_state(&mut self, id: ColorPresetId) -> bool {
        let kind = StoreErrorKind::ColorPresets;
        let removed = match self.catalog.repo().delete_color_preset(id) {
            Ok(removed) => removed,
            Err(error) => {
                self.set_error(kind, error, "사용자 색상을 삭제하지 못했습니다.");
                return false;
            }
        };
        self.color_presets.retain(|p| p.id != id);
        if self.filter().color == Some(NoteColor::Custom(id)) {
            let result = self.catalog.set_filter(|filter| filter.color = None);
            self.finish_search(result);
        }
        // 이미 삭제된 프리셋이어도 저장소는 남아 있는 메모 참조를 복구합니다.
        let result = self.catalog.reload();
        self.finish_search(result);
        self.resolve(kind);
        removed
    }

    /// 재시도해도 같은 상태가 되도록 고정 여부를 명시적으로 적용합니다.
    ///
    /// # Errors
    /// 창 제어·검증, 설정 저장 또는 복구에 실패하면 스티키 창과 허브 창에 표시할 메시지를 반환합니다.
    pub(crate) fn set_always_on_top(
        &mut self,
        id: NoteId,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Result<bool, &'static str> {
        let result = self.change_pin(id, enabled, |requested| {
            set_window_always_on_top(window, requested)
                .inspect(|outcome| match outcome {
                    TopmostApplyOutcome::Applied(_) => {}
                    TopmostApplyOutcome::Mismatch { actual, .. } => {
                        tracing::warn!(%id, requested, actual, "상단 고정 상태 불일치");
                    }
                    TopmostApplyOutcome::Unverified { reason } => {
                        tracing::warn!(%id, requested, %reason, "상단 고정 상태 확인 실패");
                    }
                })
                .map_err(|error| tracing::error!(%error, %id, requested, "상단 고정 적용 실패"))
        });
        cx.notify();
        result
    }

    fn change_pin(
        &mut self,
        id: NoteId,
        enabled: bool,
        apply: impl FnMut(bool) -> Result<TopmostApplyOutcome, ()>,
    ) -> Result<bool, &'static str> {
        let kind = StoreErrorKind::Pin(id);
        let Some(current) = self.windows.effective_pin_state(id) else {
            return Err(self.set_error(kind, id, "상단 고정할 스티키 창을 찾지 못했습니다."));
        };
        let Some(note) = self.note(id) else {
            return Err(self.set_error(
                kind,
                StorageError::NoteNotFound(id),
                "메모를 찾지 못했습니다.",
            ));
        };
        let saved = note.always_on_top;
        let outcome = apply_pin(saved, current, enabled, apply, |value| {
            let patch = NotePatch {
                always_on_top: Some(value),
                ..Default::default()
            };
            self.catalog
                .update(id, &patch)
                .inspect_err(|error| tracing::error!(%error, %id, "상단 고정 저장 실패"))
                .is_ok()
        });
        self.windows.set_effective_pin_state(id, outcome.effective);
        if let Some(failure) = outcome.failure {
            self.show_error(kind, failure.message());
            return Err(failure.message());
        }
        self.resolve(kind);
        if saved != enabled {
            self.refresh();
        }
        Ok(outcome.effective.display())
    }

    /// 저장에 성공한 설정만 반영하고 실패하면 직전 설정을 유지합니다.
    fn finish_settings_save(
        &mut self,
        next: AppSettings,
        result: Result<(), StorageError>,
    ) -> bool {
        match result {
            Ok(()) => {
                self.settings = next;
                self.resolve(StoreErrorKind::Settings);
                true
            }
            Err(error) => {
                self.set_error(
                    StoreErrorKind::Settings,
                    error,
                    "설정을 저장하지 못했습니다.",
                );
                false
            }
        }
    }

    fn save_settings_state(&mut self, mut next: AppSettings) -> bool {
        let family = next.body_font_family.take();
        let next = next.with_body_font_family(family.as_deref());
        if self.settings == next {
            self.resolve(StoreErrorKind::Settings);
            return true;
        }
        let result = self.catalog.repo().save_settings(&next);
        self.finish_settings_save(next, result)
    }

    /// 본문 글꼴을 저장합니다. 선택을 해제하면 시스템 기본 글꼴을 사용합니다.
    pub(crate) fn set_body_font_family(
        &mut self,
        family: Option<String>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let next = AppSettings {
            body_font_family: family,
            ..self.settings
        };
        let saved = self.save_settings_state(next);
        cx.notify();
        saved
    }

    /// 본문 글자 크기와 행간을 함께 저장합니다.
    pub(crate) fn set_body_font_size(
        &mut self,
        size: BodyFontSize,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let next = self.settings.clone().with_body_font_size(size);
        let saved = self.save_settings_state(next);
        cx.notify();
        saved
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
                    "시작 시 자동 실행을 변경하지 못했습니다.",
                );
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf};

    use gpui_kit::{WeakEntity, WindowHandle, WindowId};
    use time::UtcOffset;

    use sticky_memo_domain::{Note, StickyColor};
    use sticky_memo_platform::{DesktopBridge, OsAutoStart};
    use sticky_memo_storage::{
        NoteRepository, RecoveryReport, SqliteNoteRepository, StorageMode, apply_unsaved_recovery,
    };

    use super::*;
    use crate::app_state::pin::{EffectivePinState, PinFailure};
    use crate::sticky_view::StickyNoteView;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    #[test]
    fn flush_windows_without_open_windows_returns_none() {
        assert_eq!(flush_windows::<()>([], |_| unreachable!()), None);
    }

    #[test]
    fn flush_windows_returns_none_when_all_succeed() {
        let ids = [NoteId::new(), NoteId::new()];
        let mut visited = Vec::new();
        let result = flush_windows(ids.map(|id| (id, ())), |id| {
            visited.push(id);
            true
        });
        assert_eq!(visited, ids);
        assert_eq!(result, None);
    }

    #[test]
    fn flush_windows_visits_every_window_and_targets_the_last_failure() {
        let ids = [NoteId::new(), NoteId::new(), NoteId::new(), NoteId::new()];
        let windows = ids.into_iter().zip(["first", "second", "third", "fourth"]);
        let mut visited = Vec::new();
        let result = flush_windows(windows, |id| {
            visited.push(id);
            id != ids[0] && id != ids[2]
        });
        assert_eq!(visited, ids);
        assert_eq!(result, Some((vec![ids[0], ids[2]], "third")));
    }

    struct TestDataDir(PathBuf);

    impl Drop for TestDataDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn store_with_note() -> anyhow::Result<(TestDataDir, AppStore, NoteId)> {
        let note = Note::new("원본", StickyColor::Mint, NOW);
        let path = env::temp_dir().join(format!("sticky-memo-quit-{}", note.id));
        fs::create_dir(&path)?;
        let dir = TestDataDir(path);
        let db_path = dir.0.join("sticky-memo.sqlite");
        let repo = SqliteNoteRepository::open(&db_path)?;
        repo.create(&note)?;
        let store = test_store(repo, db_path);
        Ok((dir, store, note.id))
    }

    fn test_store(repo: SqliteNoteRepository, db_path: PathBuf) -> AppStore {
        AppStore::new(
            repo,
            StorageMode::Standard,
            db_path,
            OsAutoStart::new("sticky-memo-test", PathBuf::new()),
            DesktopBridge::inactive(),
            UtcOffset::UTC,
        )
    }

    #[test]
    fn preset_edits_preserve_order_and_creation_time() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let first = CustomColorPreset::new("바다", 0x12_34_AB, 7, NOW)?;
        repo.upsert_color_preset(&first)?;
        let mut store = test_store(repo, PathBuf::new());
        assert_eq!(store.color_presets(), std::slice::from_ref(&first));

        let second = store
            .create_color_preset_state("  숲  ", 0x00_88_55)
            .unwrap();
        assert_eq!(second.sort_order, 8);
        assert_eq!(second.name, "숲");
        assert!(store.update_color_preset_state(first.id, "  밤  ", 0xFF2B_2B2E));
        let updated = CustomColorPreset {
            name: "밤".into(),
            background_rgb: 0x2B_2B_2E,
            ..first
        };
        assert_eq!(store.color_presets(), &[updated, second]);
        assert_eq!(
            store.catalog.repo().list_color_presets()?,
            store.color_presets()
        );
        Ok(())
    }

    #[test]
    fn invalid_presets_leave_saved_colors_intact_until_retry() -> anyhow::Result<()> {
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?, PathBuf::new());
        store.show_error(StoreErrorKind::General, "이전 오류");
        assert!(store.create_color_preset_state("  ", 0).is_none());
        assert_eq!(store.color_presets(), []);
        assert_eq!(
            store.last_error(),
            Some("사용자 색상 이름을 확인해 주세요.")
        );
        let preset = store.create_color_preset_state("밤", 0).unwrap();
        assert_eq!(preset.sort_order, 0);
        assert_eq!(store.last_error(), Some("이전 오류"));
        assert!(!store.update_color_preset_state(preset.id, "", 1));
        assert!(!store.update_color_preset_state(ColorPresetId::new(), "누락", 1));
        assert_eq!(store.color_presets(), std::slice::from_ref(&preset));
        assert_eq!(
            store.catalog.repo().list_color_presets()?,
            store.color_presets()
        );
        assert!(store.update_color_preset_state(preset.id, "새벽", 1));
        assert_eq!(store.last_error(), Some("이전 오류"));
        Ok(())
    }

    #[test]
    fn deletion_restores_notes_and_clears_only_the_matching_color() -> anyhow::Result<()> {
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?, PathBuf::new());
        let first = store.create_color_preset_state("숲", 0x00_88_55).unwrap();
        let second = store.create_color_preset_state("바다", 0x12_34_AB).unwrap();
        let id = store
            .catalog
            .create(&Note::new("회의록", StickyColor::Mint, NOW))?;
        let color = NoteColor::Custom(first.id);
        assert!(store.update_color_state(id, color));
        store.catalog.set_filter(|filter| {
            filter.color = Some(color);
            filter.search = "회의".into();
        })?;
        assert!(store.delete_color_preset_state(second.id));
        assert_eq!(store.filter().color, Some(color));
        assert_eq!(store.notes()[0].color, color);
        assert!(store.delete_color_preset_state(first.id));
        assert_eq!(store.color_presets(), []);
        assert_eq!(
            store.catalog.repo().list_color_presets()?,
            store.color_presets()
        );
        assert_eq!(store.filter().color, None);
        assert_eq!(store.filter().search, "회의");
        let yellow = NoteColor::BuiltIn(StickyColor::Yellow);
        assert_eq!(store.notes()[0].color, yellow);
        assert_eq!(store.note(id).unwrap().color, yellow);
        assert_eq!(store.catalog.repo().get(id)?.unwrap().color, yellow);
        Ok(())
    }

    #[test]
    fn loads_saved_settings_on_startup() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let settings = AppSettings::default()
            .with_body_font_family(Some("맑은 고딕"))
            .with_body_font_size(BodyFontSize::Small);
        repo.save_settings(&settings)?;
        let store = test_store(repo, PathBuf::new());
        assert_eq!(store.settings(), &settings);
        Ok(())
    }

    #[test]
    fn font_setters_accept_owned_selection_and_store_context() {
        // GPUI 테스트 컨텍스트 없이 뷰에서 사용할 콜백의 인자와 반환 타입을 검사합니다.
        let _: fn(&mut AppStore, Option<String>, &mut Context<'_, AppStore>) -> bool =
            AppStore::set_body_font_family;
        let _: fn(&mut AppStore, BodyFontSize, &mut Context<'_, AppStore>) -> bool =
            AppStore::set_body_font_size;
    }

    #[test]
    fn font_changes_survive_restart_and_reset_independently() -> anyhow::Result<()> {
        let (_dir, mut store, _) = store_with_note()?;
        assert_eq!(store.settings(), &AppSettings::default());
        let family = AppSettings {
            body_font_family: Some("  Pretendard  ".into()),
            ..AppSettings::default()
        };
        assert!(store.save_settings_state(family));
        assert_eq!(
            store.settings().body_font_family.as_deref(),
            Some("Pretendard")
        );
        let larger = store
            .settings()
            .clone()
            .with_body_font_size(BodyFontSize::Large);
        assert!(store.save_settings_state(larger.clone()));
        let path = store.db_path.clone();
        drop(store);

        let mut reopened = test_store(SqliteNoteRepository::open(&path)?, path);
        assert_eq!(reopened.settings(), &larger);
        assert!(reopened.save_settings_state(larger.with_body_font_family(None)));
        assert_eq!(
            reopened.catalog.repo().load_settings()?,
            AppSettings::default().with_body_font_size(BodyFontSize::Large)
        );
        Ok(())
    }

    #[test]
    fn unchanged_normalized_settings_skip_writes_and_clear_only_settings_error()
    -> anyhow::Result<()> {
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?, PathBuf::new());
        store.show_error(StoreErrorKind::General, "다른 오류");
        store.show_error(StoreErrorKind::Settings, "설정 오류");
        // 저장소에만 다른 값을 기록해 같은 설정을 다시 쓰는지 확인합니다.
        let external = AppSettings::default().with_body_font_size(BodyFontSize::Small);
        store.catalog.repo().save_settings(&external)?;
        assert!(store.save_settings_state(AppSettings {
            body_font_family: Some("  ".into()),
            ..AppSettings::default()
        }));
        assert_eq!(store.catalog.repo().load_settings()?, external);
        assert_eq!(store.settings(), &AppSettings::default());
        assert_eq!(store.last_error(), Some("다른 오류"));
        Ok(())
    }

    #[test]
    fn failed_settings_save_keeps_previous_state_until_successful_retry() -> anyhow::Result<()> {
        let mut store = test_store(SqliteNoteRepository::open_in_memory()?, PathBuf::new());
        let previous = AppSettings::default().with_body_font_family(Some("나눔고딕"));
        assert!(store.save_settings_state(previous.clone()));
        store.show_error(StoreErrorKind::General, "다른 오류");
        let next = previous
            .clone()
            .with_body_font_size(BodyFontSize::ExtraLarge);
        assert!(!store.finish_settings_save(next.clone(), Err(StorageError::DataDirUnavailable)));
        assert_eq!(store.settings(), &previous);
        assert_eq!(store.last_error(), Some("설정을 저장하지 못했습니다."));
        assert!(store.save_settings_state(next.clone()));
        assert_eq!(store.settings(), &next);
        assert_eq!(store.catalog.repo().load_settings()?, next);
        assert_eq!(store.last_error(), Some("다른 오류"));
        Ok(())
    }

    #[test]
    fn change_pin_keeps_unverified_rollback_visible_until_retry() -> anyhow::Result<()> {
        let (_dir, mut store, id) = store_with_note()?;
        let handle = WindowHandle::<StickyNoteView>::new(WindowId::from(1));
        store
            .windows
            .register_sticky(id, handle.into(), WeakEntity::new_invalid());

        store.show_error(StoreErrorKind::Pin(NoteId::new()), "다른 메모의 고정 오류");

        // 다른 연결에서 메모를 삭제해 저장을 실패시키고 롤백 결과를 미확인 상태로 남깁니다.
        let other = SqliteNoteRepository::open(&store.db_path)?;
        other.soft_delete(id, NOW)?;
        let mut calls = Vec::new();
        let failed = store.change_pin(id, true, |value| {
            calls.push(value);
            Ok(if value {
                TopmostApplyOutcome::Applied(value)
            } else {
                TopmostApplyOutcome::Unverified {
                    reason: "재조회 실패".into(),
                }
            })
        });
        assert_eq!(calls, [true, false]);
        assert_eq!(failed, Err(PinFailure::Rollback.message()));
        assert_eq!(store.last_error(), failed.err());
        assert_eq!(
            store.windows.effective_pin_state(id),
            Some(EffectivePinState::Unverified { display: true })
        );
        let note = store.note(id).unwrap();
        assert!(!note.always_on_top);
        assert!(store.effective_pinned(note));

        other.restore(id, NOW)?;
        let retry = store.change_pin(id, true, |value| {
            calls.push(value);
            Ok(TopmostApplyOutcome::Applied(value))
        });
        assert_eq!(calls, [true, false, true]);
        assert_eq!(retry, Ok(true));
        assert_eq!(store.last_error(), Some("다른 메모의 고정 오류"));
        assert_eq!(
            store.windows.effective_pin_state(id),
            Some(EffectivePinState::Verified(true))
        );
        assert!(other.get(id)?.unwrap().always_on_top);
        Ok(())
    }

    #[test]
    fn failed_quit_save_recovers_body_and_bounds_on_restart() -> anyhow::Result<()> {
        let (dir, mut store, id) = store_with_note()?;
        let db_path = store.db_path.clone();
        let recovery = dir.0.join("unsaved-recovery.json");
        let bounds = WindowBounds {
            x: Some(120.0),
            y: Some(80.0),
            ..WindowBounds::default()
        };
        // 다른 연결에서 원본을 삭제해 카탈로그에 남은 메모의 DB 갱신을 실패하게 합니다.
        let other = SqliteNoteRepository::open(&db_path)?;
        other.soft_delete(id, NOW)?;
        let mut body = Some("마지막 편집".to_owned());
        let unsaved = store.save_editor_for_quit(id, &mut body, Some(bounds));
        assert!(body.is_none());
        assert!(unsaved.is_some());
        store.backup_unsaved(unsaved.as_slice());
        assert!(recovery.is_file());
        drop(store);
        other.restore(id, NOW)?;
        drop(other);

        let repo = SqliteNoteRepository::open(&db_path)?;
        assert_eq!(repo.get(id)?.unwrap().body, "원본");
        let report = apply_unsaved_recovery(&repo, &dir.0, NOW)?;
        assert_eq!(
            report,
            RecoveryReport {
                applied: 1,
                ..RecoveryReport::default()
            }
        );
        let restored = repo.get(id)?.unwrap();
        assert_eq!(restored.body, "마지막 편집");
        assert_eq!(restored.bounds, bounds);
        assert!(!recovery.try_exists()?);
        Ok(())
    }

    #[test]
    fn quit_backs_up_only_the_failed_edit_and_recovers_it_on_restart() -> anyhow::Result<()> {
        let (dir, mut store, failed) = store_with_note()?;
        let saved = store
            .catalog
            .create(&Note::new("두 번째 원본", StickyColor::Mint, NOW))?;
        let db_path = store.db_path.clone();
        let other = SqliteNoteRepository::open(&db_path)?;
        other.soft_delete(failed, NOW)?;

        let unsaved: Vec<_> = [(failed, "복구할 본문"), (saved, "즉시 저장할 본문")]
            .into_iter()
            .filter_map(|(id, body)| {
                store.save_editor_for_quit(id, &mut Some(body.to_owned()), None)
            })
            .collect();
        store.backup_unsaved(&unsaved);
        assert_eq!(other.get(saved)?.unwrap().body, "즉시 저장할 본문");
        let recovery = dir.0.join("unsaved-recovery.json");
        let backup = fs::read_to_string(&recovery)?;
        assert!(backup.contains(&failed.to_string()));
        assert!(!backup.contains(&saved.to_string()));

        drop(store);
        other.restore(failed, NOW)?;
        drop(other);
        let repo = SqliteNoteRepository::open(&db_path)?;
        assert_eq!(repo.get(failed)?.unwrap().body, "원본");
        let report = apply_unsaved_recovery(&repo, &dir.0, NOW)?;
        assert_eq!(
            report,
            RecoveryReport {
                applied: 1,
                ..RecoveryReport::default()
            }
        );
        assert_eq!(repo.get(failed)?.unwrap().body, "복구할 본문");
        assert_eq!(repo.get(saved)?.unwrap().body, "즉시 저장할 본문");
        assert!(!recovery.try_exists()?);
        Ok(())
    }

    #[test]
    fn successful_quit_save_creates_no_recovery_file() -> anyhow::Result<()> {
        let (dir, mut store, id) = store_with_note()?;
        let mut body = Some("저장 완료".to_owned());
        let unsaved = store.save_editor_for_quit(id, &mut body, None);
        assert!(unsaved.is_none());
        store.backup_unsaved(unsaved.as_slice());
        let repo = SqliteNoteRepository::open(&store.db_path)?;
        assert_eq!(repo.get(id)?.unwrap().body, "저장 완료");
        assert!(!dir.0.join("unsaved-recovery.json").try_exists()?);
        Ok(())
    }
}
