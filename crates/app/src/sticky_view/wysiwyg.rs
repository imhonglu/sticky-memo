//! 활성 블록 한 곳에서만 입력기를 유지하고 나머지 블록은 서식을 적용해 표시합니다.

use std::{borrow::Cow, ops::Range, slice};

use gpui_kit::{
    AnyElement, App, Div, Edges, Entity, FontStyle, FontWeight, HighlightStyle, Refineable as _,
    ScrollHandle, StrikethroughStyle, StyledText, Subscription, UnderlineStyle, Window,
    assets::IconName,
    base::{
        TextView, TextViewStyle,
        input::{Backspace, InputEvent, MoveDown, MoveUp, Textarea, TextareaState},
    },
    component::{ActiveTheme as _, Icon, Sizable as _, text::TaskToggleEvent},
    div,
    prelude::*,
    px,
};

use sticky_memo_domain::{
    BodyFontSize, InlineStyle, MarkdownBlock, apply_task_toggle, handle_backspace_at_start,
    parse_blocks, parse_inline, serialize_blocks, split_block_on_enter, try_promote_paragraph,
};

use super::{StickyNoteView, editor::textarea, save::SaveScope, status::ActionError};
use crate::theme::{self, StickyThemeColors, layout, radius, space};

pub(super) struct WysiwygEditor {
    pub(super) blocks: Vec<MarkdownBlock>,
    active_block: usize,
    pub(super) block_input: Entity<TextareaState>,
    pub(super) syncing: bool,
    pub(super) edited: bool,
    scroll: ScrollHandle,
    task_block: Option<usize>,
}

// 별도의 본문이 없는 블록은 마크다운 기호까지 직렬화합니다.
fn input_text(block: &MarkdownBlock) -> Cow<'_, str> {
    block.text().map_or_else(
        || Cow::Owned(serialize_blocks(slice::from_ref(block))),
        Cow::Borrowed,
    )
}

fn set_text(block: &mut MarkdownBlock, value: String) {
    match block {
        MarkdownBlock::Paragraph { text }
        | MarkdownBlock::Heading { text, .. }
        | MarkdownBlock::Checklist { text, .. }
        | MarkdownBlock::BulletList { text }
        | MarkdownBlock::OrderedList { text, .. }
        | MarkdownBlock::Blockquote { text }
        | MarkdownBlock::CodeBlock { code: text, .. }
        | MarkdownBlock::Raw { markdown: text } => *text = value,
        MarkdownBlock::Divider | MarkdownBlock::Image { .. } => {
            *block = MarkdownBlock::Paragraph { text: value };
        }
    }
}

/// 입력기를 다시 채워야 할 때만 새 블록과 UTF-8 커서 위치를 반환합니다.
fn change_block(
    blocks: &mut Vec<MarkdownBlock>,
    index: usize,
    mut value: String,
    cursor: usize,
    composing: bool,
) -> Option<(usize, usize)> {
    let block = blocks.get_mut(index)?;
    if composing
        || matches!(
            block,
            MarkdownBlock::CodeBlock { .. } | MarkdownBlock::Raw { .. }
        )
    {
        set_text(block, value);
        return None;
    }
    if value.matches('\n').nth(1).is_some() {
        let pasted = parse_blocks(&value);
        let last = index + pasted.len() - 1;
        blocks.splice(index..=index, pasted);
        return Some((last, input_text(&blocks[last]).len()));
    }

    let promotion = match block {
        MarkdownBlock::Paragraph { .. } => try_promote_paragraph(&value),
        // 한 글자씩 입력하면 "- "가 먼저 글머리 기호로 승격됩니다.
        MarkdownBlock::BulletList { .. } if value.starts_with('[') => {
            try_promote_paragraph(&format!("- {value}"))
                .filter(|(next, _)| matches!(next, MarkdownBlock::Checklist { .. }))
                .map(|(next, stripped)| (next, stripped.saturating_sub(2)))
        }
        _ => None,
    };
    let mut target = None;
    if let Some((next, stripped)) = promotion {
        *block = next;
        value.drain(..stripped);
        target = Some((index, cursor.saturating_sub(stripped)));
    }
    if let Some(nl) = value.find('\n') {
        value.remove(nl);
        set_text(block, value);
        return Some(split_block_on_enter(blocks, index, nl));
    }
    if target.is_none() {
        set_text(block, value);
    }
    target
}

