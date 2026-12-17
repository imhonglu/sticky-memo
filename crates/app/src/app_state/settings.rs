//! 본문 글꼴과 자동 실행 설정을 관리합니다.

use gpui_kit::Context;

use sticky_memo_domain::{AppSettings, BodyFontSize};
use sticky_memo_storage::{SettingsRepository, StorageError};

use super::{AppStore, errors::StoreErrorKind};

impl AppStore {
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
    use std::path::PathBuf;

    use tempfile::TempDir;
    use time::OffsetDateTime;

    use sticky_memo_domain::{Note, StickyColor};
    use sticky_memo_storage::{NoteRepository, SqliteNoteRepository};

    use super::*;
    use crate::app_state::test_support::test_store;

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
    fn font_changes_survive_restart_and_reset_independently() -> anyhow::Result<()> {
        let dir = TempDir::new()?;
        let path = dir.path().join("sticky-memo.sqlite");
        let repo = SqliteNoteRepository::open(&path)?;
        repo.create(&Note::new(
            "원본",
            StickyColor::Mint,
            OffsetDateTime::UNIX_EPOCH,
        ))?;
        let mut store = test_store(repo, path);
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
}
