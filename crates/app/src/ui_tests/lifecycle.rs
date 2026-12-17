//! 스티키 창의 닫기·삭제·복원과 두 창에 공유되는 설정을 검증합니다.

use std::{fs, sync::atomic::Ordering, time::Duration};

use gpui_kit::{
    AnyWindowHandle, Hsla, TestAppContext, VisualTestContext,
    test::{TestAppContextExt as _, TestWindowExt},
};
use time::OffsetDateTime;

use sticky_memo_domain::{BodyFontSize, MarkdownBlock, NoteColor, NoteId, StickyColor};
use sticky_memo_storage::{
    ColorPresetRepository as _, NoteRepository as _, RecoveryReport, SettingsRepository as _,
    apply_unsaved_recovery,
};

use super::Fixture;
use crate::{
    app_state::{AppStore, test_support::FakeAutoStart},
    theme,
};

impl Fixture {
    fn open_second_note(&self, cx: &mut TestAppContext) -> (NoteId, AnyWindowHandle) {
        let id = self.store.update(cx, |store, cx| {
            store.create_and_open_note(StickyColor::Mint, cx);
            store.notes().iter().find(|n| n.id != self.id).unwrap().id
        });
        cx.run_until_parked();
        let other = cx
            .windows()
            .into_iter()
            .find(|w| *w != self.window)
            .unwrap();
        (id, other)
    }

    fn assert_paper(&self, cx: &mut TestAppContext, background: Hsla) {
        self.interact(cx, |window, cx| {
            window.render_frame(cx);
            let size = window.viewport_size().scale(window.scale_factor());
            assert!(window.painted_quads().iter().any(|quad| {
                // 소수 배율에서 양쪽 경계를 반올림하면 크기가 최대 1물리 픽셀 달라진다.
                (quad.bounds.size.width.0 - size.width.0).abs() <= 1.0
                    && (quad.bounds.size.height.0 - size.height.0).abs() <= 1.0
                    && quad.background == background.into()
            }));
        });
    }

    fn restore_and_assert_reopened(&mut self, cx: &mut TestAppContext, expected: &str) {
        self.store.update(cx, AppStore::restore_last_deleted);
        cx.run_until_parked();
        let [reopened] = cx.windows()[..] else {
            panic!("복원한 메모 창이 필요합니다.");
        };
        assert_ne!(reopened, self.window);
        self.window = reopened;
        self.interact(cx, TestWindowExt::render_frame);
        self.store.read_with(cx, |store, _| {
            assert_eq!(store.last_deleted(), None);
            assert!(store.is_window_open(self.id));
        });
        let restored = self.saved_note(cx);
        assert!(restored.is_open && restored.can_edit());
        assert_eq!(restored.body, expected);
        self.input(cx).read_with(cx, |input, _| {
            assert_eq!(input.value().as_ref(), expected);
        });
    }

    fn delete_second_note(&self, cx: &mut TestAppContext) -> NoteId {
        let (previous, other) = self.open_second_note(cx);
        other
            .update(cx, |_, window, cx| window.input("보관", cx))
            .unwrap();
        self.store
            .update(cx, |store, cx| store.soft_delete_note(previous, cx));
        cx.run_until_parked();
        self.store.read_with(cx, |store, _| {
            assert_eq!(store.last_deleted(), Some(previous));
        });
        previous
    }

    fn delete_and_assert_purged(&self, cx: &mut TestAppContext, previous: NoteId) {
        self.interact(cx, |window, cx| window.click("delete", cx));
        self.assert_removed(cx, Some(previous));
        assert_eq!(self.db.get(self.id).unwrap(), None);
        assert!(self.db.get(previous).unwrap().unwrap().can_restore());
    }

    async fn confirm_and_assert_soft_deleted(&self, cx: &mut TestAppContext, expected: &str) {
        self.interact(cx, |window, cx| window.click("delete", cx));
        cx.wait_for(self.window, Duration::from_secs(1), |window, _| {
            window
                .try_find("confirm-delete")
                .is_some_and(|el| el.visible())
        })
        .await;
        assert!(self.db.get(self.id).unwrap().unwrap().can_edit());
        self.interact(cx, |window, cx| window.click("confirm-delete", cx));
        self.assert_removed(cx, Some(self.id));
        let deleted = self.db.get(self.id).unwrap().unwrap();
        assert_eq!(deleted.body, expected);
        assert!(deleted.can_restore());
        assert!(!deleted.is_open);
    }

    fn assert_removed(&self, cx: &TestAppContext, undo: Option<NoteId>) {
        assert!(!cx.windows().contains(&self.window));
        self.store.read_with(cx, |store, _| {
            assert!(!store.is_window_open(self.id));
            assert!(store.note(self.id).is_none());
            assert_eq!(store.last_deleted(), undo);
        });
    }
}