fn insert_image_block(
    blocks: &mut Vec<MarkdownBlock>,
    active: usize,
    alt: &str,
    src: String,
) -> usize {
    let image = MarkdownBlock::Image {
        alt: alt.to_owned(),
        src,
    };
    let empty_paragraph = |block: &MarkdownBlock| matches!(block, MarkdownBlock::Paragraph { text } if text.is_empty());
    let next = if blocks.get(active).is_some_and(empty_paragraph) {
        blocks[active] = image;
        active + 1
    } else {
        blocks.insert(active + 1, image);
        active + 2
    };
    if !blocks.get(next).is_some_and(empty_paragraph) {
        blocks.insert(
            next,
            MarkdownBlock::Paragraph {
                text: String::new(),
            },
        );
    }
    next
}

fn remove_block_at(blocks: &mut Vec<MarkdownBlock>, index: usize, active: usize) -> usize {
    if index >= blocks.len() {
        return active;
    }
    blocks.remove(index);
    if !blocks
        .iter()
        .any(|block| matches!(block, MarkdownBlock::Paragraph { .. }))
    {
        blocks.push(MarkdownBlock::Paragraph {
            text: String::new(),
        });
    }
    if index < active {
        active - 1
    } else {
        active.min(blocks.len() - 1)
    }
}

fn navigate(
    blocks: &mut Vec<MarkdownBlock>,
    index: usize,
    key: &str,
    selection: Range<usize>,
    composing: bool,
) -> Option<(usize, usize)> {
    if composing || !selection.is_empty() {
        return None;
    }
    let cursor = selection.start;
    let text = input_text(blocks.get(index)?);
    match key {
        "backspace" if cursor == 0 => handle_backspace_at_start(blocks, index),
        "up" if !text.get(..cursor)?.contains('\n') => {
            let prev = blocks[..index]
                .iter()
                .rposition(|block| !matches!(block, MarkdownBlock::Image { .. }))?;
            Some((prev, input_text(&blocks[prev]).len()))
        }
        "down" if !text.get(cursor..)?.contains('\n') => {
            let next = (index + 1..blocks.len())
                .find(|&i| !matches!(blocks[i], MarkdownBlock::Image { .. }))?;
            Some((next, 0))
        }
        _ => None,
    }
}

impl WysiwygEditor {
    pub(super) fn new(
        body: &str,
        window: &mut Window,
        cx: &mut Context<'_, StickyNoteView>,
    ) -> (Self, [Subscription; 2]) {
        let block_input = cx.new(|cx| {
            let mut input = textarea(window, cx).auto_grow(1, 24);
            input.set_editor_paddings(Edges::all(px(0.0)));
            input
        });
        let mut editor = Self {
            blocks: Vec::new(),
            active_block: 0,
            block_input,
            syncing: false,
            edited: false,
            scroll: ScrollHandle::new(),
            task_block: None,
        };
        editor.load(body, window, cx);
        let edits = cx.subscribe_in(
            &editor.block_input,
            window,
            |this, input, event: &InputEvent, window, cx| {
                let editor = &mut this.wysiwyg;
                if this.raw_mode || editor.syncing || !matches!(event, InputEvent::Change) {
                    return;
                }
                let state = input.read(cx);
                let value = state.text().to_string();
                let index = editor.active_block;
                if let Some((next, cursor)) = change_block(
                    &mut editor.blocks,
                    index,
                    value,
                    state.cursor(),
                    state.is_composing(),
                ) {
                    editor.activate(next, cursor, window, cx);
                }
                this.blocks_changed(window, cx);
            },
        );
        // GPUI의 조합 중간 입력과 조합 취소는 Change 없이 notify만 발생할 수 있습니다.
        let mut was_composing = false;
        let composition = cx.observe_in(
            &editor.block_input,
            window,
            move |this, input, window, cx| {
                let composing = input.read(cx).is_composing();
                let previous = std::mem::replace(&mut was_composing, composing);
                if !this.raw_mode && !this.wysiwyg.syncing && (composing || previous) {
                    this.sync_block_text(window, cx);
                }
            },
        );
        (editor, [edits, composition])
    }

