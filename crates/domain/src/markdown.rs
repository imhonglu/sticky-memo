use std::ops::Range;

use crate::DomainError;

/// 체크리스트의 전체 항목 수와 완료한 항목 수를 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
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

/// 들여쓰기를 포함한 줄 시작점 기준으로 마커의 바이트 위치를 계산합니다.
fn task(line: &str) -> Option<(usize, bool)> {
    let text = bullet_text(line.trim_start())?;
    let (marker, rest) = text.split_at_checked(3)?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((line.len() - text.len(), marker_state(marker)?))
}

/// 펜스의 문자와 길이, 펜스 뒤에 남은 문자열을 반환합니다.
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let marker = line.chars().next()?;
    if !matches!(marker, '`' | '~') {
        return None;
    }
    let rest = line.trim_start_matches(marker);
    let length = line.len() - rest.len();
    (length >= 3).then_some((marker, length, rest))
}

/// 원래 줄 번호를 유지하면서 코드 밖의 체크박스만 본문 기준 바이트 위치와 함께 반환합니다.
fn checklist_lines(body: &str) -> impl Iterator<Item = Option<(usize, bool)>> + '_ {
    let mut open_fence = None;
    let mut offset = 0;
    body.split_inclusive('\n').map(move |raw| {
        let line_start = offset;
        offset += raw.len();
        let line = raw.trim_end_matches(['\r', '\n']);
        let text = line.trim_start_matches(' ');
        if line.len() - text.len() >= 4 || text.starts_with('\t') {
            return None;
        }

        if let Some((marker, length, rest)) = fence(text) {
            match open_fence {
                None if marker != '`' || !rest.contains('`') => {
                    open_fence = Some((marker, length));
                }
                Some((opening, minimum))
                    if marker == opening
                        && length >= minimum
                        && rest.trim_matches([' ', '\t']).is_empty() =>
                {
                    open_fence = None;
                }
                _ => {}
            }
            return None;
        }
        if open_fence.is_some() {
            return None;
        }
        let (start, checked) = task(line)?;
        Some((line_start + start, checked))
    })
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
    fn only_a_matching_fence_of_sufficient_length_closes_code() {
        let body = "````\n```\n- [ ] 가\n~~~~\n- [x] 나\n```` text\n- [ ] 다\n`````\n- [x] 실제";
        assert_eq!(
            checklist_stats(body),
            ChecklistStats {
                total: 1,
                completed: 1,
            }
        );
        for index in [2, 4, 6] {
            assert_eq!(toggle_checklist_line(body, index), None);
        }
        assert_eq!(
            toggle_checklist_line(body, 8),
            Some(body.replace("[x] 실제", "[ ] 실제"))
        );
    }

    #[test]
    fn indented_code_and_unclosed_fences_hide_tasks() {
        let body = "    - [ ] 예시\n    ```\n   - [x] 실제\n~~~\n    ~~~\n- [ ] 끝";
        assert_eq!(
            checklist_stats(body),
            ChecklistStats {
                total: 1,
                completed: 1,
            }
        );
        for index in [0, 5] {
            assert_eq!(toggle_checklist_line(body, index), None);
        }
        assert_eq!(
            toggle_checklist_line(body, 2),
            Some(body.replace("[x]", "[ ]"))
        );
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