#[gpui_kit::test]
fn closing_empty_note_purges_it_without_undo(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    // simulate_close는 플랫폼의 should_close 콜백만 실행합니다.
    assert!(VisualTestContext::from_window(app.window, cx).simulate_close());
    assert_eq!(app.db.get(app.id).unwrap(), None);
    app.interact(cx, |window, _| window.remove_window());
    app.assert_removed(cx, None);
}

#[gpui_kit::test]
fn closing_emptied_note_before_autosave_purges_it_without_undo(cx: &mut TestAppContext) {
    let app = Fixture::open("지우기 전 본문", cx);
    let input = app.input(cx);
    app.interact(cx, |window, cx| {
        input.update(cx, |input, cx| input.replace_all("", window, cx));
    });
    app.assert_saved(cx, "지우기 전 본문");

    assert!(VisualTestContext::from_window(app.window, cx).simulate_close());
    assert_eq!(app.db.get(app.id).unwrap(), None);
    app.interact(cx, |window, _| window.remove_window());
    app.assert_removed(cx, None);
}

#[gpui_kit::test]
fn closing_nonempty_note_saves_and_can_be_restored_after_delete(cx: &mut TestAppContext) {
    let mut app = Fixture::open("", cx);
    app.interact(cx, |window, cx| window.input("새 본문", cx));
    app.assert_saved(cx, "");

    assert!(VisualTestContext::from_window(app.window, cx).simulate_close());
    let closed = app.saved_note(cx);
    assert_eq!(closed.body, "새 본문");
    assert!(!closed.is_open);
    app.interact(cx, |window, _| window.remove_window());

    app.store
        .update(cx, |store, cx| store.soft_delete_note(app.id, cx));
    app.assert_removed(cx, Some(app.id));
    app.restore_and_assert_reopened(cx, "새 본문");
}

