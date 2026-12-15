use rusqlite::{Connection, TransactionBehavior};

use crate::error::StorageError;

const CURRENT_SCHEMA_VERSION: i64 = 1;

/// 지원하는 스키마 버전까지 마이그레이션합니다.
///
/// # Errors
///
/// 지원하지 않는 버전이거나 SQL 실행에 실패하면 오류를 반환합니다.
pub(crate) fn run_migrations(conn: &mut Connection) -> Result<(), StorageError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.pragma_query_one(None, "user_version")?;
    match version {
        0 => {
            tx.execute_batch(V1)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_versions_preserve_version_schema_and_data() {
        for version in [2_i64, -1] {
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
            1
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