    pub(super) fn load(&mut self, body: &str, window: &mut Window, cx: &mut App) {
        self.blocks = parse_blocks(body);
        self.edited = false;
        self.task_block = None;
        let index = self
            .blocks
            .iter()
            .position(|block| block.text().is_some())
            .unwrap_or(0);
        self.activate(index, 0, window, cx);
    }

    pub(super) fn insert_image(
        &mut self,
        alt: &str,
        src: String,
        window: &mut Window,
        cx: &mut App,
    ) {
        let next = insert_image_block(&mut self.blocks, self.active_block, alt, src);
        self.activate(next, 0, window, cx);
    }

    pub(super) fn remove_block(&mut self, index: usize, window: &mut Window, cx: &mut App) {
        let next = remove_block_at(&mut self.blocks, index, self.active_block);
        let cursor = self.block_input.read(cx).cursor();
        self.activate(next, cursor, window, cx);
    }

    fn activate(&mut self, mut index: usize, cursor: usize, window: &mut Window, cx: &mut App) {
        if self.block_input.read(cx).is_composing() {
            return;
        }
        // 이미지로 끝나는 원문을 열거나 붙여넣어도 입력기는 카드 아래에 유지합니다.
        while matches!(self.blocks.get(index), Some(MarkdownBlock::Image { .. })) {
            index += 1;
        }
        if index == self.blocks.len() {
            self.blocks.push(MarkdownBlock::Paragraph {
                text: String::new(),
            });
        }
        let moved = self.active_block != index;
        self.active_block = index;
        self.syncing = true;
        let value = input_text(&self.blocks[index]).into_owned();
        let cursor = cursor.min(value.len());
        let placeholder = if self.blocks.len() == 1
            && matches!(self.blocks[index], MarkdownBlock::Paragraph { .. })
        {
            "메모를 입력하세요"
        } else {
            ""
        };
        self.block_input.update(cx, |input, cx| {
            if moved || input.text() != value.as_str() {
                input.set_value(value, window, cx);
            }
            input.set_placeholder(placeholder, window, cx);
            input.set_selected_range(cursor..cursor, cx);
            input.focus(window, cx);
        });
        self.syncing = false;
        self.scroll.scroll_to_item(index);
    }
}

