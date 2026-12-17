//! 가상 클립보드에서 삽입한 이미지의 본문·첨부 파일 수명 주기를 검증합니다.

use std::{fs, path::PathBuf};

use gpui_kit::{
    ClipboardEntry, ClipboardItem, DevicePixels, Image, ImageFormat, ImgResourceLoader, Resource,
    TestAppContext, base::input::Paste, size, test::TestWindowExt,
};

use sticky_memo_domain::{MarkdownBlock, NoteId};

use super::{Fixture, finish_autosave};

// 1×1 회색조 + 알파 PNG와 4바이트 경계까지 패딩한 1×1 24비트 BMP입니다.
pub(super) const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\
    \x08\x04\0\0\0\xb5\x1c\x0c\x02\0\0\0\x0bIDAT\x78\xda\x63\x64\xf8\x0f\
    \0\x01\x05\x01\x01\x27\x18\xe3\x66\0\0\0\0IEND\xae\x42\x60\x82";
const BMP: &[u8] = b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0\
    \x28\0\0\0\x01\0\0\0\x01\0\0\0\x01\0\x18\0\0\0\0\0\x04\0\0\0\
    \0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xff\0\0\0";

fn image(format: ImageFormat, bytes: &[u8]) -> ClipboardEntry {
    ClipboardEntry::Image(Image::from_bytes(format, bytes.to_vec()))
}

impl Fixture {
    pub(super) fn paste_png(&self, cx: &mut TestAppContext) {
        cx.write_to_clipboard(ClipboardItem::from(image(ImageFormat::Png, PNG)));
        cx.dispatch_action(self.window, Paste);
    }

    pub(super) fn assert_attachment(
        &self,
        cx: &TestAppContext,
        prefix: &str,
        ext: &str,
        bytes: &[u8],
    ) -> (String, PathBuf) {
        let body = self.saved_note(cx).body;
        let filename = body
            .strip_prefix(prefix)
            .and_then(|s| s.strip_prefix("![이미지](sticky-attachment://"))
            .and_then(|s| s.strip_suffix(")\n"))
            .expect("저장된 이미지 마크다운");
        let (stem, suffix) = filename.split_once('.').unwrap();
        assert!(stem.parse::<NoteId>().is_ok());
        assert_eq!(suffix, ext);
        let path = self
            .data_dir
            .join("attachments")
            .join(self.id.to_string())
            .join(filename);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        (body, path)
    }

    fn assert_image_card(&self, cx: &mut TestAppContext, ext: &str, bytes: &[u8]) -> PathBuf {
        let (_, path) = self.assert_attachment(cx, "", ext, bytes);
        let filename = path.file_name().unwrap().to_str().unwrap();
        assert!(matches!(
            self.blocks(cx).as_slice(),
            [MarkdownBlock::Image { alt, src }, MarkdownBlock::Paragraph { text }]
                if alt == "이미지" && src == &format!("sticky-attachment://{filename}")
                    && text.is_empty()
        ));
        self.interact(cx, TestWindowExt::render_frame);
        // 대체 UI만 렌더링해도 프레임은 성공하므로 카드가 요청한 이미지도 확인합니다.
        let resource = Resource::Path(path.as_path().into());
        cx.update(|cx| {
            assert!(cx.has_asset::<ImgResourceLoader>(&resource));
            let image = cx
                .fetch_asset::<ImgResourceLoader>(&resource)
                .unwrap()
                .unwrap();
            assert_eq!(image.size(0), size(DevicePixels(1), DevicePixels(1)));
        });
        path
    }

    fn assert_image_removed(&self, cx: &TestAppContext, path: &std::path::Path) {
        self.assert_saved(cx, "");
        assert!(!path.try_exists().unwrap());
        assert!(
            matches!(self.blocks(cx).as_slice(), [MarkdownBlock::Paragraph { text }] if text.is_empty())
        );
    }
}

#[gpui_kit::test]
fn png_renders_and_delete_button_removes_file(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    app.paste_png(cx);
    let path = app.assert_image_card(cx, "png", PNG);
    app.interact(cx, |window, cx| window.click(("delete-image", 0_usize), cx));
    app.assert_image_removed(cx, &path);
}

#[gpui_kit::test]
fn deleting_one_image_keeps_the_file_referenced_with_different_case(cx: &mut TestAppContext) {
    let app = Fixture::open(
        "![첫째](sticky-attachment://photo.png)\n![둘째](sticky-attachment://PHOTO.png)\n",
        cx,
    );
    let dir = app.data_dir.join("attachments").join(app.id.to_string());
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("photo.png");
    fs::write(&path, PNG).unwrap();
    let remaining = dir.join("PHOTO.png");
    let case_sensitive = !remaining.try_exists().unwrap();
    if case_sensitive {
        fs::write(&remaining, PNG).unwrap();
    }

    app.interact(cx, |window, cx| window.click(("delete-image", 0_usize), cx));
    app.assert_saved(cx, "![둘째](sticky-attachment://PHOTO.png)\n");
    assert!(matches!(
        app.blocks(cx).as_slice(),
        [MarkdownBlock::Image { alt, src }, MarkdownBlock::Paragraph { text }]
            if alt == "둘째" && src == "sticky-attachment://PHOTO.png" && text.is_empty()
    ));
    assert_eq!(fs::read(remaining).unwrap(), PNG);
    assert_eq!(path.try_exists().unwrap(), !case_sensitive);
}

#[gpui_kit::test]
fn bmp_is_removed_by_backspace_in_following_paragraph(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    cx.write_to_clipboard(ClipboardItem::from(image(ImageFormat::Bmp, BMP)));
    cx.dispatch_action(app.window, Paste);
    let path = app.assert_image_card(cx, "bmp", BMP);
    app.interact(cx, |window, cx| window.press("backspace", cx));
    app.assert_image_removed(cx, &path);
}

#[gpui_kit::test]
fn text_takes_priority_even_after_png(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    cx.write_to_clipboard(ClipboardItem {
        entries: vec![image(ImageFormat::Png, PNG), String::from("표 내용").into()],
    });
    cx.dispatch_action(app.window, Paste);
    app.input(cx).read_with(cx, |input, _| {
        assert_eq!(input.value().as_ref(), "표 내용");
    });
    finish_autosave(cx);
    app.assert_saved(cx, "표 내용");
    assert!(!app.data_dir.join("attachments").try_exists().unwrap());
}

#[gpui_kit::test]
fn raw_paste_inserts_and_saves_png_markdown(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    app.interact(cx, |window, cx| window.click("sticky-raw", cx));
    app.interact(cx, TestWindowExt::render_frame);
    app.view(cx)
        .read_with(cx, |view, _| assert!(view.blocks().is_none()));
    app.paste_png(cx);
    let (body, _) = app.assert_attachment(cx, "", "png", PNG);
    app.view(cx).read_with(cx, |view, cx| {
        assert!(view.blocks().is_none());
        assert_eq!(view.input().read(cx).value().as_ref(), body);
    });
}
