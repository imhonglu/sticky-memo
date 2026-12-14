use std::{fmt, fs, path::Path};

use rusqlite::{Connection, Row, Transaction, TransactionBehavior, params};
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

use sticky_memo_domain::{Note, NoteFilter, NoteId, NotePatch, StickyColor, WindowBounds};

use crate::{
    error::StorageError, migrations::run_migrations, repository::NoteRepository, sqlite_search,
};

/// `SQLite`에 메모를 저장하고 본문 검색을 지원합니다.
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
    /// 지정한 경로의 SQLite 데이터베이스를 열거나 새로 생성합니다.
    ///
    /// # Errors
    ///
    /// 상위 디렉터리 생성, 데이터베이스 연결, WAL 설정 또는 초기화에 실패하면 [`StorageError`]를 반환합니다.
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        // WAL 전환 전에 잠금 대기 시간을 먼저 설정해 동시 연결 경합으로 실패하지 않게 합니다.
        conn.execute_batch("PRAGMA busy_timeout = 5000;")?;
        // 자동 저장 중 읽기와 쓰기를 병행하도록 WAL 적용 여부를 확인합니다.
        // https://sqlite.org/wal.html
        let actual: String = conn.query_row("PRAGMA journal_mode = WAL;", [], |row| row.get(0))?;
        if !actual.eq_ignore_ascii_case("wal") {
            return Err(StorageError::UnexpectedJournalMode {
                expected: "wal",
                actual,
            });
        }
        Self::initialize(conn)
    }

    /// 메모리에서만 유지되는 SQLite 저장소를 생성합니다.
    ///
    /// # Errors
    ///
    /// 데이터베이스 연결 또는 초기화에 실패하면 [`StorageError`]를 반환합니다.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(mut conn: Connection) -> Result<Self, StorageError> {
        conn.execute_batch(
            "PRAGMA busy_timeout = 5000;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;",
        )?;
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

fn timestamp(value: OffsetDateTime) -> Result<String, StorageError> {
    // TEXT 정렬이 시간순과 일치하도록 UTC와 고정 소수점 9자리를 사용합니다.
    let utc =
        value
            .checked_to_offset(UtcOffset::UTC)
            .ok_or_else(|| StorageError::InvalidTimestamp {
                value: value.to_string(),
                reason: "UTC 변환 범위를 벗어났습니다".into(),
            })?;
    let mut text = utc
        .format(&Rfc3339)
        .map_err(|err| StorageError::InvalidTimestamp {
            value: value.to_string(),
            reason: err.to_string(),
        })?;
    text.truncate(19);
    Ok(format!("{text}.{:09}Z", utc.nanosecond()))
}

fn parse_time(text: String) -> Result<OffsetDateTime, StorageError> {
    OffsetDateTime::parse(&text, &Rfc3339).map_err(|err| StorageError::InvalidTimestamp {
        value: text,
        reason: err.to_string(),
    })
}

fn read_note(row: &Row<'_>) -> Result<Note, StorageError> {
    Ok(Note {
        id: row.get::<_, String>("id")?.parse()?,
        body: row.get("body")?,
        color: row.get::<_, String>("color")?.parse()?,
        always_on_top: row.get("always_on_top")?,
        is_open: row.get("is_open")?,
        bounds: WindowBounds {
            x: row.get("pos_x")?,
            y: row.get("pos_y")?,
            width: row.get("width")?,
            height: row.get("height")?,
        },
        created_at: parse_time(row.get("created_at")?)?,
        updated_at: parse_time(row.get("updated_at")?)?,
        deleted_at: row
            .get::<_, Option<String>>("deleted_at")?
            .map(parse_time)
            .transpose()?,
    })
}

