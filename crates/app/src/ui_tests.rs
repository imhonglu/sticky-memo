//! 실제 창과 독립된 SQLite 연결로 편집기와 저장소 사이의 동기화를 검증합니다.

mod attachments;
mod lifecycle;
mod wysiwyg;

use std::{env, fs, path::PathBuf, time::Duration};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Subscription, TestAppContext, Window,
    base::{Root, input::TextareaState},
    test::TestWindowExt,
};
use time::{OffsetDateTime, UtcOffset};

use sticky_memo_domain::{MarkdownBlock, Note, NoteId, StickyColor};
use sticky_memo_platform::{DesktopBridge, OsAutoStart};
use sticky_memo_storage::{NoteRepository, SqliteNoteRepository, StorageMode};

use crate::{app_state::AppStore, sticky_view::StickyNoteView};

fn finish_autosave(cx: &TestAppContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
}

struct TestDataDir(PathBuf);

impl Drop for TestDataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Fixture {
    id: NoteId,
    store: Entity<AppStore>,
    db: SqliteNoteRepository,
    data_dir: PathBuf,
    window: AnyWindowHandle,
    _closed: Subscription,
}

impl Fixture {
    fn open(body: &str, cx: &mut TestAppContext) -> Self {
        let note = Note::new(body, StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        let id = note.id;
        let data_dir = env::temp_dir().join(format!("sticky-memo-ui-{id}"));
        fs::create_dir(&data_dir).unwrap();
        let dir = TestDataDir(data_dir.clone());
        let path = data_dir.join("notes.sqlite");
        let db = SqliteNoteRepository::open(&path).unwrap();
        db.create(&note).unwrap();
        let repo = SqliteNoteRepository::open(&path).unwrap();
        let (store, closed) = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::shortcuts::register(cx);
            let store = cx.new(|cx| {
                // Windows에서도 SQLite 연결이 해제된 다음 임시 디렉터리를 지웁니다.
                cx.on_release(move |_, cx| cx.defer(move |_| drop(dir)))
                    .detach();
                AppStore::new(
                    repo,
                    StorageMode::Standard,
                    path,
                    OsAutoStart::new("sticky-memo-test", PathBuf::new()),
                    DesktopBridge::inactive(),
                    UtcOffset::UTC,
                )
            });
            let windows = store.clone();
            let closed = cx.on_window_closed(move |cx, id| {
                let windows = windows.clone();
                cx.defer(move |cx| windows.update(cx, |store, cx| store.forget_window(id, cx)));
            });
            store.update(cx, |store, cx| store.open_sticky_window(id, cx));
            (store, closed)
        });
        cx.run_until_parked();
        let [window] = cx.windows()[..] else {
            panic!("스티키 창 한 개가 열려야 합니다.");
        };
        let fixture = Self {
            id,
            store,
            db,
            data_dir,
            window,
            _closed: closed,
        };
        fixture.interact(cx, TestWindowExt::render_frame);
        fixture
    }

    fn interact(&self, cx: &mut TestAppContext, action: impl FnOnce(&mut Window, &mut App)) {
        cx.update_window(self.window, |_, window, cx| action(window, cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn view(&self, cx: &TestAppContext) -> Entity<StickyNoteView> {
        self.window
            .downcast::<Root>()
            .unwrap()
            .read_with(cx, |root, _| root.view().clone().downcast().unwrap())
            .unwrap()
    }

    fn input(&self, cx: &TestAppContext) -> Entity<TextareaState> {
        self.view(cx).read_with(cx, |view, _| view.input().clone())
    }

    fn blocks(&self, cx: &TestAppContext) -> Vec<MarkdownBlock> {
        self.view(cx)
            .read_with(cx, |view, _| view.blocks().expect("위지윅 모드").to_vec())
    }

    fn assert_saved(&self, cx: &TestAppContext, body: &str) {
        self.store.read_with(cx, |store, _| {
            assert_eq!(store.note(self.id).unwrap().body, body);
        });
        assert_eq!(self.db.get(self.id).unwrap().unwrap().body, body);
    }
}
