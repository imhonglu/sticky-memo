//! 마크다운 원문과 줄 단위 편집 블록을 변환하고 커서 위치에 따라 블록을 편집합니다.

use super::parser::marker_state;

/// 메모 본문의 편집 단위를 나타냅니다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownBlock {
    /// 일반 문단이나 빈 줄을 나타냅니다.
    Paragraph {
        /// 문단 원문입니다.
        text: String,
    },
    /// 세 단계의 제목을 나타냅니다.
    Heading {
        /// 직렬화할 때 1부터 3 사이로 제한하는 제목 단계입니다.
        level: u8,
        /// 제목 기호를 제외한 원문입니다.
        text: String,
    },
    /// 체크리스트 항목을 나타냅니다.
    Checklist {
        /// 항목의 완료 여부입니다.
        checked: bool,
        /// 체크박스 뒤의 원문입니다.
        text: String,
    },
    /// 순서 없는 목록의 항목을 나타냅니다.
    BulletList {
        /// 목록 기호 뒤의 원문입니다.
        text: String,
    },
    /// 순서 있는 목록의 항목을 나타냅니다.
    OrderedList {
        /// 항목에 표시할 번호입니다.
        number: u32,
        /// 번호 뒤의 원문입니다.
        text: String,
    },
    /// 인용문을 나타냅니다.
    Blockquote {
        /// 인용 기호를 제외한 원문입니다.
        text: String,
    },
    /// 펜스로 감싼 코드 블록을 나타냅니다.
    CodeBlock {
        /// 언어를 생략하면 빈 문자열입니다.
        lang: String,
        /// 펜스 사이의 코드 원문입니다.
        code: String,
    },
    /// 가로 구분선을 나타냅니다.
    Divider,
    /// 한 줄을 단독으로 차지하는 이미지를 나타냅니다.
    Image {
        /// 이미지의 대체 텍스트입니다.
        alt: String,
        /// 이미지의 경로나 주소입니다.
        src: String,
    },
    /// 표처럼 구조를 그대로 보존해야 하는 블록을 나타냅니다.
    Raw {
        /// 줄바꿈만 정규화한 마크다운 원문입니다.
        markdown: String,
    },
}

impl MarkdownBlock {
    /// 코드와 원문을 포함한 블록의 본문을 반환하고 구분선과 이미지에는 `None`을 반환합니다.
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Paragraph { text }
            | Self::Heading { text, .. }
            | Self::Checklist { text, .. }
            | Self::BulletList { text }
            | Self::OrderedList { text, .. }
            | Self::Blockquote { text }
            | Self::CodeBlock { code: text, .. }
            | Self::Raw { markdown: text } => Some(text),
            Self::Divider | Self::Image { .. } => None,
        }
    }

    /// 본문이 빈 문자열인지 확인하며 구분선과 이미지는 항상 내용이 있는 것으로 봅니다.
    pub fn is_empty(&self) -> bool {
        self.text().is_some_and(str::is_empty)
    }

    fn line_text_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::Paragraph { text }
            | Self::Heading { text, .. }
            | Self::Checklist { text, .. }
            | Self::BulletList { text }
            | Self::OrderedList { text, .. }
            | Self::Blockquote { text } => Some(text),
            _ => None,
        }
    }

    fn serialize(&self) -> String {
        match self {
            Self::Paragraph { text } | Self::Raw { markdown: text } => text.clone(),
            Self::Heading { level, text } => {
                let hashes = "#".repeat(usize::from((*level).clamp(1, 3)));
                format!("{hashes} {text}")
            }
            Self::Checklist { checked, text } => {
                let mark = if *checked { 'x' } else { ' ' };
                format!("- [{mark}] {text}")
            }
            Self::BulletList { text } => {
                let mut line = format!("- {text}");
                if is_divider(&line) {
                    line.replace_range(..1, "+");
                }
                line
            }
            Self::OrderedList { number, text } => format!("{number}. {text}"),
            Self::Blockquote { text } => format!("> {}", text.replace('\n', "\n> ")),
            Self::CodeBlock { lang, code } => {
                let marker = if lang.contains('`') { '~' } else { '`' };
                let longest = code
                    .split(|ch| ch != marker)
                    .map(str::len)
                    .max()
                    .unwrap_or(0);
                let fence = marker.to_string().repeat(3.max(longest + 1));
                let gap = if lang.starts_with(marker) { " " } else { "" };
                format!("{fence}{gap}{lang}\n{code}\n{fence}")
            }
            Self::Divider => "---".into(),
            Self::Image { alt, src } => format!("![{alt}]({src})"),
        }
    }
}