impl NoteRepository for SqliteNoteRepository {
    fn list(&self, filter: &NoteFilter) -> Result<Vec<Note>, StorageError> {
        sqlite_search::list(&self.conn, filter, read_note)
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
                note.color.as_str(),
                note.always_on_top,
                note.is_open,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                timestamp(note.created_at)?,
                timestamp(note.updated_at)?,
                note.deleted_at.map(timestamp).transpose()?,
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
                patch.color.map(StickyColor::as_str),
                patch.always_on_top,
                patch.is_open,
                bounds.is_some(),
                bounds.and_then(|b| b.x),
                bounds.and_then(|b| b.y),
                bounds.map(|b| b.width),
                bounds.map(|b| b.height),
                timestamp(now)?,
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
            params![timestamp(now)?, id.to_string()],
            |_| Ok(()),
        )
    }

    fn restore(&self, id: NoteId, now: OffsetDateTime) -> Result<Note, StorageError> {
        self.change_returning(
            "UPDATE notes SET
            deleted_at = NULL, updated_at = ?1, is_open = 1
            WHERE id = ?2 AND deleted_at IS NOT NULL RETURNING *",
            id,
            params![timestamp(now)?, id.to_string()],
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

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn search(repo: &SqliteNoteRepository, query: &str) -> Vec<Note> {
        repo.list(&NoteFilter {
            search: query.into(),
            ..NoteFilter::default()
        })
        .unwrap()
    }

    #[test]
    fn file_database_uses_wal_and_persists_notes() {
        let dir = crate::test_temp_dir::TestTempDir::new();
        let path = dir.path().join("data/sticky-memo.sqlite");
        let repo = SqliteNoteRepository::open(&path).unwrap();
        let mode: String = repo
            .conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        for (sql, expected) in [
            ("PRAGMA synchronous", 1),
            ("PRAGMA foreign_keys", 1),
            ("PRAGMA busy_timeout", 5000),
        ] {
            assert_eq!(
                repo.conn
                    .query_row(sql, [], |row| row.get::<_, i32>(0))
                    .unwrap(),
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
            color: Some(StickyColor::Rose),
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("주간회의록", StickyColor::Sky, NOW);
        let id = note.id;
        repo.create(&note).unwrap();
        repo.soft_delete(id, NOW).unwrap();
        assert_eq!(search(&repo, "회의록"), Vec::<Note>::new());
        let deleted = repo.get(id).unwrap().unwrap();
        assert_eq!(deleted.deleted_at, Some(NOW));
        assert!(!deleted.is_open);
        let filter = NoteFilter {
            include_deleted: true,
            search: "회의록".into(),
            ..NoteFilter::default()
        };
        assert_eq!(repo.list(&filter).unwrap(), [deleted]);
        assert_eq!(repo.restore(id, NOW).unwrap(), note);
        assert_eq!(search(&repo, "회의록"), [note]);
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("원본", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("원본", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let id = NoteId::new();
        for result in [
            repo.update(id, &NotePatch::default(), NOW).map(drop),
            repo.soft_delete(id, NOW),
            repo.restore(id, NOW).map(drop),
            repo.purge(id),
        ] {
            assert!(matches!(result, Err(StorageError::NoteNotFound(found)) if found == id));
        }
    }

    #[test]
    fn trigram_matches_korean_substrings_and_literal_syntax_after_update() {
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("주간회의록정리", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("내일메모장 %_\\", StickyColor::Sky, NOW);
        repo.create(&note).unwrap();
        repo.create(&Note::new("기타", StickyColor::Sky, NOW))
            .unwrap();
        for query in ["메모", "일", "%", "_", "\\"] {
            assert_eq!(search(&repo, query).as_slice(), std::slice::from_ref(&note));
        }
    }

    #[test]
    fn filters_combine_and_order_by_time_then_id() {
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let mut first = Note::new("회의록", StickyColor::Mint, NOW);
        first.id = "00000000-0000-7000-8000-000000000001".parse().unwrap();
        let mut second = Note::new("회의록", StickyColor::Mint, NOW);
        second.is_open = false;
        let third = Note::new(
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
            color: Some(StickyColor::Mint),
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("original", StickyColor::Sky, NOW);
        repo.create(&note).unwrap();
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("회의록", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
        let patch = NotePatch {
            color: Some(StickyColor::Rose),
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let sql = "' OR 1=1 --";
        let note = Note::new(
            format!("AND OR NOT NEAR a:b a-b \"\" {sql}"),
            StickyColor::Mint,
            NOW,
        );
        repo.create(&note).unwrap();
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("ÄBCdef", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
        for query in ["ä", "äb", "äbc"] {
            assert_eq!(search(&repo, query).as_slice(), std::slice::from_ref(&note));
        }
    }

    #[test]
    fn unicode_lowercase_matching_is_consistent_with_and_without_nul() {
        for prefix in ["", "앞\0"] {
            let repo = SqliteNoteRepository::open_in_memory().unwrap();
            let note = Note::new(format!("{prefix}ſun İST"), StickyColor::Mint, NOW);
            repo.create(&note).unwrap();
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("ab\0cd", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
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
    fn failed_row_conversion_rolls_back_update_and_restore() {
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("original", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
        let later = NOW + time::Duration::seconds(1);
        let set_created = |value: &str| {
            repo.conn
                .execute("UPDATE notes SET created_at = ?", [value])
                .unwrap();
        };
        let valid = timestamp(NOW).unwrap();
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
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
        repo.conn
            .execute("UPDATE notes SET updated_at = 'bad'", [])
            .unwrap();
        assert!(
            matches!(repo.get(note.id), Err(StorageError::InvalidTimestamp { value, reason })
                if value == "bad" && !reason.is_empty())
        );
    }
}