#[gpui_kit::test]
fn flush_all_for_quit_backs_up_only_the_failed_window_and_recovers(cx: &mut TestAppContext) {
    let app = Fixture::open("원본", cx);
    let failed = app.id;
    let (saved, other) = app.open_second_note(cx);
    let now = OffsetDateTime::UNIX_EPOCH;
    app.db.soft_delete(failed, now).unwrap();

    let input = app.input(cx);
    app.interact(cx, |window, cx| {
        input.update(cx, |input, cx| input.replace_all("복구할 본문", window, cx));
    });
    other
        .update(cx, |_, window, cx| window.input("즉시 저장할 본문", cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(app.db.get(saved).unwrap().unwrap().body, "");

    app.store.update(cx, AppStore::flush_all_for_quit);
    assert_eq!(app.db.get(saved).unwrap().unwrap().body, "즉시 저장할 본문");
    let recovery = app.data_dir.join("unsaved-recovery.json");
    let backup = fs::read_to_string(&recovery).unwrap();
    assert!(backup.contains(&failed.to_string()));
    assert!(!backup.contains(&saved.to_string()));

    app.db.restore(failed, now).unwrap();
    assert_eq!(app.db.get(failed).unwrap().unwrap().body, "원본");
    let report = apply_unsaved_recovery(&app.db, &app.data_dir, now).unwrap();
    assert_eq!(
        report,
        RecoveryReport {
            applied: 1,
            ..RecoveryReport::default()
        }
    );
    assert_eq!(app.db.get(failed).unwrap().unwrap().body, "복구할 본문");
    assert_eq!(app.db.get(saved).unwrap().unwrap().body, "즉시 저장할 본문");
    assert!(!recovery.try_exists().unwrap());
}

#[gpui_kit::test]
fn toggle_auto_start_enables_and_disables_startup(cx: &mut TestAppContext) {
    let auto_start = FakeAutoStart::default();
    let recorded = auto_start.state_handle();
    let app = Fixture::open_with_auto_start("", auto_start, cx);
    app.store.update(cx, |store, cx| {
        assert!(!store.auto_start_enabled());
        assert!(!recorded.load(Ordering::Relaxed));
        for enabled in [true, false] {
            store.toggle_auto_start(cx);
            assert_eq!(store.auto_start_enabled(), enabled);
            assert_eq!(recorded.load(Ordering::Relaxed), enabled);
            assert_eq!(store.last_error(), None);
        }
    });
}

#[gpui_kit::test]
fn failed_auto_start_toggle_preserves_state_and_reports_error(cx: &mut TestAppContext) {
    let auto_start = FakeAutoStart::failing_update();
    let recorded = auto_start.state_handle();
    let app = Fixture::open_with_auto_start("", auto_start, cx);
    app.store.update(cx, |store, cx| {
        assert!(!store.auto_start_enabled());
        assert!(!recorded.load(Ordering::Relaxed));
        assert_eq!(store.last_error(), None);
        store.toggle_auto_start(cx);
        assert!(!store.auto_start_enabled());
        assert!(!recorded.load(Ordering::Relaxed));
        assert_eq!(
            store.last_error(),
            Some("시작 시 자동 실행을 변경하지 못했습니다.")
        );
    });
}

#[gpui_kit::test]
fn deleting_empty_note_immediately_preserves_previous_undo(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    let previous = app.delete_second_note(cx);
    app.delete_and_assert_purged(cx, previous);
}

#[gpui_kit::test]
async fn deleting_new_wysiwyg_text_before_autosave_requires_confirmation(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    app.interact(cx, |window, cx| window.input("새 본문", cx));
    assert!(matches!(
        app.blocks(cx).as_slice(),
        [MarkdownBlock::Paragraph { text }] if text == "새 본문"
    ));
    app.assert_saved(cx, "");

    app.confirm_and_assert_soft_deleted(cx, "새 본문").await;
}

#[gpui_kit::test]
fn deleting_cleared_wysiwyg_text_before_autosave_preserves_undo(cx: &mut TestAppContext) {
    let app = Fixture::open("기존 본문", cx);
    let previous = app.delete_second_note(cx);
    let input = app.input(cx);
    app.interact(cx, |window, cx| {
        input.update(cx, |input, cx| input.replace_all("   ", window, cx));
    });
    assert!(matches!(
        app.blocks(cx).as_slice(),
        [MarkdownBlock::Paragraph { text }] if text == "   "
    ));
    app.assert_saved(cx, "기존 본문");

    app.delete_and_assert_purged(cx, previous);
}

#[gpui_kit::test]
async fn confirmed_deletion_closes_and_undo_reopens_note(cx: &mut TestAppContext) {
    let mut app = Fixture::open("복원할 본문", cx);
    app.confirm_and_assert_soft_deleted(cx, "복원할 본문").await;
    app.restore_and_assert_reopened(cx, "복원할 본문");
}

#[gpui_kit::test]
async fn deleting_custom_color_resets_sticky_and_hub_filter(cx: &mut TestAppContext) {
    let app = Fixture::open("회의록", cx);
    let (other, other_window) = app.open_second_note(cx);
    app.store.update(cx, AppStore::open_or_focus_hub);
    cx.run_until_parked();
    let hub = cx
        .windows()
        .into_iter()
        .find(|w| *w != app.window && *w != other_window)
        .unwrap();
    let preset = app.store.update(cx, |store, cx| {
        let preset = store.create_color_preset("숲", 0x00_88_55, cx).unwrap();
        let color = NoteColor::Custom(preset.id);
        assert!(store.update_color(app.id, color, cx));
        store.set_color_filter(Some(color), cx);
        assert_eq!(store.filter().color, Some(color));
        assert_eq!(store.notes()[0].color, color);
        preset
    });
    assert_eq!(app.saved_note(cx).color, NoteColor::Custom(preset.id));
    assert_eq!(
        app.db.list_color_presets().unwrap(),
        std::slice::from_ref(&preset)
    );

    // 카드 자체는 관찰 대상이 아니므로 메모별 삭제 버튼으로 표시 여부를 확인합니다.
    let assert_cards = |cx: &mut TestAppContext, all: bool| {
        hub.update(cx, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("all").checked(), Some(all));
            assert!(window.find(format!("delete-{}", app.id)).visible());
            let other_card = window.try_find(format!("delete-{other}"));
            assert_eq!(other_card.is_some_and(|button| button.visible()), all);
        })
        .unwrap();
    };
    assert_cards(cx, false);
    let custom = theme::derive_custom_sticky_theme(preset.background_rgb);
    app.assert_paper(cx, custom.theme.background);

    app.interact(cx, |window, cx| window.click("color", cx));
    cx.wait_for(app.window, Duration::from_secs(1), |window, _| {
        window
            .try_find("delete-color")
            .is_some_and(|el| el.visible())
    })
    .await;
    app.interact(cx, |window, cx| window.click("delete-color", cx));

    app.store.read_with(cx, |store, _| {
        assert_eq!(store.filter().color, None);
        assert_eq!(store.color_presets(), []);
        assert_eq!(store.note(app.id).unwrap().color, StickyColor::Yellow);
    });
    assert_cards(cx, true);
    app.assert_paper(cx, theme::sticky_theme(StickyColor::Yellow).background);
    assert_eq!(app.db.list_color_presets().unwrap(), []);
    assert_eq!(app.saved_note(cx).color, StickyColor::Yellow);
}

#[gpui_kit::test]
fn font_family_and_size_controls_persist_together(cx: &mut TestAppContext) {
    let app = Fixture::open("본문", cx);
    app.store.update(cx, |store, cx| {
        assert!(store.set_body_font_family(Some("Arial".into()), cx));
    });
    for (button, size) in [("+", BodyFontSize::Large), ("-", BodyFontSize::Medium)] {
        app.interact(cx, |window, cx| window.click(button, cx));
        let saved = app.db.load_settings().unwrap();
        assert_eq!(saved.body_font_family.as_deref(), Some("Arial"));
        assert_eq!(saved.body_font_size, size);
        app.store
            .read_with(cx, |store, _| assert_eq!(store.settings(), &saved));
    }
}