fn opening_fence(line: &str) -> Option<(&str, &str)> {
    let spaces = line.bytes().take_while(|&b| b == b' ').count();
    if spaces >= 4 {
        return None;
    }
    let line = &line[spaces..];
    let marker = line.chars().next()?;
    if !matches!(marker, '`' | '~') {
        return None;
    }
    let rest = line.trim_start_matches(marker);
    let len = line.len() - rest.len();
    (len >= 3 && (marker != '`' || !rest.contains('`'))).then(|| (&line[..len], rest.trim()))
}

fn table_separator(line: &str) -> bool {
    let row = line.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    line.contains('|')
        && row.split('|').all(|cell| {
            let cell = cell.trim();
            let cell = cell.strip_prefix(':').unwrap_or(cell);
            let cell = cell.strip_suffix(':').unwrap_or(cell);
            !cell.is_empty() && cell.bytes().all(|b| b == b'-')
        })
}

/// 줄바꿈을 `LF`로 통일하고 빈 줄과 마지막 줄도 문단으로 보존합니다.
///
/// 빈 메모도 편집할 수 있도록 항상 블록을 하나 이상 반환합니다.
///
/// # Examples
///
/// ```
/// use sticky_memo_domain::{parse_blocks, serialize_blocks};
/// let blocks = parse_blocks("할 일\r\n* [X] 장보기");
/// assert_eq!(serialize_blocks(&blocks), "할 일\n- [x] 장보기");
/// ```
pub fn parse_blocks(markdown: &str) -> Vec<MarkdownBlock> {
    let normalized = markdown.replace("\r\n", "\n");
    let mut lines = normalized.split('\n').peekable();
    let mut blocks = Vec::new();
    while let Some(line) = lines.next() {
        let block = if let Some((fence, lang)) = opening_fence(line) {
            let code = lines
                .by_ref()
                .take_while(|candidate| {
                    !opening_fence(candidate)
                        .is_some_and(|(end, rest)| end.starts_with(fence) && rest.is_empty())
                })
                .collect::<Vec<_>>()
                .join("\n");
            MarkdownBlock::CodeBlock {
                lang: lang.into(),
                code,
            }
        } else if line.contains('|') && lines.peek().is_some_and(|row| table_separator(row)) {
            let mut markdown = line.to_owned();
            while let Some(row) = lines.next_if(|row| row.contains('|')) {
                markdown.push('\n');
                markdown.push_str(row);
            }
            MarkdownBlock::Raw { markdown }
        } else {
            parse_line(line)
        };
        blocks.push(block);
    }
    blocks
}

fn is_divider(line: &str) -> bool {
    let mut chars = line.chars().filter(|ch| !ch.is_whitespace());
    let Some(first @ ('-' | '*' | '_')) = chars.next() else {
        return false;
    };
    chars.next() == Some(first) && chars.next() == Some(first) && chars.all(|ch| ch == first)
}

fn image(line: &str) -> Option<MarkdownBlock> {
    let (alt, src) = line
        .strip_prefix("![")?
        .strip_suffix(')')?
        .split_once("](")?;
    if src.trim().is_empty() {
        return None;
    }
    // 경로 속 괄호는 허용하되 이미지 뒤에 이어지는 다른 링크는 포함하지 않습니다.
    let mut depth = 0_usize;
    for ch in src.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    (depth == 0).then(|| MarkdownBlock::Image {
        alt: alt.into(),
        src: src.into(),
    })
}

