//! 블록 편집과 마크다운 원문, 한글 조합 중의 입력과 색상 선택을 검증합니다.

use std::time::Duration;

use gpui_kit::{
    EntityInputHandler as _, Focusable as _, Role, TestAppContext,
    base::input::Backspace,
    test::{TestAppContextExt as _, TestWindowExt},
};

use sticky_memo_domain::{MarkdownBlock, NoteColor, StickyColor};

use super::{Fixture, attachments::PNG, finish_autosave};
use crate::{
    app_state::AppStore,
    shortcuts::{ToggleBold, TogglePreview},
};

#[gpui_kit::test]
async fn sticky_swatch_keeps_one_color_and_dismisses_on_reselection(cx: &mut TestAppContext) {
    let app = Fixture::open("회의록", cx);
    let cream = NoteColor::BuiltIn(StickyColor::Yellow);
    let sage = NoteColor::BuiltIn(StickyColor::Mint);
    assert_eq!(app.saved_note(cx).color, sage);

    for selected in [false, true] {
        app.interact(cx, |window, cx| window.click("color", cx));
        cx.wait_for(app.window, Duration::from_secs(1), |window, _| {
            window
                .try_find(cream.to_string())
                .is_some_and(|el| el.visible())
        })
        .await;
        app.interact(cx, |window, cx| {
            let swatch = window.find(cream.to_string());
            assert_eq!(swatch.role(), Some(Role::Button));
            assert_eq!(swatch.label(), Some("크림"));
            assert_eq!(swatch.checked(), Some(selected));
            assert_eq!(window.find(sage.to_string()).checked(), Some(!selected));
            window.click(cream.to_string(), cx);
        });
        cx.wait_for(app.window, Duration::from_secs(1), |window, _| {
            window.try_find(cream.to_string()).is_none()
        })
        .await;
        assert_eq!(app.saved_note(cx).color, cream);
    }
}

#[gpui_kit::test]
fn hub_swatch_toggles_filter_by_click_and_keyboard(cx: &mut TestAppContext) {
    let app = Fixture::open("회의록", cx);
    app.store.update(cx, AppStore::open_or_focus_hub);
    cx.run_until_parked();
    let hub = cx.windows().into_iter().find(|w| *w != app.window).unwrap();
    let cream = NoteColor::BuiltIn(StickyColor::Yellow);
    for (key, filtered) in [
        (None, true),
        (None, false),
        (Some("enter"), true),
        (Some("space"), false),
    ] {
        hub.update(cx, |_, window, cx| {
            window.render_frame(cx);
            if let Some(key) = key {
                if key == "space" {
                    window.press("tab", cx);
                    window.render_frame(cx);
                    let sage = NoteColor::BuiltIn(StickyColor::Mint);
                    assert_eq!(window.find(sage.to_string()).focused(), Some(true));
                    window.press("shift-tab", cx);
                    window.render_frame(cx);
                }
                assert_eq!(window.find(cream.to_string()).focused(), Some(true));
                window.press(key, cx);
            } else {
                window.click(cream.to_string(), cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        app.store.read_with(cx, |store, _| {
            assert_eq!(store.filter().color, filtered.then_some(cream));
            assert_eq!(store.notes().is_empty(), filtered);
        });
        hub.update(cx, |_, window, cx| {
            window.render_frame(cx);
            let swatch = window.find(cream.to_string());
            assert_eq!(swatch.role(), Some(Role::Button));
            assert_eq!(swatch.label(), Some("크림"));
            assert_eq!(swatch.checked(), Some(filtered));
        })
        .unwrap();
    }
}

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
    let checkbox = ("check", 1_usize);
    app.interact(cx, |window, cx| window.click(checkbox, cx));
    app.assert_saved(cx, "# 제목\n- [x] 할 일\n- [ ] ");
    app.interact(cx, |window, cx| {
        window.render_frame(cx);
        let task = window.find(checkbox);
        assert_eq!(task.role(), Some(Role::CheckBox));
        assert_eq!(task.label(), Some("할 일 완료"));
        assert_eq!(task.checked(), Some(true));
    });

    // 비활성 행의 체크박스를 눌러도 입력은 새 항목에서 이어집니다.
    app.interact(cx, |window, cx| window.input("다음", cx));
    app.interact(cx, |window, cx| window.press("up", cx));
    app.interact(cx, |window, cx| window.click(checkbox, cx));
    app.assert_saved(cx, "# 제목\n- [ ] 할 일\n- [ ] 다음");
}

#[gpui_kit::test]
fn clicking_an_inactive_checkbox_preserves_korean_preedit(cx: &mut TestAppContext) {
    let app = Fixture::open("본문\n- [x] 할 일", cx);
    let input = app.input(cx);
    app.interact(cx, |window, cx| {
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "한", Some(0..0), window, cx);
        });
    });
    app.interact(cx, |window, cx| window.click(("check", 1_usize), cx));
    app.interact(cx, |window, cx| {
        let input = input.read(cx);
        assert!(input.focus_handle(cx).is_focused(window));
        assert!(input.is_composing());
    });
    assert!(matches!(
        &app.blocks(cx)[1],
        MarkdownBlock::Checklist { checked: false, .. }
    ));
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
