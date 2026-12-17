//! 스티키 창의 닫기·삭제·복원과 두 창에 공유되는 설정을 검증합니다.

use std::time::Duration;

use gpui_kit::{
    TestAppContext, VisualTestContext,
    test::{TestAppContextExt as _, TestWindowExt},
};

use sticky_memo_domain::{BodyFontSize, NoteColor, NoteId, StickyColor};
use sticky_memo_storage::{
    ColorPresetRepository as _, NoteRepository as _, SettingsRepository as _,
};

use super::Fixture;
use crate::app_state::AppStore;

impl Fixture {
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
fn deleting_empty_note_immediately_preserves_previous_undo(cx: &mut TestAppContext) {
    let app = Fixture::open("", cx);
    let previous = app.store.update(cx, |store, cx| {
        store.create_and_open_note(StickyColor::Mint, cx);
        store.notes().iter().find(|n| n.id != app.id).unwrap().id
    });
    cx.run_until_parked();
    let other = cx.windows().into_iter().find(|w| *w != app.window).unwrap();
    other
        .update(cx, |_, window, cx| window.input("보관", cx))
        .unwrap();
    app.store
        .update(cx, |store, cx| store.soft_delete_note(previous, cx));
    cx.run_until_parked();
    app.store.read_with(cx, |store, _| {
        assert_eq!(store.last_deleted(), Some(previous));
    });
    app.interact(cx, |window, cx| window.click("delete", cx));
    app.assert_removed(cx, Some(previous));
    assert_eq!(app.db.get(app.id).unwrap(), None);
    assert!(app.db.get(previous).unwrap().unwrap().can_restore());
}

#[gpui_kit::test]
async fn confirmed_deletion_closes_and_undo_reopens_note(cx: &mut TestAppContext) {
    let mut app = Fixture::open("복원할 본문", cx);
    app.interact(cx, |window, cx| window.click("delete", cx));
    cx.wait_for(app.window, Duration::from_secs(1), |window, _| {
        window
            .try_find("confirm-delete")
            .is_some_and(|el| el.visible())
    })
    .await;
    assert!(app.db.get(app.id).unwrap().unwrap().can_edit());
    app.interact(cx, |window, cx| window.click("confirm-delete", cx));
    app.assert_removed(cx, Some(app.id));
    let deleted = app.db.get(app.id).unwrap().unwrap();
    assert!(deleted.can_restore());
    assert!(!deleted.is_open);

    app.store.update(cx, AppStore::restore_last_deleted);
    cx.run_until_parked();
    let [reopened] = cx.windows()[..] else {
        panic!("복원한 메모 창이 필요합니다.");
    };
    assert_ne!(reopened, app.window);
    app.window = reopened;
    app.interact(cx, TestWindowExt::render_frame);
    app.store.read_with(cx, |store, _| {
        assert_eq!(store.last_deleted(), None);
        assert!(store.is_window_open(app.id));
    });
    let restored = app.db.get(app.id).unwrap().unwrap();
    assert!(restored.is_open && restored.can_edit());
    app.assert_saved(cx, "복원할 본문");
    app.input(cx).read_with(cx, |input, _| {
        assert_eq!(input.value().as_ref(), "복원할 본문");
    });
}

#[gpui_kit::test]
fn deleting_custom_color_resets_sticky_and_hub_filter(cx: &mut TestAppContext) {
    let app = Fixture::open("회의록", cx);
    app.store.update(cx, AppStore::open_or_focus_hub);
    cx.run_until_parked();
    let hub = cx.windows().into_iter().find(|w| *w != app.window).unwrap();
    let render = |cx: &mut TestAppContext| {
        app.interact(cx, TestWindowExt::render_frame);
        hub.update(cx, |_, window, cx| window.render_frame(cx))
            .unwrap();
    };
    let preset = app.store.update(cx, |store, cx| {
        let preset = store.create_color_preset("숲", 0x00_88_55, cx).unwrap();
        let color = NoteColor::Custom(preset.id);
        assert!(store.update_color(app.id, color, cx));
        store.set_color_filter(Some(color), cx);
        assert_eq!(store.filter().color, Some(color));
        assert_eq!(store.notes()[0].color, color);
        preset
    });
    render(cx);
    assert_eq!(
        app.db.get(app.id).unwrap().unwrap().color,
        NoteColor::Custom(preset.id)
    );
    assert_eq!(
        app.db.list_color_presets().unwrap(),
        std::slice::from_ref(&preset)
    );
    app.store.update(cx, |store, cx| {
        assert!(store.delete_color_preset(preset.id, cx));
        assert_eq!(store.filter().color, None);
        assert_eq!(store.color_presets(), []);
        assert_eq!(store.notes()[0].color, StickyColor::Yellow);
    });
    render(cx);
    assert_eq!(app.db.list_color_presets().unwrap(), []);
    assert_eq!(
        app.db.get(app.id).unwrap().unwrap().color,
        StickyColor::Yellow
    );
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
