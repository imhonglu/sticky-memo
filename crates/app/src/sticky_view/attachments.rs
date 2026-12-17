//! 클립보드 이미지를 메모에 첨부하고 현재 메모의 로컬 이미지만 표시합니다.

use std::{fs, path::Path};

use gpui_kit::{
    AnyElement, AssetSource as _, ClipboardEntry, ClipboardItem, ImageFormat, Window,
    assets::{IconName, icon_assets},
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px,
};

use sticky_memo_domain::{MarkdownBlock, NoteId};
use sticky_memo_storage::{
    ATTACHMENT_URI_PREFIX, AttachmentFormat, delete_note_attachment,
    resolve_local_note_attachment_path, save_note_attachment,
};

use super::{StickyNoteView, save::SaveScope};
use crate::theme::{StickyThemeColors, radius, space, sticky_danger_button, typography};

// GPUI 기본 에셋에 없는 이미지 아이콘 하나만 포함합니다.
icon_assets!(AttachmentIcons, [ImageOff]);

fn clipboard_image(item: &ClipboardItem) -> Option<(AttachmentFormat, Vec<u8>)> {
    // 표를 복사하면 미리보기 이미지가 텍스트보다 먼저 들어올 수도 있습니다.
    if item.entries().iter().any(
        |entry| matches!(entry, ClipboardEntry::String(value) if !value.text().trim().is_empty()),
    ) {
        return None;
    }
    let image = item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::Image(image) => Some(image),
        _ => None,
    })?;
    let format = match image.format() {
        ImageFormat::Png => AttachmentFormat::Png,
        ImageFormat::Jpeg => AttachmentFormat::Jpeg,
        ImageFormat::Gif => AttachmentFormat::Gif,
        ImageFormat::Webp => AttachmentFormat::Webp,
        ImageFormat::Bmp => AttachmentFormat::Bmp,
        ImageFormat::Tiff => AttachmentFormat::Tiff,
        ImageFormat::Svg | ImageFormat::Ico | ImageFormat::Pnm => return None,
    };
    Some((format, image.bytes().to_vec()))
}

// 두 경로가 다르다고 확정할 수 없는 경우에는 파일을 보존합니다.
fn may_be_same_file(candidate: &Path, target: &Path) -> bool {
    !matches!(
        (fs::canonicalize(candidate), fs::canonicalize(target)),
        (Ok(candidate), Ok(target)) if candidate != target
    )
}

fn body_references_same_attachment(
    body: &str,
    dir: &Path,
    note_id: NoteId,
    src: &str,
    target_path: &Path,
) -> bool {
    if body.contains(src) {
        return true;
    }
    // 저장소가 허용하는 접두사에서만 시작하고 get으로 UTF-8 경계를 확인합니다.
    body.match_indices(ATTACHMENT_URI_PREFIX)
        .filter_map(|(start, _)| body.get(start..start + src.len()))
        .filter(|candidate| candidate.eq_ignore_ascii_case(src))
        .filter_map(|candidate| resolve_local_note_attachment_path(dir, note_id, candidate))
        .any(|candidate_path| may_be_same_file(&candidate_path, target_path))
}

fn can_delete_attachment(
    dir: &Path,
    note_id: NoteId,
    src: &str,
    saved_body: &str,
    current_body: impl FnOnce() -> String,
) -> bool {
    let Some(target_path) = resolve_local_note_attachment_path(dir, note_id, src) else {
        return false;
    };
    // 창 추적이 끝나면 저장을 건너뛰고도 성공을 반환하므로 실제 저장된 본문과 대조합니다.
    let body = current_body();
    body == saved_body && !body_references_same_attachment(&body, dir, note_id, src, &target_path)
}

