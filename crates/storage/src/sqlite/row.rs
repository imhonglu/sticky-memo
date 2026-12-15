//! `SQLite` 행을 메모로 복원하고 저장 시각을 RFC 3339 형식으로 변환합니다.

use rusqlite::Row;
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

use sticky_memo_domain::{Note, WindowBounds};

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
    let mut text = utc
        .format(&Rfc3339)
        .map_err(|err| StorageError::InvalidTimestamp {
            value: value.to_string(),
            reason: err.to_string(),
        })?;
    text.truncate(19);
    Ok(format!("{text}.{:09}Z", utc.nanosecond()))
}

fn parse_timestamp(text: String) -> Result<OffsetDateTime, StorageError> {
    OffsetDateTime::parse(&text, &Rfc3339).map_err(|err| StorageError::InvalidTimestamp {
        value: text,
        reason: err.to_string(),
    })
}

/// 조회하거나 변경한 행에서 메모를 복원합니다.
pub(super) fn read_note(row: &Row<'_>) -> Result<Note, StorageError> {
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
        created_at: parse_timestamp(row.get("created_at")?)?,
        updated_at: parse_timestamp(row.get("updated_at")?)?,
        deleted_at: row
            .get::<_, Option<String>>("deleted_at")?
            .map(parse_timestamp)
            .transpose()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let time = parse_timestamp(input.into()).unwrap();
            let stored = format_timestamp(time).unwrap();
            assert_eq!(stored, expected);
            assert_eq!(parse_timestamp(stored).unwrap(), time);
        }
    }

    #[test]
    fn invalid_timestamp_preserves_input_and_reason() {
        assert!(matches!(
            parse_timestamp("bad".into()),
            Err(StorageError::InvalidTimestamp { value, reason })
                if value == "bad" && !reason.is_empty()
        ));
    }
}
