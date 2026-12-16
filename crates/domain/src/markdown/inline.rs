//! 마크다운 인라인 서식을 평문과 서식 범위로 분리하고 선택 영역에 서식을 적용합니다.

use std::ops::Range;

/// 한 구간에 함께 적용되는 인라인 서식을 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "다섯 서식을 독립적으로 조합하는 공개 속성입니다."
)]
pub struct InlineStyle {
    /// 굵게 표시합니다.
    pub bold: bool,
    /// 기울임꼴로 표시합니다.
    pub italic: bool,
    /// 밑줄을 표시합니다.
    pub underline: bool,
    /// 취소선을 표시합니다.
    pub strikethrough: bool,
    /// 인라인 코드로 표시합니다.
    pub code: bool,
}

/// 동일한 서식이 이어지는 평문 구간을 나타냅니다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineSpan {
    /// 평문 시작부터 센 `UTF-8` 바이트 범위이며 끝 위치는 제외합니다.
    pub range: Range<usize>,
    /// 이 구간에 적용할 서식입니다.
    pub style: InlineStyle,
}

/// 서식 마커를 제거한 평문과 서식을 함께 보관합니다.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedInline {
    /// 짝이 맞지 않는 마커를 그대로 보존한 평문입니다.
    pub text: String,
    /// 서식이 있는 구간을 중복 없이 시작 위치 순으로 나열합니다.
    pub spans: Vec<InlineSpan>,
}