impl StickyNoteView {
    pub(super) fn blocks_changed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.wysiwyg.edited = true;
        self.wysiwyg.task_block = None;
        if matches!(self.action_error, Some(ActionError::Task(_))) {
            self.action_error = None;
        }
        // 삭제 확인 버튼이 읽는 원문 입력기는 빈 상태가 바뀔 때만 갱신합니다.
        let body = self.current_body(cx);
        if body.trim().is_empty() != self.editor.read(cx).value().trim().is_empty() {
            self.editor
                .update(cx, |input, cx| input.set_value(body, window, cx));
        }
        self.schedule_body_save(cx);
    }

    pub(super) fn sync_block_text(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let editor = &mut self.wysiwyg;
        let value = editor.block_input.read(cx).text().to_string();
        let block = &mut editor.blocks[editor.active_block];
        if input_text(block) == value {
            return;
        }
        set_text(block, value);
        self.blocks_changed(window, cx);
    }

    fn block_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !matches!(key, "backspace" | "up" | "down") {
            return;
        }
        let editor = &mut self.wysiwyg;
        let input = editor.block_input.read(cx);
        if key == "backspace"
            && !input.is_composing()
            && input.selected_range() == (0..0)
            && matches!(
                editor.blocks[editor.active_block],
                MarkdownBlock::Paragraph { .. }
            )
            && let Some(prev) = editor.active_block.checked_sub(1)
            && let MarkdownBlock::Image { src, .. } = &editor.blocks[prev]
        {
            let src = src.clone();
            self.remove_image_block(prev, &src, window, cx);
            cx.stop_propagation();
            return;
        }
        if let Some((index, cursor)) = navigate(
            &mut editor.blocks,
            editor.active_block,
            key,
            input.selected_range(),
            input.is_composing(),
        ) {
            editor.activate(index, cursor, window, cx);
            if key == "backspace" {
                self.blocks_changed(window, cx);
            }
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn focus_end(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let editor = &mut self.wysiwyg;
        if editor.block_input.read(cx).is_composing() {
            return;
        }
        let append = matches!(
            editor.blocks.last(),
            Some(
                MarkdownBlock::Divider
                    | MarkdownBlock::Image { .. }
                    | MarkdownBlock::CodeBlock { .. }
            )
        );
        if append {
            editor.blocks.push(MarkdownBlock::Paragraph {
                text: String::new(),
            });
        }
        let last = editor.blocks.len() - 1;
        editor.activate(last, input_text(&editor.blocks[last]).len(), window, cx);
        if append {
            self.blocks_changed(window, cx);
        }
        cx.notify();
    }

    fn save_checkbox(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.blocks_changed(window, cx);
        self.body_task = None;
        self.flush(SaveScope::Body, cx);
    }

    /// 원문 블록의 체크박스 위치는 해당 블록 안에서만 유효합니다.
    pub(super) fn toggle_task(
        &mut self,
        event: &TaskToggleEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(index) = self.wysiwyg.task_block else {
            return;
        };
        let Some(MarkdownBlock::Raw { markdown }) = self.wysiwyg.blocks.get_mut(index) else {
            return;
        };
        match apply_task_toggle(markdown, event.marker_range(), event.checked()) {
            Ok(body) => {
                *markdown = body;
                if self.wysiwyg.active_block == index {
                    self.wysiwyg.activate(index, 0, window, cx);
                }
                self.save_checkbox(window, cx);
            }
            Err(error) => {
                self.action_error = Some(ActionError::Task(event.clone()));
                self.store.update(cx, |store, cx| store.report(error, cx));
                cx.notify();
            }
        }
    }
}

fn highlight(inline: InlineStyle, style: &TextViewStyle) -> HighlightStyle {
    HighlightStyle {
        font_weight: inline.bold.then_some(FontWeight::BOLD),
        font_style: inline.italic.then_some(FontStyle::Italic),
        underline: inline.underline.then_some(UnderlineStyle {
            thickness: px(layout::DIVIDER_THICKNESS),
            color: Some(style.foreground()),
            wavy: false,
        }),
        strikethrough: inline.strikethrough.then_some(StrikethroughStyle {
            thickness: px(layout::DIVIDER_THICKNESS),
            color: Some(style.muted_foreground()),
        }),
        background_color: inline.code.then_some(style.code_background()),
        ..Default::default()
    }
}

fn inline_text(text: &str, style: &TextViewStyle) -> StyledText {
    let parsed = parse_inline(text);
    StyledText::new(parsed.text).with_highlights(
        parsed
            .spans
            .into_iter()
            .map(|span| (span.range, highlight(span.style, style))),
    )
}

