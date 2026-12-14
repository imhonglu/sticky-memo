//! 허브에서 메모의 수정 시각을 현지 날짜와 경과 시간으로 표시합니다.

use time::{OffsetDateTime, UtcOffset};

/// Windows에서는 현지 시각을 우선하고 조회 실패 시와 다른 운영체제에서는 전달받은 오프셋을 사용합니다.
pub(crate) fn local_now(offset: UtcOffset) -> OffsetDateTime {
    #[cfg(target_os = "windows")]
    if let Ok(now) = OffsetDateTime::now_local() {
        return now;
    }
    OffsetDateTime::now_utc().to_offset(offset)
}

/// 현재 시각의 시간대를 기준으로 수정 시각을 상대 시간이나 날짜로 표시합니다.
pub(crate) fn format_relative_time(updated_at: OffsetDateTime, now: OffsetDateTime) -> String {
    let elapsed = now - updated_at;
    if elapsed.is_negative() {
        return "방금 전".into();
    }
    let date = updated_at.to_offset(now.offset()).date();
    if date == now.date() {
        if elapsed.whole_minutes() == 0 {
            "방금 전".into()
        } else if elapsed.whole_hours() == 0 {
            format!("{}분 전", elapsed.whole_minutes())
        } else {
            format!("{}시간 전", elapsed.whole_hours())
        }
    } else if Some(date) == now.date().previous_day() {
        "어제".into()
    } else if date.year() == now.year() {
        format!("{}월 {}일", u8::from(date.month()), date.day())
    } else {
        format!(
            "{}.{:02}.{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        )
    }
}

#[cfg(test)]
mod tests {
    use time::{Date, Duration, Month};

    use super::*;

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn local_now_uses_the_supplied_offset() {
        let offset = UtcOffset::from_hms(5, 30, 0).unwrap();
        assert_eq!(local_now(offset).offset(), offset);
    }

    #[test]
    fn relative_time_uses_calendar_days_and_handles_clock_skew() {
        let now = Date::from_calendar_date(2026, Month::January, 4)
            .unwrap()
            .with_hms(12, 0, 0)
            .unwrap()
            .assume_utc();
        for (age, expected) in [
            (Duration::hours(-1), "방금 전"),
            (Duration::seconds(59), "방금 전"),
            (Duration::seconds(60), "1분 전"),
            (Duration::minutes(59), "59분 전"),
            (Duration::minutes(60), "1시간 전"),
            (Duration::hours(2), "2시간 전"),
            (Duration::hours(13), "어제"),
            (Duration::days(2), "1월 2일"),
            (Duration::days(365), "2025.01.04"),
        ] {
            assert_eq!(format_relative_time(now - age, now), expected);
        }
    }

    #[test]
    fn relative_time_uses_korean_midnight_even_at_new_year() {
        let korea = UtcOffset::from_hms(9, 0, 0).unwrap();
        for (month, day) in [(Month::July, 4), (Month::January, 1)] {
            let now = Date::from_calendar_date(2026, month, day)
                .unwrap()
                .with_hms(0, 10, 0)
                .unwrap()
                .assume_offset(korea);
            let updated = (now - Duration::minutes(20)).to_offset(UtcOffset::UTC);
            assert_eq!(format_relative_time(updated, now), "어제");
            let expected = if month == Month::January {
                "2025.12.30"
            } else {
                "7월 2일"
            };
            assert_eq!(
                format_relative_time(updated - Duration::days(1), now),
                expected
            );
        }
    }
}