fn parse_line(line: &str) -> MarkdownBlock {
    if is_divider(line) {
        MarkdownBlock::Divider
    } else if let Some(block) = image(line) {
        block
    } else if line == ">" {
        MarkdownBlock::Blockquote {
            text: String::new(),
        }
    } else if let Some(block) = prefixed_block(line, PrefixMode::Parse) {
        block
    } else {
        MarkdownBlock::Paragraph { text: line.into() }
    }
}

enum PrefixMode {
    Parse,
    Promote,
}

impl PrefixMode {
    fn checklist_text(self, suffix: &str) -> Option<&str> {
        match self {
            Self::Parse if suffix.is_empty() => Some(""),
            Self::Parse | Self::Promote => suffix.strip_prefix([' ', '\t']),
        }
    }
}

fn prefixed_block(line: &str, mode: PrefixMode) -> Option<MarkdownBlock> {
    let (prefix, rest) = line.split_once(' ')?;
    Some(match prefix {
        "#" | "##" | "###" => MarkdownBlock::Heading {
            level: u8::try_from(prefix.len()).ok()?,
            text: rest.into(),
        },
        "+" if matches!(mode, PrefixMode::Promote) => return None,
        "-" | "*" | "+" => {
            if let Some((marker, suffix)) = rest.split_at_checked(3)
                && let Some(checked) = marker_state(marker)
                && let Some(text) = mode.checklist_text(suffix)
            {
                MarkdownBlock::Checklist {
                    checked,
                    text: text.into(),
                }
            } else {
                MarkdownBlock::BulletList { text: rest.into() }
            }
        }
        ">" => MarkdownBlock::Blockquote { text: rest.into() },
        _ => {
            let digits = prefix.strip_suffix('.')?;
            if !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let number = digits.parse::<u32>().ok().filter(|n| *n > 0)?;
            MarkdownBlock::OrderedList {
                number,
                text: rest.into(),
            }
        }
    })
}

/// 블록 사이에 줄바꿈 하나를 넣고 빈 목록이나 빈 문단 하나는 빈 문자열로 반환합니다.
pub fn serialize_blocks(blocks: &[MarkdownBlock]) -> String {
    blocks
        .iter()
        .map(MarkdownBlock::serialize)
        .collect::<Vec<_>>()
        .join("\n")
}

/// 문단 선두의 입력 기호를 블록으로 바꾸고 제거한 접두어의 바이트 길이를 반환합니다.
pub fn try_promote_paragraph(text: &str) -> Option<(MarkdownBlock, usize)> {
    let block = if let Some(rest) = text.strip_prefix("[] ") {
        MarkdownBlock::Checklist {
            checked: false,
            text: rest.into(),
        }
    } else {
        prefixed_block(text, PrefixMode::Promote)?
    };
    let removed = text.len() - block.text()?.len();
    Some((block, removed))
}

/// Enter 입력을 반영하고 활성 블록 번호와 그 안의 `UTF-8` 바이트 위치를 반환합니다.
///
/// 문자 중간의 위치는 앞쪽 경계로 내립니다. 유효하지 않은 인덱스는 변경 없이 처리합니다.
pub fn split_block_on_enter(
    blocks: &mut Vec<MarkdownBlock>,
    index: usize,
    cursor_byte: usize,
) -> (usize, usize) {
    let Some(block) = blocks.get_mut(index) else {
        return (index, 0);
    };
    if let MarkdownBlock::Paragraph { text } = block {
        if matches!(text.as_str(), "---" | "***") {
            *block = MarkdownBlock::Divider;
        } else if let Some(lang) = text.strip_prefix("```") {
            *block = MarkdownBlock::CodeBlock {
                lang: lang.trim().into(),
                code: String::new(),
            };
            return (index, 0);
        }
    } else if block.is_empty()
        && matches!(
            block,
            MarkdownBlock::Checklist { .. }
                | MarkdownBlock::BulletList { .. }
                | MarkdownBlock::OrderedList { .. }
                | MarkdownBlock::Blockquote { .. }
        )
    {
        *block = MarkdownBlock::Paragraph {
            text: String::new(),
        };
        return (index, 0);
    }

    let text = block.line_text_mut().map_or_else(String::new, |text| {
        text.split_off(text.floor_char_boundary(cursor_byte))
    });
    let next = match block {
        MarkdownBlock::Checklist { .. } => MarkdownBlock::Checklist {
            checked: false,
            text,
        },
        MarkdownBlock::BulletList { .. } => MarkdownBlock::BulletList { text },
        MarkdownBlock::OrderedList { number, .. } => MarkdownBlock::OrderedList {
            number: number.saturating_add(1),
            text,
        },
        _ => MarkdownBlock::Paragraph { text },
    };
    blocks.insert(index + 1, next);
    (index + 1, 0)
}

