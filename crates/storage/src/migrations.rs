//! 기존 메모와 검색 색인을 유지하면서 저장소 스키마를 순서대로 갱신합니다.

use rusqlite::{Connection, TransactionBehavior};

use crate::error::StorageError;

const CURRENT_SCHEMA_VERSION: i64 = 3;

/// 지원하는 스키마 버전까지 마이그레이션합니다.
///
/// # Errors
///
/// 지원하지 않는 버전이거나 SQL 실행에 실패하면 오류를 반환합니다.
pub(crate) fn run_migrations(conn: &mut Connection) -> Result<(), StorageError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.pragma_query_one(None, "user_version")?;
    match version {
        0..=2 => {
            if version == 0 {
                tx.execute_batch(V1)?;
            }
            if version < 2 {
                tx.execute_batch(V2)?;
            }
            tx.execute_batch(V3)?;
            tx.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)?;
        }
        CURRENT_SCHEMA_VERSION => {}
        found => {
            return Err(StorageError::UnsupportedSchemaVersion {
                found,
                supported: CURRENT_SCHEMA_VERSION,
            });
        }
    }
    tx.commit()?;
    Ok(())
}

// 외부 콘텐츠 색인은 변경 전 본문으로 기존 항목을 삭제합니다.
// https://sqlite.org/fts5.html#external_content_tables
const V1: &str = "
CREATE TABLE notes (
    id TEXT PRIMARY KEY NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    color TEXT NOT NULL DEFAULT 'yellow',
    always_on_top INTEGER NOT NULL DEFAULT 0,
    is_open INTEGER NOT NULL DEFAULT 1,
    pos_x REAL,
    pos_y REAL,
    width REAL NOT NULL DEFAULT 320.0,
    height REAL NOT NULL DEFAULT 360.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);
CREATE INDEX idx_notes_active_updated ON notes (deleted_at, updated_at DESC);
CREATE VIRTUAL TABLE notes_fts USING fts5(
    body, content='notes', content_rowid='rowid', tokenize='trigram'
);
CREATE TRIGGER notes_ai AFTER INSERT ON notes BEGIN
    INSERT INTO notes_fts(rowid, body) VALUES (new.rowid, new.body);
END;
CREATE TRIGGER notes_ad AFTER DELETE ON notes BEGIN
    INSERT INTO notes_fts(notes_fts, rowid, body) VALUES ('delete', old.rowid, old.body);
END;
CREATE TRIGGER notes_au AFTER UPDATE ON notes
WHEN old.body IS NOT new.body OR old.rowid != new.rowid BEGIN
    INSERT INTO notes_fts(notes_fts, rowid, body) VALUES ('delete', old.rowid, old.body);
    INSERT INTO notes_fts(rowid, body) VALUES (new.rowid, new.body);
END;
";

const V2: &str = "
CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
";

