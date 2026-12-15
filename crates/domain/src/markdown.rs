//! 마크다운 본문에서 제목과 미리보기를 추출하고 체크리스트를 집계하거나 변경합니다.

mod parser;

use std::ops::Range;

use crate::DomainError;
use parser::{checklist_lines, marker_state};

/// 체크리스트의 전체 항목 수와 완료한 항목 수를 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ChecklistStats {
    /// 코드 블록을 제외한 전체 체크리스트 항목 수를 나타냅니다.
    pub total: usize,
    /// 전체 항목 중 완료한 항목 수를 나타냅니다.
    pub completed: usize,
}

fn summarize(text: &str, limit: usize) -> String {
    let mut summary = text
        .split_whitespace()
        .flat_map(|word| word.chars().chain([' ']))
        .take(limit)
        .collect::<String>();
    let trimmed_len = summary.trim_end().len();
    summary.truncate(trimmed_len);
    summary
}

/// 첫 번째 비어 있지 않은 줄에서 마크다운 접두어를 제거하고 최대 48자의 제목을 추출합니다.
pub fn derive_title(body: &str) -> String {
    let line = body.trim_start().lines().next().unwrap_or_default();
    let text = if let Some((start, _)) = checklist_lines(line).next().flatten() {
        &line[start + 3..]
    } else if let Some(text) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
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

/// 제목 줄 다음의 내용을 최대 `max_chars`자로 요약합니다.
pub fn derive_preview(body: &str, max_chars: usize) -> String {
    body.trim_start()
        .split_once('\n')
        .map_or_else(String::new, |(_, rest)| summarize(rest, max_chars))
}

/// 코드 블록을 제외한 체크리스트 항목 수와 완료한 항목 수를 집계합니다.
pub fn checklist_stats(body: &str) -> ChecklistStats {
    let mut stats = ChecklistStats::default();
    for (_, checked) in checklist_lines(body).flatten() {
        stats.total += 1;
        stats.completed += usize::from(checked);
    }
    stats
}

/// 지정한 UTF-8 바이트 범위의 체크박스를 `checked` 상태로 변경한 본문을 반환합니다.
///
/// # Errors
///
/// 범위가 유효하지 않거나 체크박스 마커와 정확히 일치하지 않으면
/// [`DomainError::InvalidTaskMarkerRange`]를 반환합니다.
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

/// CRLF와 들여쓰기를 보존하면서 0부터 세는 줄 번호에 해당하는 체크박스 상태를 반전합니다.
/// 코드 블록 내부이거나 체크리스트 항목이 없는 줄이면 `None`을 반환합니다.
pub fn toggle_checklist_line(body: &str, line_index: usize) -> Option<String> {
    let (start, checked) = checklist_lines(body).nth(line_index)??;
    apply_task_toggle(body, start..start + 3, !checked).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_strips_only_markdown_prefixes() {
        for prefix in ["# ", "## ", "- ", "* ", "- [x] ", "* [ ] ", "> 1) [X] "] {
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
        assert_eq!(derive_preview(body, 3), "한글");
        assert_eq!(derive_preview(body, 4), "한글 🙂");
        assert_eq!(derive_preview(body, 0), "");
        assert_eq!(derive_preview("제목", 30), "");
    }

    #[test]
    fn stats_and_line_toggle_share_task_rules() {
        assert_eq!(checklist_stats("일반 문장"), ChecklistStats::default());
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
    fn gfm_tasks_share_marker_offsets_with_preview_toggles() {
        for (prefix, marker, suffix, checked) in [
            ("+ ", "[ ]", " 할 일", false),
            ("+ ", "[x]", " 완료", true),
            ("1. ", "[x]", " 완료", true),
            ("2) ", "[X]", "\t완료", true),
            ("> - ", "[ ]", " 인용", false),
            ("   > >   + ", "[x]", "", true),
            (">>123456789)  ", "[ ]", "", false),
        ] {
            let before = format!("한글 🙂\r\n\r\n{prefix}");
            let body = format!("{before}{marker}{suffix}\r\n");
            let replacement = if checked { "[ ]" } else { "[x]" };
            let expected = format!("{before}{replacement}{suffix}\r\n");
            assert_eq!(
                checklist_stats(&body),
                ChecklistStats {
                    total: 1,
                    completed: usize::from(checked),
                },
                "{body:?}"
            );
            let range = before.len()..before.len() + marker.len();
            assert_eq!(apply_task_toggle(&body, range, !checked).unwrap(), expected);
            assert_eq!(toggle_checklist_line(&body, 2), Some(expected));
        }
    }

    #[test]
    fn fenced_tasks_are_ignored_and_korean_crlf_offsets_are_preserved() {
        for marker in ["```", "~~~"] {
            let body = format!(
                "한글\r\n   {marker}md\r\n- [ ] 예시\r\n- [x] 완료\r\n {marker} \t\r\n  - [ ] 실제\r\n"
            );
            assert_eq!(
                checklist_stats(&body),
                ChecklistStats {
                    total: 1,
                    completed: 0,
                }
            );
            for index in [2, 3] {
                assert_eq!(toggle_checklist_line(&body, index), None);
            }
            assert_eq!(
                toggle_checklist_line(&body, 5),
                Some(body.replace("[ ] 실제", "[x] 실제"))
            );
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