/// 블록 시작점의 Backspace로 서식을 해제하거나 앞 블록과 병합합니다.
///
/// 변경한 경우 활성 블록 번호와 `UTF-8` 바이트 위치를 반환합니다.
pub fn handle_backspace_at_start(
    blocks: &mut Vec<MarkdownBlock>,
    index: usize,
) -> Option<(usize, usize)> {
    let current = blocks.get_mut(index)?;
    if !matches!(current, MarkdownBlock::Paragraph { .. }) {
        let text = std::mem::take(current.line_text_mut()?);
        *current = MarkdownBlock::Paragraph { text };
        return Some((index, 0));
    }

    let previous = index.checked_sub(1)?;
    let (before, after) = blocks.split_at_mut(index);
    let prev = &mut before[previous];
    if matches!(prev, MarkdownBlock::Divider | MarkdownBlock::Image { .. }) {
        blocks.remove(previous);
        return Some((previous, 0));
    }
    let text = prev.line_text_mut()?;
    let cursor = text.len();
    text.push_str(after[0].text()?);
    blocks.remove(index);
    Some((previous, cursor))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraph(text: &str) -> MarkdownBlock {
        MarkdownBlock::Paragraph { text: text.into() }
    }

    #[test]
    fn empty_note_has_one_editable_block_and_no_saved_marker() {
        let blocks = parse_blocks("");
        assert_eq!(blocks, [paragraph("")]);
        assert!(blocks[0].is_empty());
        assert_eq!(serialize_blocks(&blocks), "");
        assert_eq!(serialize_blocks(&[]), "");
    }

    #[test]
    fn lines_and_trailing_empty_paragraphs_round_trip() {
        let blocks = parse_blocks("한글\r\n둘\r\n\r\n끝\r\n");
        assert_eq!(blocks, ["한글", "둘", "", "끝", ""].map(paragraph));
        assert_eq!(serialize_blocks(&blocks), "한글\n둘\n\n끝\n");
    }

    #[test]
    fn adjacent_blocks_round_trip_without_extra_newlines() {
        let body =
            "앞\n## 제목\n```rs\nlet a = 1;\n```\n---\n![그림](a.png)\n|열|\n|---|\n|값|\n뒤";
        let blocks = parse_blocks(body);
        assert_eq!(blocks.len(), 7);
        assert_eq!(serialize_blocks(&blocks), body);
        assert_eq!(parse_blocks(&serialize_blocks(&blocks)), blocks);
    }

    #[test]
    fn heading_levels_are_clamped_on_output() {
        for (level, expected) in [(0, "# 제목"), (2, "## 제목"), (255, "### 제목")] {
            let block = MarkdownBlock::Heading {
                level,
                text: "제목".into(),
            };
            assert_eq!(serialize_blocks(&[block]), expected);
        }
        assert_eq!(parse_blocks("#### 제목"), [paragraph("#### 제목")]);
    }

    #[test]
    fn lists_and_checkboxes_have_canonical_markers() {
        let blocks = parse_blocks("- [ ] 가\n- [X] 나\n* [x] 다\n* [ ] 라\n* 마\n+ 바\n31. 사");
        assert_eq!(
            serialize_blocks(&blocks),
            "- [ ] 가\n- [x] 나\n- [x] 다\n- [ ] 라\n- 마\n- 바\n31. 사"
        );
        assert!(matches!(
            blocks[0],
            MarkdownBlock::Checklist { checked: false, .. }
        ));
        assert!(matches!(
            blocks[2],
            MarkdownBlock::Checklist { checked: true, .. }
        ));
        assert!(matches!(
            blocks[6],
            MarkdownBlock::OrderedList { number: 31, .. }
        ));
        for raw in ["0. 일", "+1. 일", "4294967296. 일", "1.일", "[] 일"] {
            assert_eq!(parse_blocks(raw), [paragraph(raw)]);
        }
    }

    #[test]
    fn checklists_round_trip_with_plus_empty_text_and_tabs() {
        for (raw, checked, text) in [
            ("+ [x] 완료", true, "완료"),
            ("+ [ ] 할 일", false, "할 일"),
            ("+ [X]", true, ""),
            ("- [x]", true, ""),
            ("* [ ]", false, ""),
            ("- [x]\t완료", true, "완료"),
        ] {
            let blocks = parse_blocks(raw);
            assert_eq!(
                blocks,
                [MarkdownBlock::Checklist {
                    checked,
                    text: text.into()
                }]
            );
            let mark = if checked { 'x' } else { ' ' };
            assert_eq!(serialize_blocks(&blocks), format!("- [{mark}] {text}"));
            assert_eq!(parse_blocks(&serialize_blocks(&blocks)), blocks);
        }
        assert_eq!(try_promote_paragraph("+ "), None);
        assert_eq!(try_promote_paragraph("+ [x] 완료"), None);
        assert_eq!(
            try_promote_paragraph("- [x]"),
            Some((MarkdownBlock::BulletList { text: "[x]".into() }, 2))
        );
        let raw = "- [x]\t완료";
        let (block, removed) = try_promote_paragraph(raw).unwrap();
        assert_eq!(removed, 6);
        assert_eq!(parse_blocks(raw), [block]);
    }

    #[test]
    fn dash_only_bullets_round_trip_without_becoming_dividers() {
        for text in ["--", "---", "- -"] {
            let blocks = [MarkdownBlock::BulletList { text: text.into() }];
            let raw = format!("+ {text}");
            assert_eq!(parse_blocks(&raw), blocks);
            assert_eq!(serialize_blocks(&blocks), raw);
            assert_eq!(parse_blocks(&serialize_blocks(&blocks)), blocks);
        }
    }

    #[test]
    fn quote_prefixes_include_empty_lines() {
        let quote = MarkdownBlock::Blockquote {
            text: "첫\n\n끝\n".into(),
        };
        assert_eq!(serialize_blocks(&[quote]), "> 첫\n> \n> 끝\n> ");
        assert_eq!(serialize_blocks(&parse_blocks(">")), "> ");
    }

    #[test]
    fn only_repeated_identical_divider_marks_are_recognized() {
        for raw in ["---", " * * * ", "_\t___", "****"] {
            assert_eq!(parse_blocks(raw), [MarkdownBlock::Divider]);
            assert_eq!(serialize_blocks(&parse_blocks(raw)), "---");
        }
        for raw in ["--", "-*_", "___ 문장"] {
            assert_eq!(parse_blocks(raw), [paragraph(raw)]);
        }
    }

    #[test]
    fn image_requires_one_standalone_source() {
        let blocks = parse_blocks("![한글](img/그림(1).png)");
        assert_eq!(
            blocks,
            [MarkdownBlock::Image {
                alt: "한글".into(),
                src: "img/그림(1).png".into()
            }]
        );
        assert_eq!(blocks[0].text(), None);
        assert!(!blocks[0].is_empty());
        for raw in [
            "![]()",
            "![그림]( )",
            "앞 ![](a)",
            "![](a) 뒤",
            "![](a) ![](b)",
        ] {
            assert_eq!(parse_blocks(raw), [paragraph(raw)]);
        }
    }

    #[test]
    fn table_keeps_alignment_spaces_and_cell_markdown() {
        let table = " 이름 | 값  \n:--- | ---:\n **가** | 2 \n 나 |  3";
        let blocks = parse_blocks(&format!("{table}\n# 다음").replace('\n', "\r\n"));
        assert_eq!(
            blocks[0],
            MarkdownBlock::Raw {
                markdown: table.into()
            }
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!(serialize_blocks(&blocks), format!("{table}\n# 다음"));
        assert_eq!(
            parse_blocks("a|b\n---|x"),
            [paragraph("a|b"), paragraph("---|x")]
        );
    }

    #[test]
    fn fences_allow_up_to_three_leading_spaces_only() {
        for fence in ["~~~", "```"] {
            for indent in ["    ", "\t"] {
                let indented = format!("{indent}{fence}");
                assert_eq!(parse_blocks(&indented), [paragraph(&indented)]);
                let code = format!("{indented}\n+ [x] 코드 예시");
                assert_eq!(
                    parse_blocks(&format!("{fence}\n{code}\n{fence}")),
                    [MarkdownBlock::CodeBlock {
                        lang: String::new(),
                        code,
                    }]
                );
            }
            assert_eq!(
                parse_blocks(&format!("   {fence}\n코드\n   {fence}\n끝")),
                [
                    MarkdownBlock::CodeBlock {
                        lang: String::new(),
                        code: "코드".into(),
                    },
                    paragraph("끝"),
                ]
            );
        }
    }

    #[test]
    fn fences_match_character_and_length_and_protect_inner_blocks() {
        let code = "~~~\n- [ ] 할 일\n```\n\n# 제목\n";
        let blocks = parse_blocks(&format!("~~~~ md\n{code}\n~~~~~\n끝"));
        assert_eq!(
            blocks,
            [
                MarkdownBlock::CodeBlock {
                    lang: "md".into(),
                    code: code.into()
                },
                paragraph("끝")
            ]
        );
        let output = serialize_blocks(&blocks);
        assert_eq!(output, format!("````md\n{code}\n````\n끝"));
        assert_eq!(parse_blocks(&output), blocks);
        assert_eq!(parse_blocks("```\n닫지 않음")[0].text(), Some("닫지 않음"));
    }

    #[test]
    fn backticks_in_fence_info_round_trip_with_tilde_fences() {
        let blocks = parse_blocks("~~~ foo`bar\n~~~\n~~~");
        assert_eq!(
            blocks,
            [
                MarkdownBlock::CodeBlock {
                    lang: "foo`bar".into(),
                    code: String::new()
                },
                MarkdownBlock::CodeBlock {
                    lang: String::new(),
                    code: String::new()
                }
            ]
        );
        assert_eq!(parse_blocks(&serialize_blocks(&blocks)), blocks);

        let blocks = parse_blocks("~~~~ ~foo`bar\n~~~\n~~~~");
        assert_eq!(serialize_blocks(&blocks), "~~~~ ~foo`bar\n~~~\n~~~~");
        assert_eq!(parse_blocks(&serialize_blocks(&blocks)), blocks);
    }

    #[test]
    fn promotion_counts_only_the_leading_trigger_bytes() {
        for (trigger, canonical) in [
            ("# ", "# "),
            ("## ", "## "),
            ("### ", "### "),
            ("- [ ] ", "- [ ] "),
            ("- [x] ", "- [x] "),
            ("- [X] ", "- [x] "),
            ("[] ", "- [ ] "),
            ("- ", "- "),
            ("* ", "- "),
            ("123. ", "123. "),
            ("> ", "> "),
        ] {
            let (block, removed) = try_promote_paragraph(&format!("{trigger}한글")).unwrap();
            assert_eq!(removed, trigger.len());
            assert_eq!(block.text(), Some("한글"));
            assert_eq!(serialize_blocks(&[block]), format!("{canonical}한글"));
        }
        for raw in ["#제목", " # 제목", "글 - ", "0. ", "[]", ">", ""] {
            assert_eq!(try_promote_paragraph(raw), None);
        }
    }

    #[test]
    fn enter_transforms_divider_and_code_triggers() {
        for raw in ["---", "***"] {
            let mut blocks = vec![paragraph(raw)];
            assert_eq!(split_block_on_enter(&mut blocks, 0, 3), (1, 0));
            assert_eq!(blocks, [MarkdownBlock::Divider, paragraph("")]);
        }
        let mut blocks = vec![paragraph("```rust")];
        assert_eq!(split_block_on_enter(&mut blocks, 0, 7), (0, 0));
        assert_eq!(serialize_blocks(&blocks), "```rust\n\n```");
    }

    #[test]
    fn enter_exits_empty_lists_and_quotes() {
        for raw in ["- [x] ", "- [ ] ", "- ", "1. ", ">"] {
            let mut blocks = parse_blocks(raw);
            assert_eq!(split_block_on_enter(&mut blocks, 0, 0), (0, 0));
            assert_eq!(blocks, [paragraph("")]);
        }
    }

    #[test]
    fn enter_preserves_list_kind_and_floors_utf8_offsets() {
        for (prefix, next) in [
            ("- [x] ", "- [ ] "),
            ("- ", "- "),
            ("9. ", "10. "),
            ("4294967295. ", "4294967295. "),
        ] {
            let mut blocks = parse_blocks(&format!("앞\n{prefix}한🙂글"));
            assert_eq!(split_block_on_enter(&mut blocks, 1, 5), (2, 0));
            assert_eq!(
                serialize_blocks(&blocks),
                format!("앞\n{prefix}한\n{next}🙂글")
            );
        }
    }

    #[test]
    fn enter_splits_headings_quotes_and_plain_text_into_paragraphs() {
        for prefix in ["", "# ", "> "] {
            let mut blocks = parse_blocks(&format!("{prefix}한글"));
            assert_eq!(split_block_on_enter(&mut blocks, 0, 4), (1, 0));
            assert_eq!(blocks[0].text(), Some("한"));
            assert_eq!(blocks[1], paragraph("글"));
            assert_eq!(split_block_on_enter(&mut blocks, 1, usize::MAX), (2, 0));
            assert_eq!(blocks[2], paragraph(""));
        }
    }

    #[test]
    fn backspace_removes_format_then_merges_at_previous_byte_length() {
        for prefix in ["### ", "- [x] ", "- ", "3. ", "> "] {
            let mut blocks = parse_blocks(&format!("{prefix}한🙂\n{prefix}글"));
            assert_eq!(handle_backspace_at_start(&mut blocks, 1), Some((1, 0)));
            assert_eq!(blocks[1], paragraph("글"));
            assert_eq!(
                handle_backspace_at_start(&mut blocks, 1),
                Some((0, "한🙂".len()))
            );
            assert_eq!(serialize_blocks(&blocks), format!("{prefix}한🙂글"));
        }
    }

    #[test]
    fn backspace_removes_previous_image_or_divider_only() {
        for raw in ["---", "![](a.png)"] {
            let mut blocks = parse_blocks(&format!("위\n{raw}\n아래"));
            assert_eq!(handle_backspace_at_start(&mut blocks, 2), Some((1, 0)));
            assert_eq!(blocks, [paragraph("위"), paragraph("아래")]);
        }
    }

    #[test]
    fn backspace_does_not_merge_code_or_tables() {
        for raw in ["```\n코드\n```", "|표|\n|---|"] {
            let mut blocks = parse_blocks(&format!("위\n{raw}\n아래"));
            for index in [0, 1, 2, usize::MAX] {
                assert_eq!(handle_backspace_at_start(&mut blocks, index), None);
            }
            assert_eq!(serialize_blocks(&blocks), format!("위\n{raw}\n아래"));
        }
    }
}
