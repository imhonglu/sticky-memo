//! `SQLite` 행을 메모와 색상 프리셋으로 복원하고 저장 시각을 RFC 3339 형식으로 변환합니다.

use rusqlite::{
    Row,
    types::{FromSqlError, FromSqlResult, ValueRef},
};
use time::{
    OffsetDateTime, UtcOffset,
    format_description::well_known::{Iso8601, Rfc3339},
};

use sticky_memo_domain::{CustomColorPreset, DomainError, Note, WindowBounds};

use crate::error::StorageError;

/// 시각을 정렬 가능한 UTC 문자열로 변환합니다.
pub(super) fn format_timestamp(value: OffsetDateTime) -> Result<String, StorageError> {
    // TEXT 정렬이 시간순과 일치하도록 UTC와 고정 소수점 9자리를 사용합니다.
    let utc =
        value
            .checked_to_offset(UtcOffset::UTC)
            .ok_or_else(|| StorageError::InvalidTimestamp {
                value: value.to_string(),
                reason: "UTC 변환 범위를 벗어났습니다".into(),
            })?;
    utc.format(&Iso8601::DEFAULT)
        .map_err(|err| StorageError::InvalidTimestamp {
            value: value.to_string(),
            reason: err.to_string(),
        })
}

fn parse_timestamp(text: &str) -> Result<OffsetDateTime, StorageError> {
    OffsetDateTime::parse(text, &Rfc3339).map_err(|err| StorageError::InvalidTimestamp {
        value: text.to_owned(),
        reason: err.to_string(),
    })
}

// 대여한 문자열의 변환 오류에도 Row::get과 같은 열 정보를 유지합니다.
fn read_text<'row, T>(
    row: &'row Row<'_>,
    name: &str,
    read: impl FnOnce(&ValueRef<'row>) -> FromSqlResult<T>,
) -> rusqlite::Result<T> {
    let index = row.as_ref().column_index(name)?;
    let value = row.get_ref(index)?;
    read(&value).map_err(|err| match err {
        FromSqlError::InvalidType => {
            rusqlite::Error::InvalidColumnType(index, name.into(), value.data_type())
        }
        FromSqlError::Utf8Error(err) => rusqlite::Error::Utf8Error(index, err),
        _ => err.into(),
    })
}

/// 프리셋 생성자가 상위 비트를 제거하기 전에 24비트 RGB 범위를 검증합니다.
pub(super) fn checked_rgb(value: i64) -> Result<u32, DomainError> {
    u32::try_from(value)
        .ok()
        .filter(|&rgb| rgb <= 0x00FF_FFFF)
        .ok_or_else(|| DomainError::InvalidColor(value.to_string()))
}

/// 저장된 식별자, 이름, 배경색, 생성 시각을 검증해 색상 프리셋을 복원합니다.
pub(super) fn read_color_preset(row: &Row<'_>) -> Result<CustomColorPreset, StorageError> {
    let name = read_text(row, "name", ValueRef::as_str)?;
    CustomColorPreset::with_id(
        read_text(row, "id", ValueRef::as_str)?.parse()?,
        name,
        checked_rgb(row.get("background_rgb")?)?,
        row.get("sort_order")?,
        parse_timestamp(read_text(row, "created_at", ValueRef::as_str)?)?,
    )
    .map_err(|_| StorageError::Domain(DomainError::InvalidColor(name.to_owned())))
}

/// 조회하거나 변경한 행에서 메모를 복원합니다.
pub(super) fn read_note(row: &Row<'_>) -> Result<Note, StorageError> {
    Ok(Note {
        id: read_text(row, "id", ValueRef::as_str)?.parse()?,
        body: row.get("body")?,
        color: read_text(row, "color", ValueRef::as_str)?.parse()?,
        always_on_top: row.get("always_on_top")?,
        is_open: row.get("is_open")?,
        bounds: WindowBounds {
            x: row.get("pos_x")?,
            y: row.get("pos_y")?,
            width: row.get("width")?,
            height: row.get("height")?,
        },
        created_at: parse_timestamp(read_text(row, "created_at", ValueRef::as_str)?)?,
        updated_at: parse_timestamp(read_text(row, "updated_at", ValueRef::as_str)?)?,
        deleted_at: read_text(row, "deleted_at", ValueRef::as_str_or_null)?
            .map(parse_timestamp)
            .transpose()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borrowed_text_preserves_column_errors() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        let mut stmt = conn
            .prepare("SELECT x'00' AS color, CAST(x'FF' AS TEXT) AS deleted_at")
            .unwrap();
        let mut rows = stmt.query([]).unwrap();
        let row = rows.next().unwrap().unwrap();
        assert!(matches!(
            read_text(row, "color", ValueRef::as_str),
            Err(rusqlite::Error::InvalidColumnType(0, name, rusqlite::types::Type::Blob))
                if name == "color"
        ));
        assert!(matches!(
            read_text(row, "deleted_at", ValueRef::as_str_or_null),
            Err(rusqlite::Error::Utf8Error(1, _))
        ));
    }

    #[test]
    fn timestamps_round_trip_with_fixed_utc_precision() {
        for (input, expected) in [
            (
                "1970-01-01T09:00:00+09:00",
                "1970-01-01T00:00:00.000000000Z",
            ),
            (
                "1969-12-31T23:00:00.000000001-01:00",
                "1970-01-01T00:00:00.000000001Z",
            ),
        ] {
            let time = parse_timestamp(input).unwrap();
            let stored = format_timestamp(time).unwrap();
            assert_eq!(stored, expected);
            assert_eq!(parse_timestamp(&stored).unwrap(), time);
        }
    }

    #[test]
    fn invalid_timestamp_preserves_input_and_reason() {
        assert!(matches!(
            parse_timestamp("bad"),
            Err(StorageError::InvalidTimestamp { value, reason })
                if value == "bad" && !reason.is_empty()
        ));
    }
}