impl StickyNoteView {
    pub(super) fn try_paste_image(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some((format, bytes)) = cx.read_from_clipboard().as_ref().and_then(clipboard_image)
        else {
            return false;
        };
        let input = if self.raw_mode {
            &self.editor
        } else {
            &self.wysiwyg.block_input
        };
        if input.read(cx).is_composing() {
            return true;
        }
        let Some(data_dir) = self.store.read(cx).attachment_data_dir() else {
            self.store.update(cx, |store, cx| {
                store.report("이미지를 저장할 데이터 경로를 찾을 수 없습니다.", cx);
            });
            return true;
        };
        let uri = match save_note_attachment(data_dir, self.note_id, format, &bytes) {
            Ok(uri) => uri,
            Err(error) => {
                self.store.update(cx, |store, cx| store.report(error, cx));
                return true;
            }
        };
        if self.raw_mode {
            self.editor.update(cx, |editor, cx| {
                let markdown = format!("![이미지]({uri})\n");
                if editor.selected_range().is_empty() {
                    editor.insert(markdown, window, cx);
                } else {
                    editor.replace(markdown, window, cx);
                }
            });
            self.schedule_body_save(cx);
        } else {
            self.wysiwyg.insert_image("이미지", uri, window, cx);
            self.blocks_changed(window, cx);
        }
        self.body_task = None;
        self.flush(SaveScope::Body, cx);
        cx.notify();
        true
    }

