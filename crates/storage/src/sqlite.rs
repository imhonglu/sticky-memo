//! `SQLite` 연결과 트랜잭션을 관리하고 메모, 색상 프리셋, 앱 설정 저장소를 구현합니다.

mod row;
mod search;

use std::{fmt, fs, path::Path, time::Duration};

use rusqlite::{Connection, Row, Transaction, TransactionBehavior, params};
use time::OffsetDateTime;

use sticky_memo_domain::{
    AppSettings, ColorPresetId, CustomColorPreset, DomainError, Note, NoteColor, NoteFilter,
    NoteId, NotePatch, WindowBounds,
};

use self::row::{checked_rgb, format_timestamp, read_color_preset, read_note};
use crate::{
    error::StorageError,
    migrations::run_migrations,
    repository::{ColorPresetRepository, NoteRepository, SettingsRepository},
};

const BODY_FONT_FAMILY_KEY: &str = "font.body_family";
const BODY_FONT_SIZE_KEY: &str = "font.body_size";

/// `SQLite`로 [`NoteRepository`], [`ColorPresetRepository`], [`SettingsRepository`]를 구현하고
/// `FTS5 trigram` 색인으로 본문 검색을 지원합니다.
///
/// 파일에 저장하려면 [`Self::open`]을, 메모리에서만 사용하려면 [`Self::open_in_memory`]를 호출합니다.
#[doc(alias = "FTS5")]
pub struct SqliteNoteRepository {
    conn: Connection,
}

impl fmt::Debug for SqliteNoteRepository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqliteNoteRepository")
            .finish_non_exhaustive()
    }
}

impl SqliteNoteRepository {
    /// 지정한 경로의 `SQLite` 데이터베이스를 열거나 새로 생성합니다.
    ///
    /// 필요한 상위 디렉터리를 만들고 `WAL` 저널 모드를 확인한 뒤 스키마를 초기화합니다.
    ///
    /// # Errors
    ///
    /// - 상위 디렉터리를 만들 수 없으면 [`StorageError::Io`]를 반환합니다.
    /// - 데이터베이스 연결이나 설정, 스키마 초기화 중 `SQLite` 오류가 발생하면 [`StorageError::Sqlite`]를 반환합니다.
    /// - 설정 후 저널 모드가 `WAL`이 아니면 [`StorageError::UnexpectedJournalMode`]를 반환합니다.
    /// - 지원하지 않는 스키마 버전이면 [`StorageError::UnsupportedSchemaVersion`]을 반환합니다.
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        Self::initialize(Connection::open(path)?, true)
    }

    /// 호출할 때마다 메모리에 독립된 빈 `SQLite` 저장소를 생성합니다.
    ///
    /// 저장소를 해제하면 저장한 메모도 함께 사라집니다.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use time::OffsetDateTime;
    ///
    /// use sticky_memo_domain::{Note, NoteFilter, StickyColor};
    /// use sticky_memo_storage::{NoteRepository, SqliteNoteRepository, StorageError};
    ///
    /// let repo = SqliteNoteRepository::open_in_memory()?;
    /// let note = Note::new("주간 회의록 정리", StickyColor::Sky, OffsetDateTime::UNIX_EPOCH);
    /// repo.create(&note)?;
    /// assert_eq!(repo.get(note.id)?.as_ref(), Some(&note));
    ///
    /// let mut filter = NoteFilter {
    ///     search: "회의록".into(),
    ///     ..NoteFilter::default()
    /// };
    /// assert_eq!(repo.list(&filter)?, [note]);
    /// filter.search = "장보기".into();
    /// assert!(repo.list(&filter)?.is_empty());
    /// # Ok::<(), StorageError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// 데이터베이스 연결 또는 스키마 초기화에 실패하면 [`StorageError::Sqlite`]를 반환합니다.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::initialize(Connection::open_in_memory()?, false)
    }

    fn initialize(mut conn: Connection, enable_wal: bool) -> Result<Self, StorageError> {
        // 동시 연결 경합에 대비해 WAL 전환 전에 잠금 대기 시간을 설정합니다.
        conn.busy_timeout(Duration::from_secs(5))?;
        if enable_wal {
            // 자동 저장 중 읽기와 쓰기를 병행하도록 WAL 적용 여부를 확인합니다.
            // https://sqlite.org/wal.html
            let actual: String =
                conn.pragma_update_and_check(None, "journal_mode", "wal", |row| row.get(0))?;
            if !actual.eq_ignore_ascii_case("wal") {
                return Err(StorageError::UnexpectedJournalMode {
                    expected: "wal",
                    actual,
                });
            }
        }
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        run_migrations(&mut conn)?;
        Ok(Self { conn })
    }

    fn change_returning<T>(
        &self,
        sql: &str,
        id: NoteId,
        values: impl rusqlite::Params,
        read: impl FnOnce(&Row<'_>) -> Result<T, StorageError>,
    ) -> Result<T, StorageError> {
        // 저장소가 &self를 받으므로 트랜잭션 중첩 여부는 실행 시 검사합니다.
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        let changed = {
            let mut stmt = tx.prepare(sql)?;
            let mut rows = stmt.query(values)?;
            let Some(row) = rows.next()? else {
                // 다른 연결이 상태를 바꾸기 전에 같은 트랜잭션에서 실패 원인을 구분합니다.
                let exists = tx
                    .prepare("SELECT 1 FROM notes WHERE id = ?")?
                    .exists([id.to_string()])?;
                return Err(if exists {
                    StorageError::InvalidNoteState(id)
                } else {
                    StorageError::NoteNotFound(id)
                });
            };
            let result = read(row);
            // 기본 키로 한 행만 변경하므로 다음 단계에서 문장 완료 오류를 확인합니다.
            rows.next()?;
            result?
        };
        tx.commit()?;
        Ok(changed)
    }
}

