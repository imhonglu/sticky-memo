//! 인용문과 목록의 중첩 및 코드 블록을 추적해 체크박스의 위치와 상태를 판별합니다.

/// 체크박스 마커의 완료 상태를 반환하고 유효하지 않은 마커는 `None`으로 처리합니다.
pub(super) fn marker_state(marker: &str) -> Option<bool> {
    match marker {
        "[ ]" => Some(false),
        "[x]" | "[X]" => Some(true),
        _ => None,
    }
}

fn task_state(text: &str) -> Option<bool> {
    let (marker, rest) = text.split_at_checked(3)?;
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    marker_state(marker)
}

/// 목록의 들여쓰기는 열 단위로 계산하고 마커 위치는 원문 슬라이스로 보존합니다.
struct Line<'a> {
    text: &'a str,
    column: usize,
    indent: usize,
}

impl<'a> Line<'a> {
    fn new(line: &'a str, start: usize) -> Self {
        let mut column = start;
        let text = line.trim_start_matches(|ch| {
            match ch {
                ' ' => column += 1,
                '\t' => column += 4 - column % 4,
                _ => return false,
            }
            true
        });
        Self {
            text,
            column,
            indent: column - start,
        }
    }

    fn quote(&self) -> Option<Self> {
        if self.indent >= 4 {
            return None;
        }
        let mut content = Self::new(self.text.strip_prefix('>')?, self.column + 1);
        content.indent = content.indent.saturating_sub(1);
        Some(content)
    }

    fn list_item(&self) -> Option<(usize, Self)> {
        let rest = if let Some(rest) = self.text.strip_prefix(['-', '*', '+']) {
            rest
        } else {
            let suffix = self.text.trim_start_matches(|ch: char| ch.is_ascii_digit());
            if !(1..=9).contains(&(self.text.len() - suffix.len())) {
                return None;
            }
            suffix.strip_prefix(['.', ')'])?
        };
        if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
            return None;
        }
        let width = self.text.len() - rest.len();
        let mut content = Self::new(rest, self.column + width);
        // 마커 뒤 공백이 5칸 이상이면 첫 칸만 목록에 포함하고 나머지는 코드 들여쓰기로 처리합니다.
        let padding = if content.text.is_empty() || content.indent > 4 {
            1
        } else {
            content.indent
        };
        content.indent = content.indent.saturating_sub(padding);
        Some((self.indent + width + padding, content))
    }
}

enum Container {
    Quote,
    Item(usize),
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
pub(super) fn checklist_lines(body: &str) -> impl Iterator<Item = Option<(usize, bool)>> + '_ {
    let mut containers = Vec::new();
    let mut open_fence = None;
    let mut offset = 0;
    body.split_inclusive('\n').map(move |raw| {
        let line_start = offset;
        offset += raw.len();
        let line = raw.trim_end_matches(['\r', '\n']);
        let mut content = Line::new(line, 0);

        // 기존 인용문과 목록을 벗어나면 그 안에서 열린 펜스도 함께 종료합니다.
        for (depth, container) in containers.iter().enumerate() {
            match container {
                Container::Quote if let Some(quoted) = content.quote() => content = quoted,
                Container::Item(_) if content.text.is_empty() => return None,
                Container::Item(width) if content.indent >= *width => content.indent -= width,
                _ => {
                    containers.truncate(depth);
                    open_fence = None;
                    break;
                }
            }
        }

        // 코드 안에서는 인용문이나 목록처럼 보이는 접두어를 그대로 보존합니다.
        while open_fence.is_none() && content.indent < 4 {
            if let Some(quoted) = content.quote() {
                containers.push(Container::Quote);
                content = quoted;
            } else if let Some((width, item)) = content.list_item() {
                containers.push(Container::Item(width));
                content = item;
                if content.indent == 0
                    && let Some(checked) = task_state(content.text)
                {
                    let start = line.len() - content.text.len();
                    return Some((line_start + start, checked));
                }
            } else {
                break;
            }
        }
        if content.indent >= 4 {
            return None;
        }

        if let Some((marker, length, rest)) = fence(content.text) {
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
        }
        None
    })
}

#[cfg(test)]
mod tests {
    use super::checklist_lines;

    /// 체크박스가 있는 줄의 번호와 본문 기준 바이트 위치, 완료 상태를 수집합니다.
    fn parsed_tasks(body: &str) -> Vec<(usize, usize, bool)> {
        checklist_lines(body)
            .enumerate()
            .filter_map(|(line, task)| task.map(|(start, checked)| (line, start, checked)))
            .collect()
    }

    #[test]
    fn malformed_tasks_and_indented_code_are_ignored() {
        for line in [
            "    + [x] 코드",
            "\t- [ ] 코드",
            ">     - [ ] 코드",
            "1234567890. [x] 길이 초과",
            "1.[ ] 공백 누락",
            "+     [ ] 코드",
            "> - [ ]공백 누락",
            "- [x]\u{a0}공백",
            "* [y] 오류",
        ] {
            assert_eq!(checklist_lines(line).next(), Some(None), "{line:?}");
        }
    }

    #[test]
    fn nested_tasks_use_the_parent_list_content_indent() {
        let body = "- 목록\n    + [ ] 중첩\n          - [x] 코드\n일반 문장\n    - [x] 코드";
        assert_eq!(parsed_tasks(body), [(1, body.find("[ ]").unwrap(), false)]);
    }

    #[test]
    fn leaving_a_list_or_quote_ends_its_unclosed_fence() {
        let body = "- ```md\n  > - [ ] 예시\n+ [x] 목록\n> ~~~\n> + [ ] 예시\n1. [ ] 실제";
        assert_eq!(
            parsed_tasks(body),
            [
                (2, body.find("[x]").unwrap(), true),
                (5, body.find("[ ] 실제").unwrap(), false),
            ]
        );
    }

    #[test]
    fn fences_only_close_in_their_own_quote_context() {
        for marker in ["```", "~~~"] {
            let body = format!(
                "{marker}\n> {marker}\n> - [ ] 예시\n{marker}\n> {marker}md\n> 1. [ ] 예시\n> {marker}\n> + [x] 실제"
            );
            assert_eq!(parsed_tasks(&body), [(7, body.find("[x]").unwrap(), true)]);
        }
    }

    #[test]
    fn only_a_matching_fence_of_sufficient_length_closes_code() {
        let body = "````\n```\n- [ ] 가\n~~~~\n- [x] 나\n```` text\n- [ ] 다\n`````\n- [x] 실제";
        assert_eq!(
            parsed_tasks(body),
            [(8, body.find("[x] 실제").unwrap(), true)]
        );
    }

    #[test]
    fn indented_code_and_unclosed_fences_hide_tasks() {
        let body = "    - [ ] 예시\n    ```\n   - [x] 실제\n~~~\n    ~~~\n- [ ] 끝";
        assert_eq!(parsed_tasks(body), [(2, body.find("[x]").unwrap(), true)]);
    }
}