impl StickyNoteView {
    fn checkbox(
        index: usize,
        checked: bool,
        style: &TextViewStyle,
        size: BodyFontSize,
        cx: &Context<'_, Self>,
    ) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .h(px(size.line_height()))
            .items_center()
            .child(
                div()
                    .id(("check", index))
                    .size(px(layout::SWATCH_COMPACT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(radius::CONTROL))
                    .border_1()
                    .border_color(if checked {
                        style.link()
                    } else {
                        style.muted_foreground()
                    })
                    .cursor_pointer()
                    .when(checked, |el| {
                        el.bg(style.link())
                            .child(Icon::new(IconName::Check).xsmall().text_color(
                                if style.is_dark() {
                                    gpui_kit::black()
                                } else {
                                    gpui_kit::white()
                                },
                            ))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        if let Some(MarkdownBlock::Checklist { checked, .. }) =
                            this.wysiwyg.blocks.get_mut(index)
                        {
                            *checked = !*checked;
                            this.save_checkbox(window, cx);
                        }
                    })),
            )
    }

    fn block_row(
        &self,
        index: usize,
        block: &MarkdownBlock,
        size: BodyFontSize,
        style: &TextViewStyle,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement + use<> {
        let active = index == self.wysiwyg.active_block;
        let mut row = div()
            .flex()
            .flex_shrink_0()
            .items_start()
            .min_h(px(size.line_height()))
            .gap(px(space::SM));
        match block {
            MarkdownBlock::Heading { level, .. } => row.style().refine(&style.heading(*level)),
            MarkdownBlock::Blockquote { .. } => row.style().refine(style.blockquote_style()),
            MarkdownBlock::CodeBlock { .. } => {
                row.style().refine(style.code_block());
                row = row.font_family(cx.theme().mono_font_family.clone());
            }
            MarkdownBlock::BulletList { .. } => row = row.child("•"),
            MarkdownBlock::OrderedList { number, .. } => row = row.child(format!("{number}.")),
            MarkdownBlock::Checklist { checked, .. } => {
                row = row
                    .child(Self::checkbox(index, *checked, style, size, cx))
                    .when(*checked, |el| {
                        el.text_color(style.muted_foreground()).line_through()
                    });
            }
            _ => {}
        }
        let content = div().flex_1().min_w_0().flex().flex_col();
        let content = if active {
            content.child(Textarea::new(&self.wysiwyg.block_input))
        } else {
            match block {
                MarkdownBlock::Divider => content
                    .py(px(space::MD_PLUS))
                    .child(div().h(px(layout::DIVIDER_THICKNESS)).bg(style.border())),
                MarkdownBlock::CodeBlock { code, .. } => content.child(code.clone()),
                MarkdownBlock::Raw { markdown } => content.child(
                    TextView::markdown(("raw", index), markdown.clone())
                        .style(style.clone())
                        .on_task_toggle(cx.listener(move |this, event, window, cx| {
                            cx.stop_propagation();
                            this.wysiwyg.task_block = Some(index);
                            this.toggle_task(event, window, cx);
                        })),
                ),
                _ => content.child(inline_text(block.text().unwrap_or_default(), style)),
            }
        };
        row.id(("block", index))
            .child(content)
            .when(!active, |row| {
                row.cursor_text()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.wysiwyg.activate(index, usize::MAX, window, cx);
                        cx.notify();
                    }))
            })
    }

    pub(super) fn wysiwyg_body(
        &self,
        body: Div,
        theme: &StickyThemeColors,
        size: BodyFontSize,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let editor = &self.wysiwyg;
        let block = &editor.blocks[editor.active_block];
        let markdown = theme::sticky_markdown_style(theme, size);
        editor.block_input.update(cx, |input, _| {
            let mut style = theme::sticky_editor_style(theme);
            if matches!(
                block,
                MarkdownBlock::Checklist { checked: true, .. } | MarkdownBlock::Blockquote { .. }
            ) {
                style.foreground = theme.muted_text;
            }
            if matches!(
                block,
                MarkdownBlock::Blockquote { .. } | MarkdownBlock::CodeBlock { .. }
            ) {
                style.background = markdown.code_background();
            }
            input.set_editor_style(style);
        });

        // GPUI는 키 바인딩을 먼저 처리합니다. 입력기가 소비하기 전에 경계 이동을 처리합니다.
        body.id("block-scroll")
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&editor.scroll)
            .px(px(layout::STICKY_BODY_X))
            .py(px(layout::STICKY_BODY_Y))
            .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                this.block_key("backspace", window, cx);
            }))
            .capture_action(
                cx.listener(|this, _: &MoveUp, window, cx| this.block_key("up", window, cx)),
            )
            .capture_action(
                cx.listener(|this, _: &MoveDown, window, cx| this.block_key("down", window, cx)),
            )
            .capture_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if !event.keystroke.modifiers.modified() {
                        this.block_key(&event.keystroke.key, window, cx);
                    }
                }),
            )
            .children(editor.blocks.iter().enumerate().map(|(index, block)| {
                match block {
                    MarkdownBlock::Image { alt, src } => div()
                            .flex_shrink_0()
                            .rounded(px(radius::CARD))
                            .border_1()
                            .border_color(theme.border)
                            // 마크다운 스타일에서 종이의 surface_subtle 색상을 가져옵니다.
                            .bg(markdown.code_background())
                            .overflow_hidden()
                            .child(self.render_image_block(index, alt, src, theme, cx))
                            .into_any_element(),
                    _ => self
                        .block_row(index, block, size, &markdown, cx)
                        .into_any_element(),
                }
            }))
            .child(
                div()
                    .id("block-end")
                    .flex_1()
                    .min_h(px(size.line_height()))
                    .cursor_text()
                    .on_click(cx.listener(|this, _, window, cx| this.focus_end(window, cx))),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use sticky_memo_domain::{InlineFormat, StickyColor, toggle_inline_format};

    use super::*;

    const SRC: &str = "sticky-attachment://photo.png";

    #[test]
    fn image_replaces_empty_paragraph_and_leaves_a_typing_line() {
        let mut blocks = parse_blocks("");
        let next = insert_image_block(&mut blocks, 0, "사진", SRC.into());
        assert_eq!(next, 1);
        assert_eq!(blocks, parse_blocks(&format!("![사진]({SRC})\n")));
    }

    #[test]
    fn image_follows_active_block_and_preserves_surrounding_text() {
        for body in ["# 제목\n뒤", "# 제목\n\n뒤"] {
            let mut blocks = parse_blocks(body);
            let next = insert_image_block(&mut blocks, 0, "사진", SRC.into());
            assert_eq!(next, 2);
            assert_eq!(
                blocks,
                parse_blocks(&format!("# 제목\n![사진]({SRC})\n\n뒤"))
            );
        }
    }

    #[test]
    fn removing_an_image_keeps_an_editable_paragraph() {
        let mut blocks = parse_blocks(&format!("![사진]({SRC})"));
        assert_eq!(remove_block_at(&mut blocks, 0, 0), 0);
        assert_eq!(blocks, parse_blocks(""));

        let mut blocks = parse_blocks(&format!("# 제목\n![사진]({SRC})"));
        assert_eq!(remove_block_at(&mut blocks, 1, 0), 0);
        assert_eq!(blocks, parse_blocks("# 제목\n"));
    }

    #[test]
    fn removing_one_image_preserves_the_other_reference_and_active_text() {
        let mut blocks = parse_blocks(&format!("![앞]({SRC})\n본문\n![뒤]({SRC})"));
        assert_eq!(remove_block_at(&mut blocks, 0, 1), 0);
        assert_eq!(serialize_blocks(&blocks), format!("본문\n![뒤]({SRC})"));
        assert_eq!(remove_block_at(&mut blocks, 1, 0), 0);
        assert_eq!(blocks, parse_blocks("본문"));
    }

    #[test]
    fn arrows_skip_image_cards_in_both_directions() {
        let mut blocks = parse_blocks(&format!("앞\n![사진]({SRC})\n![그림]({SRC})\n뒤"));
        assert_eq!(navigate(&mut blocks, 0, "down", 3..3, false), Some((3, 0)));
        assert_eq!(navigate(&mut blocks, 3, "up", 0..0, false), Some((0, 3)));
    }

    #[test]
    fn composing_only_updates_text_and_never_navigates() {
        let mut blocks = parse_blocks("앞\n\n뒤");
        for text in ["# 한", "한\n글", "- [x] 한\n두\n세"] {
            assert_eq!(
                change_block(&mut blocks, 1, text.into(), text.len(), true),
                None
            );
            assert_eq!(blocks.len(), 3);
            assert_eq!(blocks[1], MarkdownBlock::Paragraph { text: text.into() });
            for (key, cursor) in [("backspace", 0), ("up", 0), ("down", text.len())] {
                assert_eq!(navigate(&mut blocks, 1, key, cursor..cursor, true), None);
            }
            assert_eq!(serialize_blocks(&blocks), format!("앞\n{text}\n뒤"));
        }
        assert_eq!(
            change_block(&mut blocks, 1, "# 한".into(), 5, false),
            Some((1, 3))
        );
        assert!(matches!(blocks[1], MarkdownBlock::Heading { level: 1, .. }));
    }

    #[test]
    fn typed_bullet_can_become_a_checklist_and_continue_on_enter() {
        let mut blocks = parse_blocks("");
        assert_eq!(
            change_block(&mut blocks, 0, "- ".into(), 2, false),
            Some((0, 0))
        );
        assert_eq!(
            change_block(&mut blocks, 0, "[x] ".into(), 4, false),
            Some((0, 0))
        );
        assert_eq!(
            change_block(&mut blocks, 0, "장\n보기".into(), 4, false),
            Some((1, 0))
        );
        assert_eq!(serialize_blocks(&blocks), "- [x] 장\n- [ ] 보기");
        assert_eq!(
            change_block(&mut blocks, 1, "\n".into(), 1, false),
            Some((1, 0))
        );
        assert_eq!(serialize_blocks(&blocks), "- [x] 장\n");
    }

    #[test]
    fn multiline_paste_replaces_one_block_and_focuses_last_utf8_byte() {
        let mut blocks = parse_blocks("앞\n대상\n뒤");
        let paste = "## 제목\n- [ ] 점검\n> 밑줄";
        assert_eq!(
            change_block(&mut blocks, 1, paste.into(), paste.len(), false),
            Some((3, "밑줄".len()))
        );
        assert_eq!(serialize_blocks(&blocks), format!("앞\n{paste}\n뒤"));
        assert!(matches!(blocks[1], MarkdownBlock::Heading { level: 2, .. }));
        assert!(matches!(
            blocks[2],
            MarkdownBlock::Checklist { checked: false, .. }
        ));
        assert!(matches!(blocks[3], MarkdownBlock::Blockquote { .. }));
    }

    #[test]
    fn code_and_raw_keep_newlines_and_arrows_respect_inner_lines() {
        for source in ["```rs\nx\n```", "a|b\n-|-"] {
            let mut blocks = parse_blocks(&format!("앞\n{source}\n뒤"));
            let text = "한\n글\n끝";
            assert_eq!(change_block(&mut blocks, 1, text.into(), 4, false), None);
            assert_eq!(blocks[1].text(), Some(text));
            assert_eq!(navigate(&mut blocks, 1, "up", 4..4, false), None);
            assert_eq!(navigate(&mut blocks, 1, "down", 4..4, false), None);
            assert_eq!(navigate(&mut blocks, 1, "up", 0..0, false), Some((0, 3)));
            assert_eq!(navigate(&mut blocks, 1, "down", 8..8, false), Some((2, 0)));
        }
    }

    #[test]
    fn backspace_requires_an_empty_selection_and_preserves_join_offset() {
        let mut blocks = parse_blocks("앞\n2. 한글");
        for key in ["backspace", "up", "down"] {
            assert_eq!(navigate(&mut blocks, 1, key, 0..3, false), None);
        }
        assert_eq!(navigate(&mut blocks, 1, "backspace", 3..3, false), None);
        assert_eq!(
            navigate(&mut blocks, 1, "backspace", 0..0, false),
            Some((1, 0))
        );
        assert_eq!(
            navigate(&mut blocks, 1, "backspace", 0..0, false),
            Some((0, 3))
        );
        assert_eq!(serialize_blocks(&blocks), "앞한글");
    }

    #[test]
    fn formatting_a_selection_keeps_the_block_marker_and_uses_paper_colors() {
        let mut blocks = parse_blocks("## 본문");
        let (text, range) =
            toggle_inline_format(&input_text(&blocks[0]), 0..6, InlineFormat::Underline);
        assert_eq!(&text[range], "본문");
        set_text(&mut blocks[0], text);
        assert_eq!(serialize_blocks(&blocks), "## <u>본문</u>");
        let paper = theme::sticky_theme(StickyColor::Mint);
        let style = theme::sticky_markdown_style(&paper, BodyFontSize::Large);
        let parsed = parse_inline("**<u>*한*</u>** ~~글~~ `코드`");
        let first = highlight(parsed.spans[0].style, &style);
        assert_eq!(first.font_weight, Some(FontWeight::BOLD));
        assert_eq!(first.font_style, Some(FontStyle::Italic));
        assert_eq!(first.underline.unwrap().color, Some(paper.text));
        assert_eq!(
            highlight(parsed.spans[1].style, &style)
                .strikethrough
                .unwrap()
                .color,
            Some(paper.muted_text)
        );
        assert_eq!(
            highlight(parsed.spans[2].style, &style).background_color,
            Some(style.code_background())
        );
    }
}