impl NoteRepository for SqliteNoteRepository {
    fn list(&self, filter: &NoteFilter) -> Result<Vec<Note>, StorageError> {
        search::list(&self.conn, filter)
    }

    fn get(&self, id: NoteId) -> Result<Option<Note>, StorageError> {
        let mut stmt = self.conn.prepare("SELECT * FROM notes WHERE id = ?")?;
        let mut rows = stmt.query([id.to_string()])?;
        rows.next()?.map(read_note).transpose()
    }

    fn create(&self, note: &Note) -> Result<Note, StorageError> {
        let bounds = note.bounds.sanitized();
        self.conn.execute(
            "INSERT INTO notes
            (id, body, color, always_on_top, is_open, pos_x, pos_y, width, height,
             created_at, updated_at, deleted_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                note.id.to_string(),
                note.body,
                note.color.to_storage_string(),
                note.always_on_top,
                note.is_open,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                format_timestamp(note.created_at)?,
                format_timestamp(note.updated_at)?,
                note.deleted_at.map(format_timestamp).transpose()?,
            ],
        )?;
        Ok(Note {
            bounds,
            ..note.clone()
        })
    }

    fn update(
        &self,
        id: NoteId,
        patch: &NotePatch,
        now: OffsetDateTime,
    ) -> Result<Note, StorageError> {
        let bounds = patch.bounds.map(WindowBounds::sanitized);
        self.change_returning(
            "UPDATE notes SET
            body = coalesce(?1,body), color = coalesce(?2,color),
            always_on_top = coalesce(?3,always_on_top), is_open = coalesce(?4,is_open),
            pos_x = CASE WHEN ?5 THEN ?6 ELSE pos_x END,
            pos_y = CASE WHEN ?5 THEN ?7 ELSE pos_y END,
            width = coalesce(?8,width), height = coalesce(?9,height),
            updated_at = ?10 WHERE id = ?11 AND deleted_at IS NULL RETURNING *",
            id,
            params![
                patch.body,
                patch.color.map(NoteColor::to_storage_string),
                patch.always_on_top,
                patch.is_open,
                bounds.is_some(),
                bounds.and_then(|b| b.x),
                bounds.and_then(|b| b.y),
                bounds.map(|b| b.width),
                bounds.map(|b| b.height),
                format_timestamp(now)?,
                id.to_string(),
            ],
            read_note,
        )
    }

    fn soft_delete(&self, id: NoteId, now: OffsetDateTime) -> Result<(), StorageError> {
        self.change_returning(
            "UPDATE notes SET deleted_at = ?1, updated_at = ?1, is_open = 0
            WHERE id = ?2 AND deleted_at IS NULL RETURNING 1",
            id,
            params![format_timestamp(now)?, id.to_string()],
            |_| Ok(()),
        )
    }

    fn restore(&self, id: NoteId, now: OffsetDateTime) -> Result<Note, StorageError> {
        self.change_returning(
            "UPDATE notes SET
            deleted_at = NULL, updated_at = ?1, is_open = 1
            WHERE id = ?2 AND deleted_at IS NOT NULL RETURNING *",
            id,
            params![format_timestamp(now)?, id.to_string()],
            read_note,
        )
    }

    fn purge(&self, id: NoteId) -> Result<(), StorageError> {
        let removed = self
            .conn
            .execute("DELETE FROM notes WHERE id = ?", [id.to_string()])?;
        if removed == 0 {
            return Err(StorageError::NoteNotFound(id));
        }
        Ok(())
    }
}

