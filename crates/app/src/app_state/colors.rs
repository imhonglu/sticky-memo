//! 메모 색상과 사용자 색상 프리셋을 저장합니다.

use gpui_kit::Context;
use time::OffsetDateTime;

use sticky_memo_domain::{
    ColorPresetError, ColorPresetId, CustomColorPreset, NoteColor, NoteId, NotePatch,
};
use sticky_memo_storage::ColorPresetRepository;

use super::{
    AppStore,
    errors::{NoteErrorAction, StoreErrorKind},
};

impl AppStore {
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
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use sticky_memo_domain::{Note, StickyColor};
    use sticky_memo_storage::{NoteRepository, SqliteNoteRepository};

    use super::*;
    use crate::app_state::test_support::test_store;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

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
}
