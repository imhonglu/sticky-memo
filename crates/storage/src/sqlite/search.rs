//! 필터와 FTS5로 검색 후보를 좁힌 뒤 메모 원문과 대조합니다.

use std::borrow::Cow;

use rusqlite::Connection;

use sticky_memo_domain::{Note, NoteFilter};

use super::row::read_note;
use crate::error::StorageError;

/// 필터에 맞는 후보를 조회하고 본문에 검색어가 포함된 메모만 반환합니다.
pub(super) fn list(conn: &Connection, filter: &NoteFilter) -> Result<Vec<Note>, StorageError> {
    let needle = filter.search.trim().to_lowercase();
    let mut sql = String::from("SELECT notes.* FROM notes WHERE 1");
    let mut values: Vec<Cow<'_, str>> = Vec::new();
    if !filter.include_deleted {
        sql.push_str(" AND deleted_at IS NULL");
    }
    if filter.only_open {
        sql.push_str(" AND is_open = 1");
    }
    if let Some(color) = filter.color {
        sql.push_str(" AND color = ?");
        values.push(Cow::Borrowed(color.as_str()));
    }
    if let Some(phrase) = trigram_phrase(&needle) {
        sql.push_str(" AND rowid IN (SELECT rowid FROM notes_fts WHERE notes_fts MATCH ?)");
        values.push(Cow::Owned(phrase));
    }
    sql.push_str(" ORDER BY updated_at DESC, id DESC");
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(rusqlite::params_from_iter(values))?;
    let mut notes = Vec::new();
    while let Some(row) = rows.next()? {
        let note = read_note(row)?;
        // FTS5가 대소문자를 접거나 NUL을 건너뛰어 찾은 후보도 원문과 대조합니다.
        if needle.is_empty() || note.body.to_lowercase().contains(&needle) {
            notes.push(note);
        }
    }
    Ok(notes)
}

fn trigram_phrase(needle: &str) -> Option<String> {
    if needle.contains('\0') || needle.chars().nth(2).is_none() {
        return None;
    }
    // SQLite와 Rust의 유니코드 매핑 차이와 İ의 소문자 확장(i + 결합점)으로 인한 누락을 방지합니다.
    // https://sqlite.org/fts5.html#the_trigram_tokenizer
    if needle.contains(|c: char| !c.is_ascii() && (c.is_lowercase() || c == '\u{307}')) {
        return None;
    }
    Some(format!("\"{}\"", needle.replace('"', "\"\"")))
}
