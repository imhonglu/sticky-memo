//! 마크다운의 블록과 인라인 서식을 편집하고 요약과 체크리스트를 처리합니다.

pub mod blocks;
pub mod inline;
mod parser;

use std::ops::Range;

use crate::DomainError;
use parser::{checklist_lines, marker_state};

/// [`checklist_stats`]가 마크다운 본문에서 집계한 진행 상황을 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ChecklistStats {
    /// 코드 블록을 제외한 전체 체크리스트 항목 수를 나타냅니다.
    pub total: usize,
    /// 전체 항목 중 `[x]` 또는 `[X]`로 표시한 항목 수를 나타냅니다.
    pub completed: usize,
}

fn summarize(text: &str, limit: usize) -> String {
    let mut summary = String::new();
    let mut remaining = limit;
    for line in text.lines() {
        if remaining == 0 {
            break;
        }
        let parsed = inline::parse_inline(line);
        let chars = parsed
            .text
            .split_whitespace()
            .flat_map(|word| word.chars().chain([' ']));
        for ch in chars.take(remaining) {
            summary.push(ch);
            remaining -= 1;
        }
    }
    let trimmed_len = summary.trim_end().len();
    summary.truncate(trimmed_len);
    summary
}

/// 첫 번째 비어 있지 않은 줄에서 유니코드 스칼라 값 기준으로 최대 48자의 제목을 추출합니다.
///
/// 체크리스트 접두어, `- `나 `* `로 시작하는 목록 기호 또는 제목 기호를 제거하고
/// 인라인 서식을 제거한 뒤 연속된 공백을 한 칸으로 줄입니다. 남은 내용이 없으면 “제목 없는 메모”를 반환합니다.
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

/// 첫 번째 비어 있지 않은 줄을 건너뛰고 나머지 본문을 최대 `max_chars`자로 요약합니다.
///
/// 인라인 서식을 제거하고 줄바꿈과 연속된 공백을 한 칸으로 줄인 뒤 유니코드 스칼라 값 단위로 길이를 제한합니다.
/// 제목 다음에 내용이 없거나 `max_chars`가 0이면 빈 문자열을 반환합니다.
pub fn derive_preview(body: &str, max_chars: usize) -> String {
    body.trim_start()
        .split_once('\n')
        .map_or_else(String::new, |(_, rest)| summarize(rest, max_chars))
}

/// 코드 블록을 제외한 체크리스트 항목 수와 완료한 항목 수를 집계합니다.
///
/// [`toggle_checklist_line`]과 같은 규칙으로 인용문과 중첩 목록 안의 항목도 인식합니다.
/// 마커 뒤에 내용이 이어지면 공백이나 탭으로 구분해야 합니다.
///
/// # Examples
///
/// ```
/// # use sticky_memo_domain::checklist_stats;
/// let body = "- [ ] 장보기\n- [X] 청소\n~~~\n- [x] 코드 예시\n~~~";
/// let stats = checklist_stats(body);
/// assert_eq!(stats.total, 2);
/// assert_eq!(stats.completed, 1);
/// ```
pub fn checklist_stats(body: &str) -> ChecklistStats {
    let mut stats = ChecklistStats::default();
    for (_, checked) in checklist_lines(body).flatten() {
        stats.total += 1;
        stats.completed += usize::from(checked);
    }
    stats
}

/// 본문 시작부터 센 `UTF-8` 바이트 범위의 체크박스를 `checked` 상태로 설정한 새 본문을 반환합니다.
///
/// `marker_range`는 `[ ]`, `[x]`, `[X]` 중 하나를 가리켜야 합니다.
/// `checked`가 `true`이면 `[x]`로, `false`이면 `[ ]`로 교체합니다.
/// 범위 안의 마커만 검사하므로 목록 여부와 코드 블록까지 판별하려면 [`toggle_checklist_line`]을 사용합니다.
///
/// # Examples
///
/// ```
/// use sticky_memo_domain::{DomainError, apply_task_toggle};
///
/// let body = "오늘\n- [ ] 우유 사기";
/// let start = "오늘\n- ".len();
/// let updated = apply_task_toggle(body, start..start + 3, true)?;
/// assert_eq!(updated, "오늘\n- [x] 우유 사기");
///
/// // 첫 글자 '오'의 중간 바이트에서 시작하는 범위는 거부합니다.
/// assert_eq!(
///     apply_task_toggle(body, 1..3, true),
///     Err(DomainError::InvalidTaskMarkerRange { start: 1, end: 3 }),
/// );
/// # Ok::<(), DomainError>(())
/// ```
///
/// # Errors
///
/// 범위가 뒤집히거나 본문을 벗어나거나 시작 또는 끝이 `UTF-8` 문자 경계에 맞지 않으면
/// [`DomainError::InvalidTaskMarkerRange`]를 반환합니다. 범위 안의 문자열이
/// 체크박스 마커 하나와 정확히 일치하지 않아도 같은 오류를 반환합니다.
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

/// 원문의 줄 번호를 0부터 세어 `line_index`에 해당하는 체크박스의 상태를 반전한 새 본문을 반환합니다.
///
/// 들여쓰기와 줄바꿈(`LF`, `CRLF`)을 보존합니다. 줄이 없거나 코드 블록 안에 있거나
/// [`checklist_stats`]가 집계하는 항목이 없으면 `None`을 반환합니다.
pub fn toggle_checklist_line(body: &str, line_index: usize) -> Option<String> {
    let (start, checked) = checklist_lines(body).nth(line_index)??;
    apply_task_toggle(body, start..start + 3, !checked).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries_strip_nested_formatting_before_counting_characters() {
        let body = "- [X] **<u>한글</u>** *제목*\n<U>**본문**</u> *강조*";
        assert_eq!(derive_title(body), "한글 제목");
        assert_eq!(derive_preview(body, 4), "본문 강");
        assert_eq!(derive_title("<u></u>"), "제목 없는 메모");
        assert_eq!(
            derive_preview("제목\n* 첫 줄\n* 둘째 줄", 20),
            "* 첫 줄 * 둘째 줄"
        );
    }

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