impl ParsedInline {
    fn append(&mut self, text: &str, style: InlineStyle) {
        let start = self.text.len();
        self.text.push_str(text);
        if text.is_empty() || style == InlineStyle::default() {
            return;
        }
        if let Some(last) = self.spans.last_mut()
            && last.range.end == start
            && last.style == style
        {
            last.range.end = self.text.len();
        } else {
            self.spans.push(InlineSpan {
                range: start..self.text.len(),
                style,
            });
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Marker {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
}

impl Marker {
    fn apply(self, mut style: InlineStyle) -> InlineStyle {
        match self {
            Self::Bold => style.bold = true,
            Self::Italic => style.italic = true,
            Self::Underline => style.underline = true,
            Self::Strike => style.strikethrough = true,
            Self::Code => style.code = true,
        }
        style
    }
}

enum Delimiter {
    Literal,
    Open(Marker),
    Close,
}

// 별표 세 개가 연속되면 안쪽에서 열었던 서식부터 닫습니다.
fn marker_at(rest: &str, innermost: Option<Marker>) -> Option<(Marker, usize)> {
    if rest.starts_with("***") && innermost == Some(Marker::Italic) {
        Some((Marker::Italic, 1))
    } else if rest.starts_with("**") {
        Some((Marker::Bold, 2))
    } else if rest.starts_with('*') {
        Some((Marker::Italic, 1))
    } else if rest.starts_with("~~") {
        Some((Marker::Strike, 2))
    } else if rest
        .get(..3)
        .is_some_and(|tag| tag.eq_ignore_ascii_case("<u>"))
    {
        Some((Marker::Underline, 3))
    } else if rest
        .get(..4)
        .is_some_and(|tag| tag.eq_ignore_ascii_case("</u>"))
    {
        Some((Marker::Underline, 4))
    } else {
        None
    }
}

fn delimiters(raw: &str) -> Vec<(Range<usize>, Delimiter)> {
    let mut markers = Vec::new();
    let mut open: Vec<(Marker, usize)> = Vec::new();
    let mut pos = 0;
    while let Some(offset) = raw[pos..].find(['*', '~', '<', '`']) {
        pos += offset;
        let rest = &raw[pos..];
        if let Some(code) = rest.strip_prefix('`') {
            pos += 1;
            if let Some(len) = code.find('`') {
                markers.push((pos - 1..pos, Delimiter::Open(Marker::Code)));
                pos += len;
                markers.push((pos..pos + 1, Delimiter::Close));
                pos += 1;
            }
            continue;
        }
        let inner = open.last().map(|&(kind, _)| kind);
        let Some((marker, len)) = marker_at(rest, inner) else {
            pos += 1;
            continue;
        };
        let range = pos..pos + len;
        pos += len;
        // `***`로 열고 `**`로 먼저 닫으면 바깥 별표 한 개가 기울임꼴입니다.
        if marker == Marker::Bold
            && let [.., (outer, a), (inner, b)] = open.as_mut_slice()
            && *outer == Marker::Bold
            && *inner == Marker::Italic
            && markers[*a].0.end == markers[*b].0.start
        {
            markers[*a].0.end -= 1;
            markers[*b].0.start -= 1;
            std::mem::swap(outer, inner);
        }
        if (marker != Marker::Underline || len == 4)
            && let Some(depth) = open.iter().rposition(|&(kind, _)| kind == marker)
        {
            let (_, index) = open[depth];
            markers[index].1 = Delimiter::Open(marker);
            // 교차하는 마커는 짝이 없으므로 원문에 남깁니다.
            open.truncate(depth);
            markers.push((range, Delimiter::Close));
        } else if marker != Marker::Underline || len == 3 {
            open.push((marker, markers.len()));
            markers.push((range, Delimiter::Literal));
        }
    }
    markers
}

/// 중첩된 인라인 서식을 해석하고 코드 안의 마커와 짝이 없는 마커는 원문으로 남깁니다.
///
/// # Examples
///
/// ```
/// use sticky_memo_domain::parse_inline;
/// let parsed = parse_inline("할 일 **<u>확인</u>**");
/// assert_eq!(parsed.text, "할 일 확인");
/// assert!(parsed.spans[0].style.bold && parsed.spans[0].style.underline);
/// ```
pub fn parse_inline(raw: &str) -> ParsedInline {
    let mut parsed = ParsedInline::default();
    let mut styles = Vec::new();
    let mut style = InlineStyle::default();
    let mut start = 0;
    for (range, delimiter) in delimiters(raw) {
        if matches!(delimiter, Delimiter::Literal) {
            continue;
        }
        parsed.append(&raw[start..range.start], style);
        if let Delimiter::Open(marker) = delimiter {
            styles.push(style);
            style = marker.apply(style);
        } else {
            style = styles.pop().unwrap_or_default();
        }
        start = range.end;
    }
    parsed.append(&raw[start..], style);
    parsed
}

/// 선택 영역에 적용하거나 해제할 수 있는 인라인 서식입니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineFormat {
    /// 별표 두 개로 감싸는 굵은 글씨입니다.
    Bold,
    /// 별표 한 개로 감싸는 기울임꼴입니다.
    Italic,
    /// 밑줄 태그로 감싸는 서식입니다.
    Underline,
}

impl InlineFormat {
    fn markers(self) -> (&'static str, &'static str) {
        match self {
            Self::Bold => ("**", "**"),
            Self::Italic => ("*", "*"),
            Self::Underline => ("<u>", "</u>"),
        }
    }

    fn wraps(self, text: &str, range: Range<usize>) -> bool {
        let (open, close) = self.markers();
        let Some(part) = text.get(range.clone()) else {
            return false;
        };
        if part.len() < open.len() + close.len()
            || !part
                .get(..open.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(open))
            || !part
                .get(part.len() - close.len()..)
                .is_some_and(|s| s.eq_ignore_ascii_case(close))
        {
            return false;
        }
        if self != Self::Italic {
            return true;
        }
        // 선택 경계 양쪽의 별표를 함께 세어 굵게 표시하는 쌍은 남깁니다.
        let odd_run = |pos| {
            let left = text[..pos].bytes().rev().take_while(|&b| b == b'*').count();
            let right = text[pos..].bytes().take_while(|&b| b == b'*').count();
            (left + right) % 2 == 1
        };
        odd_run(range.start) && odd_run(range.end)
    }
}

/// 원문에 서식을 적용하거나 해제하고 변경된 원문과 내부 선택 범위를 반환합니다.
///
/// `UTF-8` 바이트 위치는 앞쪽 문자 경계로 내립니다. 빈 선택에는 마커 쌍을 넣고
/// 그 사이로 커서를 옮깁니다. 선택 밖과 안에 모두 마커가 있으면 바깥쪽부터 해제합니다.
pub fn toggle_inline_format(
    text: &str,
    range: Range<usize>,
    format: InlineFormat,
) -> (String, Range<usize>) {
    let start = text.floor_char_boundary(range.start);
    let end = text.floor_char_boundary(range.end).max(start);
    let (open, close) = format.markers();
    let mut result = text.to_owned();
    if start < end {
        if let Some(left) = start.checked_sub(open.len())
            && format.wraps(text, left..end + close.len())
        {
            result.replace_range(end..end + close.len(), "");
            result.replace_range(left..start, "");
            return (result, left..end - open.len());
        }
        if format.wraps(text, start..end) {
            result.replace_range(end - close.len()..end, "");
            result.replace_range(start..start + open.len(), "");
            return (result, start..end - open.len() - close.len());
        }
    }
    result.insert_str(end, close);
    result.insert_str(start, open);
    (result, start + open.len()..end + open.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_and_empty_input_have_no_spans() {
        for raw in ["", "한글🙂", "1 < 3 > 2", "앞<한글>뒤", "a~b"] {
            assert_eq!(
                parse_inline(raw),
                ParsedInline {
                    text: raw.into(),
                    spans: vec![]
                }
            );
        }
    }

    #[test]
    fn all_markers_create_distinct_byte_ranges() {
        let parsed = parse_inline("한 **굵게** *기울임* <U>밑줄</u> ~~취소~~ `🙂`");
        assert_eq!(parsed.text, "한 굵게 기울임 밑줄 취소 🙂");
        let parts: Vec<_> = parsed
            .spans
            .iter()
            .map(|span| &parsed.text[span.range.clone()])
            .collect();
        assert_eq!(parts, ["굵게", "기울임", "밑줄", "취소", "🙂"]);
        assert!(parsed.spans[0].style.bold);
        assert!(parsed.spans[1].style.italic);
        assert!(parsed.spans[2].style.underline);
        assert!(parsed.spans[3].style.strikethrough);
        assert!(parsed.spans[4].style.code);
    }

    #[test]
    fn nested_styles_restore_the_outer_style() {
        let parsed = parse_inline("**가*나<u>다</U>라*마**");
        assert_eq!(parsed.text, "가나다라마");
        assert_eq!(parsed.spans.len(), 5);
        for (index, span) in parsed.spans.iter().enumerate() {
            assert_eq!(span.range, index * 3..(index + 1) * 3);
            assert_eq!(
                span.style,
                InlineStyle {
                    bold: true,
                    italic: (1..=3).contains(&index),
                    underline: index == 2,
                    ..InlineStyle::default()
                }
            );
        }
    }

    #[test]
    fn triple_stars_close_in_reverse_nesting_order() {
        for raw in ["***글***", "**앞 *글***", "*앞 **글***"] {
            let parsed = parse_inline(raw);
            assert_eq!(
                parsed.text,
                if raw.contains('앞') {
                    "앞 글"
                } else {
                    "글"
                }
            );
            let last = parsed.spans.last().unwrap();
            assert_eq!(&parsed.text[last.range.clone()], "글");
            assert!(last.style.bold && last.style.italic);
        }
    }

    #[test]
    fn triple_opening_stars_allow_either_inner_style_to_end_first() {
        for (raw, bold) in [("***글* 뒤**", true), ("***글** 뒤*", false)] {
            let parsed = parse_inline(raw);
            assert_eq!(parsed.text, "글 뒤");
            assert_eq!(parsed.spans.len(), 2);
            assert!(parsed.spans[0].style.bold && parsed.spans[0].style.italic);
            assert_eq!(parsed.spans[1].style.bold, bold);
            assert_eq!(parsed.spans[1].style.italic, !bold);
        }
    }

    #[test]
    fn inline_code_protects_markers_inside_nested_formatting() {
        let literal = "**별** *글* <u>밑</u> ~~취소~~";
        let parsed = parse_inline(&format!("~~<u>`{literal}`</u>~~"));
        assert_eq!(parsed.text, literal);
        assert_eq!(
            parsed.spans,
            [InlineSpan {
                range: 0..literal.len(),
                style: InlineStyle {
                    code: true,
                    underline: true,
                    strikethrough: true,
                    ..InlineStyle::default()
                }
            }]
        );
    }

    #[test]
    fn unmatched_markers_stay_literal() {
        for raw in [
            "**시작",
            "*한글",
            "~~취소",
            "<U>🙂",
            "`코드",
            "끝</u>",
            "**가*",
            "한글**<u>~~`",
        ] {
            let parsed = parse_inline(raw);
            assert_eq!(parsed.text, raw);
            assert_eq!(parsed.spans, []);
        }
    }

    #[test]
    fn unmatched_marker_does_not_hide_a_valid_pair() {
        let parsed = parse_inline("<U>문장 **한🙂** 끝");
        assert_eq!(parsed.text, "<U>문장 한🙂 끝");
        assert_eq!(parsed.spans.len(), 1);
        assert_eq!(&parsed.text[parsed.spans[0].range.clone()], "한🙂");
        assert!(parsed.spans[0].style.bold);
        assert!(!parsed.spans[0].style.underline);
    }

    #[test]
    fn equal_adjacent_styles_merge_without_absorbing_gaps() {
        let parsed = parse_inline("<u>한</u><U>글</u> <u>끝</u>");
        assert_eq!(parsed.text, "한글 끝");
        assert_eq!(parsed.spans.len(), 2);
        assert_eq!(parsed.spans[0].range, 0..6);
        assert_eq!(parsed.spans[1].range, 7..10);
    }

    #[test]
    fn incomplete_input_always_produces_ordered_utf8_spans() {
        let raw = "**한<u>글🙂</u>*기울임*** ~~줄`<u>`~~ <u>**끝";
        for (end, _) in raw.char_indices() {
            let parsed = parse_inline(&raw[..end]);
            let mut previous = 0;
            for span in parsed.spans {
                assert!(previous <= span.range.start);
                assert!(!span.range.is_empty());
                assert!(parsed.text.get(span.range.clone()).is_some());
                previous = span.range.end;
            }
        }
    }

    #[test]
    fn deep_nesting_does_not_depend_on_recursion() {
        let raw = format!("{}한{}", "<u>".repeat(10000), "</u>".repeat(10000));
        let parsed = parse_inline(&raw);
        assert_eq!(parsed.text, "한");
        assert_eq!(parsed.spans.len(), 1);
        assert!(parsed.spans[0].style.underline);
    }

    #[test]
    fn empty_selection_places_cursor_inside_markers() {
        for (format, inserted, cursor) in [
            (InlineFormat::Bold, "****", 5),
            (InlineFormat::Italic, "**", 4),
            (InlineFormat::Underline, "<u></u>", 6),
        ] {
            assert_eq!(
                toggle_inline_format("한글", 3..3, format),
                (format!("한{inserted}글"), cursor..cursor)
            );
        }
    }

    #[test]
    fn toggling_around_selection_restores_text_and_range() {
        for (format, expected, offset) in [
            (InlineFormat::Bold, "앞**한🙂**뒤", 2),
            (InlineFormat::Italic, "앞*한🙂*뒤", 1),
            (InlineFormat::Underline, "앞<u>한🙂</u>뒤", 3),
        ] {
            let original = "앞한🙂뒤";
            let (text, range) = toggle_inline_format(original, 3..10, format);
            assert_eq!(text, expected);
            assert_eq!(range, 3 + offset..10 + offset);
            assert_eq!(
                toggle_inline_format(&text, range, format),
                (original.into(), 3..10)
            );
        }
    }

    #[test]
    fn toggling_selection_including_markers_removes_inner_pair() {
        for (format, selected) in [
            (InlineFormat::Bold, "**한🙂**"),
            (InlineFormat::Italic, "*한🙂*"),
            (InlineFormat::Underline, "<U>한🙂</u>"),
        ] {
            let raw = format!("앞{selected}뒤");
            assert_eq!(
                toggle_inline_format(&raw, 3..3 + selected.len(), format),
                ("앞한🙂뒤".into(), 3..10)
            );
        }
    }

    #[test]
    fn italic_never_steals_half_of_a_bold_marker() {
        for range in [2..5, 0..7] {
            let (text, inside) =
                toggle_inline_format("**한**", range.clone(), InlineFormat::Italic);
            assert_eq!(text, "***한***");
            assert_eq!(
                toggle_inline_format(&text, inside, InlineFormat::Italic),
                ("**한**".into(), range)
            );
        }
    }

    #[test]
    fn toggle_clamps_out_of_bounds_and_partial_characters() {
        let raw = "가🙂";
        assert_eq!(
            toggle_inline_format(raw, 2..5, InlineFormat::Bold),
            ("**가**🙂".into(), 2..5)
        );
        assert_eq!(
            toggle_inline_format(raw, 3..usize::MAX, InlineFormat::Italic),
            ("가*🙂*".into(), 4..8)
        );
        assert_eq!(
            toggle_inline_format(raw, usize::MAX..usize::MAX, InlineFormat::Underline),
            ("가🙂<u></u>".into(), 10..10)
        );
        for start in 0..=raw.len() + 1 {
            for end in 0..=raw.len() + 1 {
                let (updated, range) = toggle_inline_format(raw, start..end, InlineFormat::Bold);
                assert!(updated.get(range).is_some());
            }
        }
    }
}
