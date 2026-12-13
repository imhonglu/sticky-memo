use std::ops::Range;

use crate::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChecklistStats {
    pub total: usize,
    pub completed: usize,
}

fn marker_state(marker: &str) -> Option<bool> {
    match marker {
        "[ ]" => Some(false),
        "[x]" | "[X]" => Some(true),
        _ => None,
    }
}

fn bullet_text(line: &str) -> Option<&str> {
    line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
}

/// 들여쓰기를 포함한 줄 시작점 기준으로 마커의 바이트 위치를 계산한다.
fn task(line: &str) -> Option<(usize, bool)> {
    let text = bullet_text(line.trim_start())?;
    let (marker, rest) = text.split_at_checked(3)?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((line.len() - text.len(), marker_state(marker)?))
}

fn summarize(text: &str, limit: usize) -> String {
    text.split_whitespace()
        .flat_map(|word| word.chars().chain([' ']))
        .take(limit)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

pub fn derive_title(body: &str) -> String {
    let line = body.trim_start().lines().next().unwrap_or_default();
    let text = if let Some((start, _)) = task(line) {
        &line[start + 3..]
    } else if let Some(text) = bullet_text(line) {
        text
    } else {
        let rest = line.trim_start_matches('#');
        if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            rest
        } else {
            line
        }
    };
    let title = summarize(text, 48);
    if title.is_empty() {
        "제목 없는 메모".into()
    } else {
        title
    }
}

pub fn derive_preview(body: &str, max_chars: usize) -> String {
    body.trim_start()
        .split_once('\n')
        .map_or_else(String::new, |(_, rest)| summarize(rest, max_chars))
}

pub fn checklist_stats(body: &str) -> ChecklistStats {
    let mut stats = ChecklistStats {
        total: 0,
        completed: 0,
    };
    for (_, checked) in body.lines().filter_map(task) {
        stats.total += 1;
        stats.completed += usize::from(checked);
    }
    stats
}

/// 마커의 UTF-8 바이트 범위와 현재 내용을 모두 확인한 뒤 교체한다.
pub fn apply_task_toggle(
    body: &str,
    marker_range: Range<usize>,
    checked: bool,
) -> Result<String, DomainError> {
    if body
        .get(marker_range.clone())
        .and_then(marker_state)
        .is_none()
    {
        return Err(DomainError::InvalidTaskMarkerRange {
            start: marker_range.start,
            end: marker_range.end,
        });
    }
    let mut result = body.to_owned();
    result.replace_range(marker_range, if checked { "[x]" } else { "[ ]" });
    Ok(result)
}

/// 줄 번호는 0부터 시작하며 원본의 CRLF와 들여쓰기를 보존한다.
pub fn toggle_checklist_line(body: &str, line_index: usize) -> Option<String> {
    let mut offset = 0;
    for (index, line) in body.split_inclusive('\n').enumerate() {
        if index == line_index {
            let (start, checked) = task(line)?;
            let start = offset + start;
            return apply_task_toggle(body, start..start + 3, !checked).ok();
        }
        offset += line.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_strips_only_markdown_prefixes() {
        for prefix in ["# ", "## ", "- ", "* ", "- [x] ", "* [ ] "] {
            assert_eq!(
                derive_title(&format!("\n  {prefix}한글   제목\n본문")),
                "한글 제목"
            );
        }
        assert_eq!(derive_title("#태그"), "#태그");
        assert_eq!(derive_title("- [ ] "), "제목 없는 메모");
        assert_eq!(derive_title(&"한".repeat(49)), "한".repeat(48));
    }

    #[test]
    fn preview_skips_title_and_counts_unicode_scalars() {
        let body = " \r\n제목\r\n  한글\t 🙂\n다음";
        assert_eq!(derive_preview(body, 4), "한글 🙂");
        assert_eq!(derive_preview(body, 0), "");
        assert_eq!(derive_preview("제목", 30), "");
    }

    #[test]
    fn stats_and_line_toggle_share_task_rules() {
        let body = "한글\r\n  * [X] 일\r\n- [ ] 이\n* [x] 삼\n- [x]오류";
        assert_eq!(
            checklist_stats(body),
            ChecklistStats {
                total: 3,
                completed: 2
            }
        );
        assert_eq!(
            toggle_checklist_line(body, 1),
            Some(body.replace("[X]", "[ ]"))
        );
        assert_eq!(
            toggle_checklist_line(body, 2),
            Some(body.replace("[ ]", "[x]"))
        );
        for index in [0, 4, 5] {
            assert_eq!(toggle_checklist_line(body, index), None);
        }
    }

    #[test]
    fn toggle_validates_byte_boundaries_and_marker_contents() {
        let body = "한글 [ ]";
        assert_eq!(apply_task_toggle(body, 7..10, true).unwrap(), "한글 [x]");
        for range in [1..4, 0..3, 7..11, 10..10, Range { start: 7, end: 0 }] {
            assert_eq!(
                apply_task_toggle(body, range.clone(), true),
                Err(DomainError::InvalidTaskMarkerRange {
                    start: range.start,
                    end: range.end
                })
            );
        }
    }
}
