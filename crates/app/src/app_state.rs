use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::SystemTime,
};

use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, Window, WindowOptions, component::TitleBar,
    point, px, size,
};
use sticky_memo_domain::{
    MIN_STICKY_HEIGHT, MIN_STICKY_WIDTH, Note, NoteFilter, NoteId, NotePatch, StickyColor,
    WindowBounds, clamp_bounds_to_monitors,
};
use sticky_memo_platform::{
    AutoStartManager, DesktopBridge, OsAutoStart, PlatformEvent, active_monitors,
    set_window_always_on_top,
};
use sticky_memo_storage::{NoteRepository, SqliteNoteRepository, StorageError, StorageMode};

use crate::{hub_view::NoteHubView, sticky_view::StickyNoteView};

const WELCOME: &str = "# Sticky Memo\n\n- [ ] 새 스티키 메모 열기 (⌘N / Ctrl+N)\n- [ ] 미리보기에서 체크박스 클릭 (⌘E)\n- [x] SQLite 자동저장 켜짐";

fn seed_welcome(repo: &impl NoteRepository) -> Result<Option<Note>, StorageError> {
    let all = NoteFilter {
        include_deleted: true,
        ..Default::default()
    };
    if !repo.list(&all)?.is_empty() {
        return Ok(None);
    }
    repo.create(&Note::new(
        WELCOME,
        StickyColor::default(),
        SystemTime::now().into(),
    ))
    .map(Some)
}

pub struct AppStore {
    repo: SqliteNoteRepository,
    notes: Vec<Note>,
    // 검색에서 제외된 메모도 열린 편집기에서 계속 접근한다.
    results: Option<Vec<Note>>,
    filter: NoteFilter,
    hub_window: Option<AnyWindowHandle>,
    open_sticky_windows: HashMap<NoteId, AnyWindowHandle>,
    opening: HashSet<Option<NoteId>>,
    auto_start: OsAutoStart,
    auto_start_enabled: bool,
    storage_mode: StorageMode,
    db_path: PathBuf,
    bridge: DesktopBridge,
    last_error: Option<String>,
}

impl AppStore {
    pub fn new(
        repo: SqliteNoteRepository,
        storage_mode: StorageMode,
        db_path: PathBuf,
        auto_start: OsAutoStart,
        bridge: DesktopBridge,
    ) -> Self {
        let filter = NoteFilter::default();
        let notes = repo.list(&filter);
        let enabled = auto_start.is_enabled();
        let last_error = notes
            .as_ref()
            .err()
            .map(ToString::to_string)
            .or_else(|| enabled.as_ref().err().map(ToString::to_string));
        Self {
            repo,
            notes: notes.unwrap_or_default(),
            results: None,
            filter,
            hub_window: None,
            open_sticky_windows: HashMap::new(),
            opening: HashSet::new(),
            auto_start,
            auto_start_enabled: enabled.unwrap_or_default(),
            storage_mode,
            db_path,
            bridge,
            last_error,
        }
    }

