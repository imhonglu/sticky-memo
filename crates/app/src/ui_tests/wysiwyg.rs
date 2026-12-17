//! 블록 편집과 마크다운 원문, 한글 조합 중의 입력을 검증합니다.

use gpui_kit::{
    EntityInputHandler as _, Modifiers, TestAppContext, VisualTestContext, base::input::Backspace,
    point, px, test::TestWindowExt,
};

use sticky_memo_domain::MarkdownBlock;

use super::{Fixture, attachments::PNG, finish_autosave};
use crate::shortcuts::{ToggleBold, TogglePreview};
use crate::theme::{layout, space};

#[gpui_kit::test]
fn typing_promotes_heading_and_continues_checklist(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    app.interact(cx, |window, cx| window.input("# 제목", cx));
    assert!(matches!(
        app.blocks(cx).as_slice(),
        [MarkdownBlock::Heading { level: 1, text }] if text == "제목"
    ));
    app.interact(cx, |window, cx| window.press("enter", cx));
    app.interact(cx, |window, cx| window.input("- [ ] 할 일", cx));
    app.interact(cx, |window, cx| window.press("enter", cx));
    assert!(matches!(
        app.blocks(cx).as_slice(),
        [
            MarkdownBlock::Heading { level: 1, .. },
            MarkdownBlock::Checklist { checked: false, text },
            MarkdownBlock::Checklist { checked: false, text: next }
        ] if text == "할 일" && next.is_empty()
    ));
    // 체크박스는 관찰 대상에 등록되지 않은 div이므로 활성 입력란 옆의 중앙을 클릭합니다.
    app.interact(cx, |window, cx| window.press("up", cx));
    app.interact(cx, TestWindowExt::render_frame);
    let bounds = app
        .input(cx)
        .read_with(cx, |input, _| input.text_bounds().unwrap());
    let center = point(
        bounds.origin.x - px(space::SM + layout::SWATCH_COMPACT / 2.0),
        bounds.center().y,
    );
    VisualTestContext::from_window(app.window, cx).simulate_click(center, Modifiers::default());
    cx.run_until_parked();
    app.assert_saved(cx, "# 제목\n- [x] 할 일\n- [ ] ");
}

#[gpui_kit::test]
fn backspace_merges_paragraphs_at_the_start(cx: &mut TestAppContext) {
    let app = Fixture::open("앞\n뒤", cx);
    app.interact(cx, |window, cx| window.press("down", cx));
    app.interact(cx, |window, cx| window.press("backspace", cx));
    assert!(matches!(
        app.blocks(cx).as_slice(),
        [MarkdownBlock::Paragraph { text }] if text == "앞뒤"
    ));
    finish_autosave(cx);
    app.assert_saved(cx, "앞뒤");
}

#[gpui_kit::test]
fn format_buttons_toggle_selected_korean_text_and_save(cx: &mut TestAppContext) {
    let app = Fixture::open("한글", cx);
    let input = app.input(cx);
    for (button, formatted) in [("B", "**한글**"), ("I", "*한글*"), ("U", "<u>한글</u>")] {
        input.update(cx, |input, cx| {
            input.set_selected_range(0.."한글".len(), cx);
        });
        for expected in [formatted, "한글"] {
            app.interact(cx, |window, cx| window.click(button, cx));
            input.read_with(cx, |input, _| {
                assert_eq!(input.value().as_ref(), expected);
                assert_eq!(input.selected_value().as_ref(), "한글");
            });
            finish_autosave(cx);
            app.assert_saved(cx, expected);
        }
    }
}

#[gpui_kit::test]
fn raw_round_trip_preserves_markers_and_pending_edits(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    app.interact(cx, |window, cx| window.input("# 제목", cx));
    app.interact(cx, |window, cx| window.click("sticky-raw", cx));
    app.assert_saved(cx, "# 제목");
    app.view(cx).read_with(cx, |view, cx| {
        assert!(view.blocks().is_none());
        assert_eq!(view.input().read(cx).value().as_ref(), "# 제목");
    });

    let source = "# 제목\n\n* **강조**\n- [X] 완료\n";
    let raw = app.input(cx);
    app.interact(cx, |window, cx| {
        raw.update(cx, |input, cx| input.replace_all(source, window, cx));
    });
    app.interact(cx, |window, cx| window.click("sticky-raw", cx));
    app.assert_saved(cx, source);
    assert!(matches!(
        &app.blocks(cx)[0],
        MarkdownBlock::Heading { level: 1, text } if text == "제목"
    ));
    app.interact(cx, |window, cx| window.click("sticky-raw", cx));
    app.view(cx).read_with(cx, |view, cx| {
        assert!(view.blocks().is_none());
        assert_eq!(view.input().read(cx).value().as_ref(), source);
    });
    app.assert_saved(cx, source);
}