impl ColorPresetRepository for SqliteNoteRepository {
    fn list_color_presets(&self) -> Result<Vec<CustomColorPreset>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, background_rgb, sort_order, created_at FROM color_presets
             ORDER BY sort_order ASC, created_at ASC, id ASC",
        )?;
        stmt.query_and_then([], read_color_preset)?.collect()
    }

    fn upsert_color_preset(&self, preset: &CustomColorPreset) -> Result<(), StorageError> {
        let name = CustomColorPreset::normalize_name(&preset.name)
            .map_err(|_| DomainError::InvalidColor(preset.name.clone()))?;
        self.conn.execute(
            "INSERT OR REPLACE INTO color_presets(id, name, background_rgb, sort_order, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                preset.id.to_string(),
                name,
                checked_rgb(i64::from(preset.background_rgb))?,
                preset.sort_order,
                format_timestamp(preset.created_at)?,
            ],
        )?;
        Ok(())
    }

    fn delete_color_preset(&self, id: ColorPresetId) -> Result<bool, StorageError> {
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE notes SET color = 'yellow' WHERE color = ?1",
            [NoteColor::Custom(id).to_storage_string()],
        )?;
        let removed = tx.execute("DELETE FROM color_presets WHERE id = ?1", [id.to_string()])?;
        tx.commit()?;
        Ok(removed > 0)
    }
}

impl SettingsRepository for SqliteNoteRepository {
    fn load_settings(&self) -> Result<AppSettings, StorageError> {
        // 두 값을 같은 시점에 읽으며, 키가 없는 열은 NULL로 받습니다.
        let settings = self.conn.query_row(
            "SELECT (SELECT value FROM app_settings WHERE key = ?1),
                    (SELECT value FROM app_settings WHERE key = ?2)",
            [BODY_FONT_FAMILY_KEY, BODY_FONT_SIZE_KEY],
            |row| {
                let family = row.get_ref(0)?.as_str().ok();
                let size = row.get_ref(1)?.as_str().ok();
                Ok(AppSettings {
                    body_font_family: AppSettings::normalize_font_family(family),
                    body_font_size: size.and_then(|s| s.parse().ok()).unwrap_or_default(),
                })
            },
        )?;
        Ok(settings)
    }

    fn save_settings(&self, settings: &AppSettings) -> Result<(), StorageError> {
        const UPSERT: &str = "INSERT OR REPLACE INTO app_settings(key, value) VALUES (?, ?)";
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        if let Some(family) =
            AppSettings::normalize_font_family(settings.body_font_family.as_deref())
        {
            tx.execute(UPSERT, [BODY_FONT_FAMILY_KEY, family.as_str()])?;
        } else {
            tx.execute(
                "DELETE FROM app_settings WHERE key = ?",
                [BODY_FONT_FAMILY_KEY],
            )?;
        }
        tx.execute(
            UPSERT,
            [BODY_FONT_SIZE_KEY, settings.body_font_size.as_str()],
        )?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sticky_memo_domain::{BodyFontSize, StickyColor};

    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn repo_with_note(body: impl Into<String>, color: StickyColor) -> (SqliteNoteRepository, Note) {
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new(body, color, NOW);
        repo.create(&note).unwrap();
        (repo, note)
    }

    fn search(repo: &SqliteNoteRepository, query: &str) -> Vec<Note> {
        repo.list(&NoteFilter {
            search: query.into(),
            ..NoteFilter::default()
        })
        .unwrap()
    }

    #[test]
    fn color_presets_round_trip_and_replace_by_id() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let mut preset = CustomColorPreset::new("바다", 0, 0, NOW).unwrap();
        assert_eq!(repo.list_color_presets()?, Vec::<CustomColorPreset>::new());
        repo.upsert_color_preset(&preset)?;
        assert_eq!(
            repo.list_color_presets()?.as_slice(),
            std::slice::from_ref(&preset)
        );

        preset.name = "  흰 구름  ".into();
        preset.background_rgb = 0x00FF_FFFF;
        preset.sort_order = -1;
        repo.upsert_color_preset(&preset)?;
        preset.name = "흰 구름".into();
        let stored_name: String =
            repo.conn
                .query_row("SELECT name FROM color_presets", [], |row| row.get(0))?;
        assert_eq!(stored_name, preset.name);
        let id = preset.id;
        assert_eq!(repo.list_color_presets()?, [preset]);
        assert!(repo.delete_color_preset(id)?);
        assert_eq!(repo.list_color_presets()?, Vec::<CustomColorPreset>::new());
        assert!(!repo.delete_color_preset(id)?);
        Ok(())
    }