    pub fn notes(&self) -> &[Note] {
        self.results.as_deref().unwrap_or(&self.notes)
    }
    pub fn total(&self) -> usize {
        self.notes.len()
    }
    pub fn note(&self, id: NoteId) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }
    pub fn filter(&self) -> &NoteFilter {
        &self.filter
    }
    pub fn storage_mode(&self) -> StorageMode {
        self.storage_mode
    }
    pub fn auto_start_enabled(&self) -> bool {
        self.auto_start_enabled
    }
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
    pub fn is_window_open(&self, id: NoteId) -> bool {
        self.open_sticky_windows.contains_key(&id)
    }

    pub fn report(&mut self, error: impl std::fmt::Display, cx: &mut Context<'_, Self>) {
        tracing::error!(%error, db=%self.db_path.display());
        self.last_error = Some(error.to_string());
        cx.notify();
    }

    fn load_results(&mut self) -> Result<(), StorageError> {
        self.results = (self.filter != NoteFilter::default())
            .then(|| self.repo.list(&self.filter))
            .transpose()?;
        Ok(())
    }

    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        if let Err(error) = self.load_results() {
            self.results = Some(Vec::new());
            self.report(error, cx);
        }
        cx.notify();
    }

    fn record(&mut self, note: Note, cx: &mut Context<'_, Self>) {
        self.notes.retain(|n| n.id != note.id);
        self.notes.insert(0, note);
        self.refresh(cx);
    }

    fn save(&mut self, id: NoteId, patch: &NotePatch, cx: &mut Context<'_, Self>) -> bool {
        match self.repo.update(id, patch, SystemTime::now().into()) {
            Ok(note) => {
                self.record(note, cx);
                true
            }
            Err(error) => {
                self.report(error, cx);
                false
            }
        }
    }

    pub fn seed_welcome_note_if_empty(&mut self, cx: &mut Context<'_, Self>) {
        if self.notes.is_empty() {
            match seed_welcome(&self.repo) {
                Ok(Some(note)) => self.record(note, cx),
                Ok(None) => (),
                Err(error) => self.report(error, cx),
            }
        }
    }

    pub fn set_search(&mut self, query: String, cx: &mut Context<'_, Self>) {
        self.filter.search = query;
        self.refresh(cx);
    }
    pub fn set_color_filter(&mut self, color: Option<StickyColor>, cx: &mut Context<'_, Self>) {
        self.filter.color = color;
        self.refresh(cx);
    }

    pub fn create_and_open_note(&mut self, color: StickyColor, cx: &mut Context<'_, Self>) {
        let mut note = Note::new("", color, SystemTime::now().into());
        let count = self.open_sticky_windows.len() + self.opening.iter().flatten().count();
        let offset = 24.0 * f32::from(u8::try_from(count % 10).unwrap_or_default());
        note.bounds.x = Some(100.0 + offset);
        note.bounds.y = Some(100.0 + offset);
        note.is_open = false;
        match self.repo.create(&note) {
            Ok(created) => {
                let id = created.id;
                self.record(created, cx);
                self.open_note_window(id, cx);
            }
            Err(error) => self.report(error, cx),
        }
    }

    // 비동기 창 생성이 완료되기 전의 중복 요청도 차단한다. None은 허브다.
    fn begin_open(
        &mut self,
        id: Option<NoteId>,
        handle: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if let Some(handle) = handle
            && handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return false;
        }
        self.opening.insert(id)
    }

    fn watch_open<V: gpui_kit::Render>(
        id: Option<NoteId>,
        task: gpui_kit::Task<anyhow::Result<(AnyWindowHandle, gpui_kit::Entity<V>)>>,
        cx: &Context<'_, Self>,
    ) {
        cx.spawn(async move |store, cx| {
            if let Err(error) = task.await {
                let _ = store.update(cx, |store, cx| {
                    store.opening.remove(&id);
                    store.report(error, cx);
                });
            }
        })
        .detach();
    }

    pub fn open_note_window(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        let Some(note) = self.note(id) else { return };
        let bounds = clamp_bounds_to_monitors(note.bounds, &active_monitors());
        if !self.begin_open(Some(id), self.open_sticky_windows.get(&id).copied(), cx) {
            return;
        }
        let options = WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::Windowed(Bounds::new(
                point(
                    px(bounds.x.unwrap_or_default()),
                    px(bounds.y.unwrap_or_default()),
                ),
                size(px(bounds.width), px(bounds.height)),
            ))),
            window_min_size: Some(size(px(MIN_STICKY_WIDTH), px(MIN_STICKY_HEIGHT))),
            ..TitleBar::window_options()
        };
        let store = cx.entity();
        let task = gpui_kit::open_window(options, cx, move |window, cx| {
            store.update(cx, |store, cx| {
                store.opening.remove(&Some(id));
                let Some(note) = store.note(id) else {
                    window.remove_window();
                    return;
                };
                let pinned = note.always_on_top;
                let changed = !note.is_open || note.bounds != bounds;
                store.open_sticky_windows.insert(id, window.window_handle());
                if changed {
                    store.save(
                        id,
                        &NotePatch {
                            is_open: Some(true),
                            bounds: Some(bounds),
                            ..Default::default()
                        },
                        cx,
                    );
                }
                if pinned && let Err(error) = set_window_always_on_top(window, true) {
                    store.report(error, cx);
                }
                cx.notify();
            });
            cx.new(|cx| StickyNoteView::new(store, id, window, cx))
        });
        Self::watch_open(Some(id), task, cx);
    }

    fn ids_to_open(&self, restore_only: bool) -> Vec<NoteId> {
        self.notes
            .iter()
            .rev()
            .filter(|n| !restore_only || n.is_open)
            .map(|n| n.id)
            .collect()
    }

    fn open_notes(&mut self, restore_only: bool, cx: &mut Context<'_, Self>) {
        for id in self.ids_to_open(restore_only) {
            self.open_note_window(id, cx);
        }
    }
    pub fn open_all_restored_notes(&mut self, cx: &mut Context<'_, Self>) {
        self.open_notes(true, cx);
    }

    pub fn open_or_focus_hub(&mut self, cx: &mut Context<'_, Self>) {
        if !self.begin_open(None, self.hub_window, cx) {
            return;
        }
        let options = WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::centered(
                None,
                size(px(380.), px(580.)),
                cx,
            )),
            window_min_size: Some(size(px(320.), px(400.))),
            ..TitleBar::window_options()
        };
        let store = cx.entity();
        let task = gpui_kit::open_window(options, cx, move |window, cx| {
            store.update(cx, |store, _| {
                store.opening.remove(&None);
                store.hub_window = Some(window.window_handle());
            });
            cx.new(|cx| NoteHubView::new(store, window, cx))
        });
        Self::watch_open(None, task, cx);
    }

    pub fn on_sticky_window_closed(
        &mut self,
        id: NoteId,
        bounds: Option<WindowBounds>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.open_sticky_windows.remove(&id).is_some() {
            self.save(
                id,
                &NotePatch {
                    is_open: Some(false),
                    bounds,
                    ..Default::default()
                },
                cx,
            );
        }
    }
    pub fn on_hub_window_closed(&mut self, cx: &mut Context<'_, Self>) {
        self.hub_window = None;
        cx.notify();
    }
    pub fn update_bounds(&mut self, id: NoteId, bounds: WindowBounds, cx: &mut Context<'_, Self>) {
        if self.note(id).is_some_and(|note| note.bounds != bounds) {
            self.save(
                id,
                &NotePatch {
                    bounds: Some(bounds),
                    ..Default::default()
                },
                cx,
            );
        }
    }
    pub fn update_body(&mut self, id: NoteId, body: String, cx: &mut Context<'_, Self>) -> bool {
        self.save(
            id,
            &NotePatch {
                body: Some(body),
                ..Default::default()
            },
            cx,
        )
    }
    pub fn update_color(&mut self, id: NoteId, color: StickyColor, cx: &mut Context<'_, Self>) {
        self.save(
            id,
            &NotePatch {
                color: Some(color),
                ..Default::default()
            },
            cx,
        );
    }
    pub fn toggle_always_on_top(
        &mut self,
        id: NoteId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(note) = self.note(id) else { return };
        let enabled = !note.always_on_top;
        if let Err(error) = set_window_always_on_top(window, enabled) {
            self.report(error, cx);
        } else if !self.save(
            id,
            &NotePatch {
                always_on_top: Some(enabled),
                ..Default::default()
            },
            cx,
        ) && let Err(error) = set_window_always_on_top(window, !enabled)
        {
            self.report(error, cx);
        }
    }
    pub fn soft_delete_note(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        if let Err(error) = self.repo.soft_delete(id, SystemTime::now().into()) {
            self.report(error, cx);
            return;
        }
        self.notes.retain(|note| note.id != id);
        if let Some(handle) = self.open_sticky_windows.remove(&id) {
            // 삭제 버튼을 누른 창 자체의 이벤트 처리가 끝난 뒤 닫는다.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            });
        }
        self.refresh(cx);
    }
    pub fn toggle_auto_start(&mut self, cx: &mut Context<'_, Self>) {
        let enabled = !self.auto_start_enabled;
        match self.auto_start.set_enabled(enabled) {
            Ok(()) => {
                self.auto_start_enabled = enabled;
                cx.notify();
            }
            Err(error) => self.report(error, cx),
        }
    }
    pub fn poll_platform_events(&mut self, cx: &mut Context<'_, Self>) {
        for event in self.bridge.poll_events() {
            match event {
                PlatformEvent::NewNote => self.create_and_open_note(StickyColor::default(), cx),
                PlatformEvent::ToggleHub => self.open_or_focus_hub(cx),
                PlatformEvent::ShowAllNotes => self.open_notes(false, cx),
                PlatformEvent::Quit => {
                    cx.quit();
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hub_filters_do_not_hide_editors_or_limit_restoration() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let open = seed_welcome(&repo)?.unwrap();
        let mut closed = Note::new("회의록 정리", StickyColor::Mint, SystemTime::now().into());
        closed.is_open = false;
        repo.create(&closed)?;
        let mut store = AppStore::new(
            repo,
            StorageMode::Standard,
            PathBuf::new(),
            OsAutoStart::new("sticky-memo-test", PathBuf::new()),
            DesktopBridge::inactive(),
        );
        for query in ["회의", "회의록"] {
            store.filter.search = query.into();
            store.filter.color = Some(StickyColor::Mint);
            store.load_results()?;
            assert_eq!(store.notes(), std::slice::from_ref(&closed));
            assert_eq!(store.total(), 2);
            assert_eq!(store.note(open.id), Some(&open));
            assert_eq!(store.ids_to_open(true), [open.id]);
            assert_eq!(store.ids_to_open(false).len(), 2);
        }
        Ok(())
    }

    #[test]
    fn welcome_is_not_recreated_after_soft_delete() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let note = seed_welcome(&repo)?.unwrap();
        assert!(note.is_open);
        assert_eq!(note.checklist_stats().completed, 1);
        assert!(seed_welcome(&repo)?.is_none());
        repo.soft_delete(note.id, SystemTime::now().into())?;
        assert!(seed_welcome(&repo)?.is_none());
        assert_eq!(repo.list(&NoteFilter::default())?, Vec::<Note>::new());
        Ok(())
    }
}