#[gpui_kit::test]
fn backspace_during_preedit_does_not_merge_paragraphs(cx: &mut TestAppContext) {
    let app = Fixture::open("앞\n뒤", cx);
    app.interact(cx, |window, cx| window.press("down", cx));
    let input = app.input(cx);
    app.interact(cx, |window, cx| {
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "한", Some(0..0), window, cx);
        });
    });
    input.read_with(cx, |input, _| {
        assert!(input.is_composing());
        assert_eq!(input.selected_range(), 0..0);
        assert_eq!(input.value().as_ref(), "한뒤");
    });
    // GPUI 입력기가 조합 문자를 지울 수 있어도 앱은 문단 경계를 유지해야 합니다.
    cx.dispatch_action(app.window, Backspace);
    assert!(matches!(
        app.blocks(cx).as_slice(),
        [MarkdownBlock::Paragraph { text: first }, MarkdownBlock::Paragraph { text: second }]
            if first == "앞" && second.ends_with("뒤")
    ));
}

#[gpui_kit::test]
fn korean_preedit_guards_blocks_actions_and_paste_until_commit(cx: &mut TestAppContext) {
    let app = Fixture::open("앞\n", cx);
    app.interact(cx, |window, cx| window.press("down", cx));
    let input = app.input(cx);
    for marked in ["한\n글", "# 한"] {
        app.interact(cx, |window, cx| {
            input.update(cx, |input, cx| {
                input.replace_and_mark_text_in_range(None, marked, Some(0..0), window, cx);
            });
        });
        let assert_marked = |cx: &TestAppContext, step: &str| {
            input.read_with(cx, |input, _| {
                assert!(input.is_composing(), "{step}: {:?}", input.value());
                assert_eq!(input.selected_range(), 0..0);
                assert_eq!(input.value().as_ref(), marked);
            });
            assert!(matches!(
                app.blocks(cx).as_slice(),
                [MarkdownBlock::Paragraph { text: first }, MarkdownBlock::Paragraph { text }]
                    if first == "앞" && text == marked
            ));
        };
        assert_marked(cx, "조합 시작");
        cx.dispatch_action(app.window, TogglePreview);
        assert_marked(cx, "TogglePreview");
        cx.dispatch_action(app.window, ToggleBold);
        assert_marked(cx, "ToggleBold");
        app.paste_png(cx);
        assert_marked(cx, "Paste");
        assert!(!app.data_dir.join("attachments").try_exists().unwrap());
    }
    app.interact(cx, |window, cx| {
        input.update(cx, |input, cx| {
            input.replace_text_in_range(None, "# 한", window, cx);
        });
    });
    input.read_with(cx, |input, _| assert!(!input.is_composing()));
    assert!(matches!(
        &app.blocks(cx)[1],
        MarkdownBlock::Heading { level: 1, text } if text == "한"
    ));
    app.interact(cx, |window, cx| window.input("글", cx));
    assert!(matches!(
        &app.blocks(cx)[1],
        MarkdownBlock::Heading { level: 1, text } if text == "한글"
    ));
    finish_autosave(cx);
    app.assert_saved(cx, "앞\n# 한글");

    input.update(cx, |input, cx| {
        input.set_selected_range(0.."한글".len(), cx);
    });
    for expected in ["**한글**", "한글"] {
        cx.dispatch_action(app.window, ToggleBold);
        input.read_with(cx, |input, _| {
            assert_eq!(input.value().as_ref(), expected);
            assert_eq!(input.selected_value().as_ref(), "한글");
        });
    }
    app.paste_png(cx);
    let (body, _) = app.assert_attachment(cx, "앞\n# 한글\n", "png", PNG);
    assert!(matches!(&app.blocks(cx)[2], MarkdownBlock::Image { .. }));

    cx.dispatch_action(app.window, TogglePreview);
    app.view(cx).read_with(cx, |view, cx| {
        assert!(view.blocks().is_none());
        assert_eq!(view.input().read(cx).value().as_ref(), body);
    });
}