const V3: &str = "
CREATE TABLE IF NOT EXISTS color_presets (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    background_rgb INTEGER NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_color_presets_order
    ON color_presets (sort_order ASC, created_at ASC);
";

#[cfg(test)]
mod tests {
    use time::OffsetDateTime;

    use sticky_memo_domain::{AppSettings, BodyFontSize, CustomColorPreset, Note, StickyColor};

    use super::*;
    use crate::{
        ColorPresetRepository, NoteRepository, SettingsRepository, SqliteNoteRepository,
        test_temp_dir::TestTempDir,
    };

    #[test]
    fn unsupported_versions_preserve_version_schema_and_data() {
        for version in [CURRENT_SCHEMA_VERSION + 1, -1] {
            let mut conn = Connection::open_in_memory().unwrap();
            conn.execute_batch("CREATE TABLE existing(x); INSERT INTO existing VALUES (42);")
                .unwrap();
            conn.pragma_update(None, "user_version", version).unwrap();
            assert!(matches!(
                run_migrations(&mut conn),
                Err(StorageError::UnsupportedSchemaVersion {
                    found,
                    supported: CURRENT_SCHEMA_VERSION
                }) if found == version
            ));
            assert_eq!(
                conn.pragma_query_one::<i64>(None, "user_version").unwrap(),
                version
            );
            for (sql, expected) in [
                ("SELECT x FROM existing", 42),
                ("SELECT count(*) FROM sqlite_schema", 1),
            ] {
                assert_eq!(
                    conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap(),
                    expected
                );
            }
        }
    }

    fn create_v1_with_note(conn: &Connection) -> Result<Note, StorageError> {
        conn.execute_batch(V1)?;
        conn.pragma_update(None, "user_version", 1)?;
        let note = Note::new(
            "주간 회의록 정리",
            StickyColor::Mint,
            OffsetDateTime::UNIX_EPOCH,
        );
        conn.execute(
            "INSERT INTO notes(id, body, color, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            rusqlite::params![
                note.id.to_string(),
                note.body,
                note.color.to_storage_string(),
                "1970-01-01T00:00:00Z"
            ],
        )?;

        Ok(note)
    }

    fn migrate_and_check_index(conn: &mut Connection, note: &Note) -> Result<(), StorageError> {
        run_migrations(conn)?;
        assert_eq!(conn.pragma_query_one::<i64>(None, "user_version")?, 3);
        let indexed_id: String = conn.query_row(
            "SELECT notes.id FROM notes JOIN notes_fts ON notes.rowid = notes_fts.rowid
             WHERE notes_fts MATCH '회의록'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(indexed_id, note.id.to_string());
        Ok(())
    }

    #[test]
    fn v1_upgrade_preserves_notes_and_fts_and_supports_settings() -> Result<(), StorageError> {
        let dir = TestTempDir::new();
        let path = dir.path().join("v1.sqlite");
        let mut conn = Connection::open(&path)?;
        let note = create_v1_with_note(&conn)?;
        migrate_and_check_index(&mut conn, &note)?;
        drop(conn);

        let repo = SqliteNoteRepository::open(&path)?;
        assert_eq!(repo.get(note.id)?, Some(note));
        assert_eq!(repo.load_settings()?, AppSettings::default());
        let settings = AppSettings::default().with_body_font_size(BodyFontSize::Large);
        repo.save_settings(&settings)?;
        assert_eq!(repo.load_settings()?, settings);
        Ok(())
    }

    #[test]
    fn v2_upgrade_preserves_data_and_supports_presets() -> Result<(), StorageError> {
        let dir = TestTempDir::new();
        let path = dir.path().join("v2.sqlite");
        let mut conn = Connection::open(&path)?;
        let note = create_v1_with_note(&conn)?;
        conn.execute_batch(V2)?;
        conn.pragma_update(None, "user_version", 2)?;
        conn.execute(
            "INSERT INTO app_settings(key, value) VALUES
             ('font.body_family', '맑은 고딕'), ('font.body_size', '18')",
            [],
        )?;
        migrate_and_check_index(&mut conn, &note)?;
        drop(conn);

        let repo = SqliteNoteRepository::open(&path)?;
        assert_eq!(repo.get(note.id)?, Some(note));
        let settings = AppSettings::default()
            .with_body_font_family(Some("맑은 고딕"))
            .with_body_font_size(BodyFontSize::ExtraLarge);
        assert_eq!(repo.load_settings()?, settings);
        let preset =
            CustomColorPreset::new("바다", 0x12_34_AB, 1, OffsetDateTime::UNIX_EPOCH).unwrap();
        repo.upsert_color_preset(&preset)?;
        drop(repo);
        assert_eq!(
            SqliteNoteRepository::open(&path)?.list_color_presets()?,
            [preset]
        );
        Ok(())
    }

    #[test]
    fn rerunning_preserves_indexed_notes() {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO notes(id,body,created_at,updated_at) VALUES ('a','회의록','','')",
            [],
        )
        .unwrap();
        run_migrations(&mut conn).unwrap();
        assert_eq!(
            conn.pragma_query_one::<i64>(None, "user_version").unwrap(),
            CURRENT_SCHEMA_VERSION
        );
        let count: i64 = conn
            .query_row(
                "SELECT count(*) FROM notes_fts WHERE notes_fts MATCH '회의록'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
}