    #[test]
    fn color_presets_sort_by_order_then_creation_time_then_id() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let later = NOW + time::Duration::nanoseconds(1);
        let first = CustomColorPreset::new("우선", 0, -1, later).unwrap();
        let mut second = CustomColorPreset::new("둘", 0, 0, NOW).unwrap();
        second.id = "00000000-0000-7000-8000-000000000001".parse()?;
        let mut third = CustomColorPreset::new("셋", 0, 0, NOW).unwrap();
        third.id = "00000000-0000-7000-8000-000000000002".parse()?;
        let mut last = CustomColorPreset::new("마지막", 0, 0, later).unwrap();
        last.id = "00000000-0000-7000-8000-000000000000".parse()?;
        for preset in [&last, &third, &second, &first] {
            repo.upsert_color_preset(preset)?;
        }
        assert_eq!(repo.list_color_presets()?, [first, second, third, last]);
        Ok(())
    }

    #[test]
    fn invalid_preset_updates_preserve_the_saved_preset() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let original = CustomColorPreset::new("바다", 0x12_34_AB, 0, NOW).unwrap();
        repo.upsert_color_preset(&original)?;
        let mut invalid = original.clone();
        for (name, rgb) in [("  ", 0), ("줄\n바꿈", 0), ("바다", 0x0100_0000)] {
            invalid.name = name.into();
            invalid.background_rgb = rgb;
            assert!(matches!(
                repo.upsert_color_preset(&invalid),
                Err(StorageError::Domain(DomainError::InvalidColor(_)))
            ));
        }
        assert_eq!(repo.list_color_presets()?, [original]);
        Ok(())
    }

    #[test]
    fn corrupt_color_preset_rows_fail_the_whole_list() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let valid = CustomColorPreset::new("하늘", 0, -1, NOW).unwrap();
        repo.upsert_color_preset(&valid)?;
        let preset = CustomColorPreset::new("바다", 0, 0, NOW).unwrap();
        repo.upsert_color_preset(&preset)?;
        let list_with_corrupt_row = |assignment: &str| {
            let tx = repo.conn.unchecked_transaction().unwrap();
            tx.execute(
                &format!("UPDATE color_presets SET {assignment} WHERE id = ?"),
                [preset.id.to_string()],
            )
            .unwrap();
            let result = repo.list_color_presets();
            tx.rollback().unwrap();
            result
        };
        for (assignment, expected) in [
            ("name = '  '", "  "),
            ("background_rgb = -1", "-1"),
            ("background_rgb = 16777216", "16777216"),
            ("id = 'bad'", "bad"),
        ] {
            let error = list_with_corrupt_row(assignment).unwrap_err();
            assert!(
                matches!(&error, StorageError::Domain(DomainError::InvalidColor(value)) if value == expected),
                "{assignment}: {error:?}"
            );
        }
        assert!(matches!(
            list_with_corrupt_row("created_at = 'bad'"),
            Err(StorageError::InvalidTimestamp { value, .. }) if value == "bad"
        ));
        Ok(())
    }

    #[test]
    fn builtin_note_colors_keep_their_storage_names() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        for color in StickyColor::ALL {
            let note = repo.create(&Note::new("내장 색상", color, NOW))?;
            let stored: String = repo.conn.query_row(
                "SELECT color FROM notes WHERE id = ?",
                [note.id.to_string()],
                |row| row.get(0),
            )?;
            assert_eq!(stored, color.as_str());
            assert_eq!(repo.get(note.id)?, Some(note));
        }
        Ok(())
    }

    #[test]
    fn custom_note_colors_round_trip_and_filter_with_fts() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let sea = CustomColorPreset::new("바다", 0x12_34_AB, 0, NOW).unwrap();
        let sky = CustomColorPreset::new("하늘", 0xAB_CD_EF, 1, NOW).unwrap();
        repo.upsert_color_preset(&sea)?;
        repo.upsert_color_preset(&sky)?;
        let note = repo.create(&Note::new("주간 회의록", sea.id, NOW))?;
        assert_eq!(repo.get(note.id)?.as_ref(), Some(&note));
        repo.create(&Note::new("월간 회의록", StickyColor::Mint, NOW))?;
        repo.create(&Note::new("장보기", sky.id, NOW))?;
        let mut filter = NoteFilter {
            color: Some(NoteColor::Custom(sea.id)),
            search: "회의록".into(),
            ..NoteFilter::default()
        };
        let id = note.id;
        assert_eq!(repo.list(&filter)?, [note]);
        let patch = NotePatch {
            color: Some(NoteColor::Custom(sky.id)),
            ..NotePatch::default()
        };
        let updated = repo.update(id, &patch, NOW)?;
        assert_eq!(updated.color, NoteColor::Custom(sky.id));
        assert_eq!(repo.list(&filter)?, Vec::<Note>::new());
        filter.color = patch.color;
        assert_eq!(repo.list(&filter)?, [updated]);
        Ok(())
    }

    #[test]
    fn deleting_preset_resets_only_matching_notes_including_trash() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let sea = CustomColorPreset::new("바다", 0x12_34_AB, 0, NOW).unwrap();
        let sky = CustomColorPreset::new("하늘", 0xAB_CD_EF, 1, NOW).unwrap();
        repo.upsert_color_preset(&sea)?;
        repo.upsert_color_preset(&sky)?;
        let mut active = repo.create(&Note::new("회의록", sea.id, NOW))?;
        let deleted = repo.create(&Note::new("휴지통", sea.id, NOW))?;
        repo.soft_delete(deleted.id, NOW)?;
        let mut trashed = repo.get(deleted.id)?.unwrap();
        let other = repo.create(&Note::new("다른 프리셋", sky.id, NOW))?;
        let builtin = repo.create(&Note::new("내장 색상", StickyColor::Graphite, NOW))?;

        assert!(repo.delete_color_preset(sea.id)?);
        active.color = StickyColor::Yellow.into();
        trashed.color = StickyColor::Yellow.into();
        assert_eq!(search(&repo, "회의록"), [active]);
        assert_eq!(repo.get(trashed.id)?, Some(trashed));
        assert_eq!(repo.get(other.id)?, Some(other));
        assert_eq!(repo.get(builtin.id)?, Some(builtin));
        assert_eq!(repo.list_color_presets()?, [sky]);
        Ok(())
    }

    #[test]
    fn failed_preset_delete_rolls_back_note_color_change() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let preset = CustomColorPreset::new("바다", 0x12_34_AB, 0, NOW).unwrap();
        repo.upsert_color_preset(&preset)?;
        let note = repo.create(&Note::new("여행", preset.id, NOW))?;
        repo.conn.execute_batch(
            "CREATE TRIGGER reject_delete BEFORE DELETE ON color_presets
             BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
        )?;
        assert!(matches!(
            repo.delete_color_preset(preset.id),
            Err(StorageError::Sqlite(_))
        ));
        assert_eq!(repo.get(note.id)?, Some(note));
        assert_eq!(repo.list_color_presets()?, [preset]);
        Ok(())
    }

    #[test]
    fn missing_settings_use_system_font_and_medium_size() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let settings = repo.load_settings()?;
        assert_eq!(settings.body_font_family, None);
        assert_eq!(settings.body_font_size, BodyFontSize::Medium);
        Ok(())
    }

    #[test]
    fn font_settings_survive_reopening_database() -> Result<(), StorageError> {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("settings.sqlite");
        let settings = AppSettings::default()
            .with_body_font_family(Some("맑은 고딕"))
            .with_body_font_size(BodyFontSize::ExtraLarge);
        SqliteNoteRepository::open(&path)?.save_settings(&settings)?;
        let repo = SqliteNoteRepository::open(&path)?;
        assert_eq!(repo.load_settings()?, settings);
        Ok(())
    }

    #[test]
    fn resetting_font_family_removes_only_its_key() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let settings = AppSettings::default()
            .with_body_font_family(Some("나눔고딕"))
            .with_body_font_size(BodyFontSize::Small);
        repo.save_settings(&settings)?;
        let reset = settings.with_body_font_family(None);
        repo.save_settings(&reset)?;
        assert_eq!(repo.load_settings()?, reset);
        assert!(
            !repo
                .conn
                .prepare("SELECT 1 FROM app_settings WHERE key = 'font.body_family'")?
                .exists([])?
        );
        Ok(())
    }

    #[test]
    fn invalid_settings_fall_back_independently() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        repo.conn.execute(
            "INSERT INTO app_settings VALUES ('font.body_family', '  맑은 고딕  '), ('font.body_size', '15')",
            [],
        )?;
        assert_eq!(
            repo.load_settings()?,
            AppSettings::default().with_body_font_family(Some("맑은 고딕"))
        );
        repo.conn.execute(
            "INSERT OR REPLACE INTO app_settings VALUES ('font.body_family', ?), ('font.body_size', '16')",
            ["잘못된\n글꼴"],
        )?;
        assert_eq!(
            repo.load_settings()?,
            AppSettings::default().with_body_font_size(BodyFontSize::Large)
        );
        Ok(())
    }

    #[test]
    fn failed_size_write_rolls_back_font_family_change() -> Result<(), StorageError> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let original = AppSettings::default().with_body_font_family(Some("나눔고딕"));
        repo.save_settings(&original)?;
        repo.conn.execute_batch(
            "CREATE TRIGGER reject_size BEFORE INSERT ON app_settings
             WHEN new.key = 'font.body_size' BEGIN SELECT RAISE(ABORT, 'size'); END;",
        )?;
        let changed = AppSettings::default().with_body_font_size(BodyFontSize::Large);
        assert!(matches!(
            repo.save_settings(&changed),
            Err(StorageError::Sqlite(_))
        ));
        assert_eq!(repo.load_settings()?, original);
        Ok(())
    }

    #[test]
    fn file_database_uses_wal_and_persists_notes() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("data/sticky-memo.sqlite");
        let repo = SqliteNoteRepository::open(&path).unwrap();
        let mode: String = repo.conn.pragma_query_one(None, "journal_mode").unwrap();
        assert_eq!(mode, "wal");
        for (pragma, expected) in [
            ("synchronous", 1),
            ("foreign_keys", 1),
            ("busy_timeout", 5000),
        ] {
            assert_eq!(
                repo.conn.pragma_query_one::<i32>(None, pragma).unwrap(),
                expected
            );
        }
        let note = Note::new("메모", StickyColor::Sky, NOW);
        repo.create(&note).unwrap();
        drop(repo);
        let repo = SqliteNoteRepository::open(&path).unwrap();
        assert_eq!(repo.get(note.id).unwrap(), Some(note));
    }

    #[test]
    fn create_and_patch_sanitize_bounds_and_preserve_unset_fields() {
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let mut note = Note::new("원본", StickyColor::Mint, NOW);
        note.bounds.x = Some(5.0);
        note.bounds.width = -1.0;
        let created = repo.create(&note).unwrap();
        assert_eq!(created.bounds, note.bounds.sanitized());
        assert_eq!(repo.get(note.id).unwrap(), Some(created));
        let bounds = WindowBounds {
            x: Some(f32::NAN),
            y: Some(-10.0),
            width: 400.0,
            height: 0.0,
        };
        let patch = NotePatch {
            body: Some("수정".into()),
            color: Some(StickyColor::Rose.into()),
            always_on_top: Some(true),
            is_open: Some(false),
            bounds: Some(bounds),
        };
        let later = NOW + time::Duration::nanoseconds(1);
        let saved = repo.update(note.id, &patch, later).unwrap();
        assert_eq!(saved.bounds, bounds.sanitized());
        assert_eq!((saved.created_at, saved.updated_at), (NOW, later));
        assert_eq!(saved.color, StickyColor::Rose);
        assert_eq!(saved.body, "수정");
        assert!(saved.always_on_top && !saved.is_open);
        assert_eq!(
            repo.update(note.id, &NotePatch::default(), later).unwrap(),
            saved
        );
        assert_eq!(repo.get(note.id).unwrap(), Some(saved));
    }

    #[test]
    fn soft_delete_restore_and_purge_update_search_results() {
        let created = NOW;
        let deleted = NOW + time::Duration::seconds(1);
        let restored = NOW + time::Duration::seconds(2);
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("주간회의록", StickyColor::Sky, created);
        repo.create(&note).unwrap();
        let id = note.id;
        repo.soft_delete(id, deleted).unwrap();
        assert_eq!(search(&repo, "회의록"), Vec::<Note>::new());
        let deleted_note = repo.get(id).unwrap().unwrap();
        assert_eq!(deleted_note.deleted_at, Some(deleted));
        assert_eq!(deleted_note.updated_at, deleted);
        assert!(!deleted_note.is_open);
        let filter = NoteFilter {
            include_deleted: true,
            search: "회의록".into(),
            ..NoteFilter::default()
        };
        assert_eq!(repo.list(&filter).unwrap(), [deleted_note]);
        let restored_note = repo.restore(id, restored).unwrap();
        assert_eq!(restored_note.deleted_at, None);
        assert!(restored_note.is_open);
        assert_eq!(restored_note.updated_at, restored);
        assert_eq!(restored_note.created_at, created);
        assert_eq!(
            restored_note,
            Note {
                updated_at: restored,
                ..note
            }
        );
        assert_eq!(search(&repo, "회의록"), [restored_note]);
        repo.purge(id).unwrap();
        assert_eq!(repo.get(id).unwrap(), None);
        let count: i64 = repo
            .conn
            .query_row(
                "SELECT count(*) FROM notes_fts WHERE notes_fts MATCH '회의록'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn update_cannot_reopen_a_deleted_note() {
        let (repo, note) = repo_with_note("원본", StickyColor::Mint);
        repo.soft_delete(note.id, NOW).unwrap();
        let patch = NotePatch {
            body: Some("수정".into()),
            is_open: Some(true),
            ..NotePatch::default()
        };
        let later = NOW + time::Duration::seconds(1);
        assert!(matches!(
            repo.update(note.id, &patch, later),
            Err(StorageError::InvalidNoteState(id)) if id == note.id
        ));
        let saved = repo.get(note.id).unwrap().unwrap();
        assert_eq!(saved.deleted_at, Some(NOW));
        assert!(!saved.is_open);
        assert_eq!(saved.body, note.body);
        assert_eq!(saved.updated_at, NOW);
    }

    #[test]
    fn repeated_soft_delete_preserves_the_original_deletion_time() {
        let (repo, note) = repo_with_note("원본", StickyColor::Mint);
        repo.soft_delete(note.id, NOW).unwrap();
        let later = NOW + time::Duration::seconds(1);
        assert!(matches!(
            repo.soft_delete(note.id, later),
            Err(StorageError::InvalidNoteState(id)) if id == note.id
        ));
        assert_eq!(repo.get(note.id).unwrap().unwrap().deleted_at, Some(NOW));
    }

    #[test]
    fn restore_cannot_reopen_a_closed_active_note() {
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let mut note = Note::new("원본", StickyColor::Mint, NOW);
        note.is_open = false;
        repo.create(&note).unwrap();
        let later = NOW + time::Duration::seconds(1);
        assert!(matches!(
            repo.restore(note.id, later),
            Err(StorageError::InvalidNoteState(id)) if id == note.id
        ));
        assert_eq!(repo.get(note.id).unwrap(), Some(note));
    }

    #[test]
    fn missing_notes_return_the_requested_id() {
        let (repo, protected) = repo_with_note("보존할 메모", StickyColor::Mint);
        let missing = NoteId::new();
        let later = NOW + time::Duration::seconds(1);
        let patch = NotePatch {
            body: Some("수정".into()),
            ..NotePatch::default()
        };
        let assert_missing = |result: Result<(), StorageError>| {
            assert!(matches!(result, Err(StorageError::NoteNotFound(id)) if id == missing));
            assert_eq!(repo.get(protected.id).unwrap().as_ref(), Some(&protected));
        };
        assert_missing(repo.update(missing, &patch, later).map(drop));
        assert_missing(repo.soft_delete(missing, later));
        assert_missing(repo.restore(missing, later).map(drop));
        assert_missing(repo.purge(missing));
    }

    #[test]
    fn trigram_matches_korean_substrings_and_literal_syntax_after_update() {
        let (repo, note) = repo_with_note("주간회의록정리", StickyColor::Mint);
        assert_eq!(
            search(&repo, "  회의록 ").as_slice(),
            std::slice::from_ref(&note)
        );
        let patch = NotePatch {
            body: Some("새프로젝트명 \"*()".into()),
            ..NotePatch::default()
        };
        let updated = repo.update(note.id, &patch, NOW).unwrap();
        assert_eq!(search(&repo, "회의록"), Vec::<Note>::new());
        for query in ["프로젝트", "\"*()"] {
            assert_eq!(
                search(&repo, query).as_slice(),
                std::slice::from_ref(&updated)
            );
        }
    }

    #[test]
    fn short_search_matches_wildcards_literally() {
        let (repo, note) = repo_with_note("내일메모장 %_\\", StickyColor::Sky);
        repo.create(&Note::new("기타", StickyColor::Sky, NOW))
            .unwrap();
        for query in ["메모", "일", "%", "_", "\\"] {
            assert_eq!(search(&repo, query).as_slice(), std::slice::from_ref(&note));
        }
    }

    #[test]
    fn filters_combine_and_order_by_time_then_id() {
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let first = Note::with_id(
            "00000000-0000-7000-8000-000000000002".parse().unwrap(),
            "회의록",
            StickyColor::Mint,
            NOW,
        );
        let mut second = Note::with_id(
            "00000000-0000-7000-8000-000000000003".parse().unwrap(),
            "회의록",
            StickyColor::Mint,
            NOW,
        );
        second.is_open = false;
        let third = Note::with_id(
            "00000000-0000-7000-8000-000000000001".parse().unwrap(),
            "회의록",
            StickyColor::Sky,
            NOW + time::Duration::nanoseconds(1),
        );
        for note in [&first, &second, &third] {
            repo.create(note).unwrap();
        }
        assert_eq!(search(&repo, "  "), [third, second, first.clone()]);
        let filter = NoteFilter {
            only_open: true,
            color: Some(StickyColor::Mint.into()),
            search: "회의록".into(),
            include_deleted: false,
        };
        assert_eq!(repo.list(&filter).unwrap(), [first]);
    }

    #[test]
    fn file_open_rejects_non_wal_mode() {
        assert!(matches!(
            SqliteNoteRepository::open(Path::new(":memory:")),
            Err(StorageError::UnexpectedJournalMode { expected: "wal", actual })
                if actual == "memory"
        ));
    }

    #[test]
    fn duplicate_id_preserves_original_and_index() {
        let (repo, note) = repo_with_note("original", StickyColor::Sky);
        let mut duplicate = note.clone();
        duplicate.body = "replacement".into();
        assert!(matches!(
            repo.create(&duplicate),
            Err(StorageError::Sqlite(_))
        ));
        assert_eq!(repo.get(note.id).unwrap(), Some(note.clone()));
        assert_eq!(search(&repo, "original"), [note]);
        assert_eq!(search(&repo, "replacement"), Vec::<Note>::new());
    }

    #[test]
    fn metadata_updates_keep_body_indexed() {
        let (repo, note) = repo_with_note("회의록", StickyColor::Mint);
        let patch = NotePatch {
            color: Some(StickyColor::Rose.into()),
            bounds: Some(WindowBounds {
                x: Some(42.0),
                ..note.bounds
            }),
            ..NotePatch::default()
        };
        let saved = repo.update(note.id, &patch, NOW).unwrap();
        assert_eq!(search(&repo, "회의록"), [saved]);
    }

    #[test]
    fn search_treats_sql_and_fts_syntax_as_literal_text() {
        let sql = "' OR 1=1 --";
        let (repo, note) = repo_with_note(
            format!("AND OR NOT NEAR a:b a-b \"\" {sql}"),
            StickyColor::Mint,
        );
        repo.create(&Note::new("기타", StickyColor::Sky, NOW))
            .unwrap();
        for query in [
            sql, "AND", "OR", "NOT", "NEAR", ":", "-", "\"\"", "a:b", "a-b", "\"\" '",
        ] {
            assert_eq!(search(&repo, query).as_slice(), std::slice::from_ref(&note));
        }
    }

    #[test]
    fn unicode_search_matches_across_query_lengths() {
        let (repo, note) = repo_with_note("ÄBCdef", StickyColor::Mint);
        for query in ["ä", "äb", "äbc"] {
            assert_eq!(search(&repo, query).as_slice(), std::slice::from_ref(&note));
        }
    }

    #[test]
    fn unicode_lowercase_matching_is_consistent_with_and_without_nul() {
        for prefix in ["", "앞\0"] {
            let (repo, note) = repo_with_note(format!("{prefix}ſun İST"), StickyColor::Mint);
            // FTS5는 긴 s(ſ)를 s와 동일하게 처리하지만 소문자 변환은 둘을 구별합니다.
            for query in ["su", "sun"] {
                assert_eq!(search(&repo, query), Vec::<Note>::new());
            }
            for query in ["ſu", "ſun", "i\u{307}", "i\u{307}st", "İST"] {
                assert_eq!(search(&repo, query).as_slice(), std::slice::from_ref(&note));
            }
        }
    }

    #[test]
    fn search_preserves_nul_boundaries() {
        let (repo, note) = repo_with_note("ab\0cd", StickyColor::Mint);
        let plain = Note::new("abc", StickyColor::Sky, NOW);
        repo.create(&plain).unwrap();
        for query in ["\0", "\0cd", "b\0c", "ab\0", "AB\0CD"] {
            assert_eq!(search(&repo, query).as_slice(), std::slice::from_ref(&note));
        }
        assert_eq!(search(&repo, "abc"), [plain]);
        assert_eq!(search(&repo, "abc\0"), Vec::<Note>::new());
        repo.soft_delete(note.id, NOW).unwrap();
        assert_eq!(search(&repo, "\0"), Vec::<Note>::new());
    }

    #[test]
    fn failed_update_statement_preserves_note_and_fts_index() {
        let (repo, note) = repo_with_note("original", StickyColor::Mint);
        repo.conn
            .execute_batch(
                "CREATE TRIGGER fail_update BEFORE UPDATE ON notes
                 BEGIN SELECT RAISE(ABORT, 'write failed'); END;",
            )
            .unwrap();
        let patch = NotePatch {
            body: Some("replacement".into()),
            ..NotePatch::default()
        };
        assert!(matches!(
            repo.update(note.id, &patch, NOW + time::Duration::seconds(1)),
            Err(StorageError::Sqlite(_))
        ));
        assert_eq!(repo.get(note.id).unwrap().as_ref(), Some(&note));
        assert_eq!(search(&repo, "original"), [note]);
        assert_eq!(search(&repo, "replacement"), Vec::<Note>::new());
    }

    #[test]
    fn failed_row_conversion_rolls_back_update_and_restore() {
        let (repo, note) = repo_with_note("original", StickyColor::Mint);
        let later = NOW + time::Duration::seconds(1);
        let set_created = |value: &str| {
            repo.conn
                .execute("UPDATE notes SET created_at = ?", [value])
                .unwrap();
        };
        let valid = format_timestamp(NOW).unwrap();
        set_created("bad");
        let patch = NotePatch {
            body: Some("replacement".into()),
            ..NotePatch::default()
        };
        assert!(matches!(
            repo.update(note.id, &patch, later),
            Err(StorageError::InvalidTimestamp { .. })
        ));
        set_created(&valid);
        assert_eq!(
            search(&repo, "original").as_slice(),
            std::slice::from_ref(&note)
        );
        assert_eq!(search(&repo, "replacement"), Vec::<Note>::new());

        repo.soft_delete(note.id, NOW).unwrap();
        let deleted = repo.get(note.id).unwrap();
        set_created("bad");
        assert!(matches!(
            repo.restore(note.id, later),
            Err(StorageError::InvalidTimestamp { .. })
        ));
        set_created(&valid);
        assert_eq!(repo.get(note.id).unwrap(), deleted);
    }

    #[test]
    fn invalid_stored_timestamp_is_reported() {
        let (repo, note) = repo_with_note("", StickyColor::Mint);
        repo.conn
            .execute("UPDATE notes SET updated_at = 'bad'", [])
            .unwrap();
        assert!(
            matches!(repo.get(note.id), Err(StorageError::InvalidTimestamp { value, reason })
                if value == "bad" && !reason.is_empty())
        );
    }
}