    pub(super) fn render_image_block(
        &self,
        index: usize,
        alt: &str,
        src: &str,
        theme: &StickyThemeColors,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let path = self
            .store
            .read(cx)
            .attachment_data_dir()
            .and_then(|dir| resolve_local_note_attachment_path(dir, self.note_id, src));
        let fallback = || {
            let icon = AttachmentIcons
                .load(&IconName::ImageOff.path())
                .ok()
                .flatten()
                .map_or_else(
                    || Icon::new(IconName::File),
                    |svg| Icon::default().data(&svg),
                );
            div()
                .flex()
                .items_center()
                .gap(px(space::XS))
                .p(px(space::MD))
                .child(icon.small())
                .child("이미지를 표시할 수 없습니다")
                .into_any_element()
        };
        let preview = match path {
            Some(path) => gpui_kit::img(path)
                .w_full()
                .max_h(px(260.0))
                .object_fit(gpui_kit::ObjectFit::Contain)
                .with_fallback(fallback)
                .into_any_element(),
            None => fallback(),
        };
        let src = src.to_owned();
        let delete = Button::new(("delete-image", index))
            .small()
            .rounded(px(radius::CONTROL))
            .custom(sticky_danger_button(theme, cx))
            .icon(IconName::Trash)
            .tooltip("이미지 삭제")
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.remove_image_block(index, &src, window, cx);
            }));
        div()
            .flex()
            .flex_col()
            .text_color(theme.muted_text)
            .text_size(px(typography::CAPTION.size))
            .line_height(px(typography::CAPTION.line_height))
            .child(preview)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::XS))
                    .pl(px(space::MD))
                    .pr(px(space::XS))
                    .py(px(space::XXS))
                    .bg(theme.header)
                    .child(div().flex_1().min_w_0().truncate().child(alt.to_owned()))
                    .child(delete),
            )
            .into_any_element()
    }

    pub(super) fn remove_image_block(
        &mut self,
        index: usize,
        src: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.raw_mode
            || self.wysiwyg.block_input.read(cx).is_composing()
            || !matches!(self.wysiwyg.blocks.get(index), Some(MarkdownBlock::Image { src: current, .. }) if current == src)
        {
            return;
        }
        self.wysiwyg.remove_block(index, window, cx);
        self.blocks_changed(window, cx);
        self.body_task = None;
        if !self.flush(SaveScope::Body, cx) {
            return;
        }
        let store = self.store.read(cx);
        if let Some(dir) = store.attachment_data_dir()
            && let Some(note) = store.note(self.note_id)
            && can_delete_attachment(dir, self.note_id, src, &note.body, || self.current_body(cx))
            && let Err(error) = delete_note_attachment(dir, self.note_id, src)
        {
            tracing::warn!(id = %self.note_id, ?error, "사용하지 않는 첨부 파일을 삭제하지 못했습니다.");
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::Image;

    use super::*;

    fn image(format: ImageFormat) -> ClipboardEntry {
        Image::from_bytes(format, vec![1, 2, 3]).into()
    }

    struct TestDataDir(std::path::PathBuf);

    impl Drop for TestDataDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn attachment_references_follow_the_volume_case_rules() {
        let id = NoteId::new();
        let dir = std::env::temp_dir().join(format!("sticky-memo-attachment-{id}"));
        fs::create_dir(&dir).unwrap();
        let data = TestDataDir(dir);
        let dir = &data.0;
        let files = dir.join("attachments").join(id.to_string());
        fs::create_dir_all(&files).unwrap();
        let target = files.join("photo.png");
        fs::write(&target, b"first").unwrap();
        let other = files.join("other.png");
        assert!(may_be_same_file(&other, &target));
        fs::write(&other, b"other").unwrap();
        assert!(!may_be_same_file(&other, &target));
        let src = "sticky-attachment://photo.png";
        let references = |body| body_references_same_attachment(body, dir, id, src, &target);
        assert!(references("앞![사진](sticky-attachment://photo.png)뒤"));
        assert!(!references("sticky-attachment://other.png"));
        assert!(!references("sticky-attachment://photo.p한글"));
        assert!(!references("sticky-attachment://photo.PNG"));
        assert!(!can_delete_attachment(dir, id, src, src, String::new));

        let alternate = files.join("PHOTO.png");
        let body = "앞 sticky-attachment://photo.PNG\n![사진](sticky-attachment://PHOTO.png)\n뒤";
        if alternate.try_exists().unwrap() {
            assert!(references(body));
        } else {
            assert!(!references(body));
            fs::write(&alternate, b"second").unwrap();
            assert!(!references(body));
        }
    }

    #[test]
    fn invalid_image_sources_skip_reading_the_body() {
        let id = NoteId::new();
        let dir = std::env::temp_dir();
        for prefix in ["https://example.com/", ATTACHMENT_URI_PREFIX] {
            let src = format!("{prefix}{}.png", "a".repeat(100_000));
            assert!(!can_delete_attachment(&dir, id, &src, "", || {
                panic!("로컬 첨부가 아닌 경우 본문을 읽으면 안 됩니다.")
            }));
        }
    }

    #[test]
    fn fallback_icon_is_embedded() {
        let svg = AttachmentIcons
            .load(&IconName::ImageOff.path())
            .unwrap()
            .unwrap();
        assert!(svg.windows(4).any(|part| part == b"<svg"));
    }

    #[test]
    fn extracts_png_bytes() {
        let item = ClipboardItem::from(image(ImageFormat::Png));
        assert_eq!(
            clipboard_image(&item),
            Some((AttachmentFormat::Png, vec![1, 2, 3]))
        );
    }

    #[test]
    fn extracts_jpeg_before_other_images() {
        let item = ClipboardItem {
            entries: vec![image(ImageFormat::Jpeg), image(ImageFormat::Png)],
        };
        assert_eq!(
            clipboard_image(&item),
            Some((AttachmentFormat::Jpeg, vec![1, 2, 3]))
        );
    }

    #[test]
    fn extracts_bmp_gif_webp_and_tiff() {
        for (format, expected) in [
            (ImageFormat::Bmp, AttachmentFormat::Bmp),
            (ImageFormat::Gif, AttachmentFormat::Gif),
            (ImageFormat::Webp, AttachmentFormat::Webp),
            (ImageFormat::Tiff, AttachmentFormat::Tiff),
        ] {
            assert_eq!(
                clipboard_image(&image(format).into()),
                Some((expected, vec![1, 2, 3]))
            );
        }
    }

    #[test]
    fn table_text_takes_precedence_even_after_an_image() {
        let item = ClipboardItem {
            entries: vec![image(ImageFormat::Png), String::from("열1\t열2\n").into()],
        };
        assert_eq!(clipboard_image(&item), None);
    }

    #[test]
    fn whitespace_does_not_hide_an_image() {
        let mut item = ClipboardItem::new_string(" \t\n".into());
        item.entries.push(image(ImageFormat::Png));
        assert_eq!(
            clipboard_image(&item),
            Some((AttachmentFormat::Png, vec![1, 2, 3]))
        );
    }

    #[test]
    fn unsupported_first_image_is_ignored() {
        for format in [ImageFormat::Svg, ImageFormat::Ico, ImageFormat::Pnm] {
            let item = ClipboardItem {
                entries: vec![image(format), image(ImageFormat::Png)],
            };
            assert_eq!(clipboard_image(&item), None);
        }
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(
            clipboard_image(&ClipboardItem::new_string("본문".into())),
            None
        );
    }
}
