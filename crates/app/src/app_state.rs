use std::{
    collections::{HashMap, HashSet},
    fmt,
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
    AutoStart, DesktopBridge, OsAutoStart, PlatformEvent, active_monitors, set_window_always_on_top,
};
use sticky_memo_storage::{NoteRepository, SqliteNoteRepository, StorageError, StorageMode};

use crate::{hub_view::NoteHubView, sticky_view::StickyNoteView};

const WELCOME: &str = "# Sticky Memo\n\n- [ ] 새 스티키 메모 열기 (⌘N / Ctrl+N)\n- [ ] 미리보기에서 체크박스 클릭 (⌘E)\n- [x] SQLite 자동저장 켜짐";

/// 삭제한 메모까지 포함해 저장소가 비어 있을 때만 환영 메모를 생성합니다.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum WindowTarget {
    Hub,
    Sticky(NoteId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpenMode {
    RestoreOpen,
    All,
}

/// 메모와 검색 결과를 관리하고 창 상태를 저장소와 동기화합니다.
pub(crate) struct AppStore {
    repo: SqliteNoteRepository,
    notes: Vec<Note>,
    // 검색에서 제외된 메모도 열린 편집기에서 계속 접근합니다.
    results: Option<Vec<Note>>,
    filter: NoteFilter,
    hub_window: Option<AnyWindowHandle>,
    open_sticky_windows: HashMap<NoteId, AnyWindowHandle>,
    opening: HashSet<WindowTarget>,
    auto_start: OsAutoStart,
    auto_start_enabled: bool,
    storage_mode: StorageMode,
    db_path: PathBuf,
    bridge: DesktopBridge,
    last_error: Option<String>,
}

impl fmt::Debug for AppStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppStore")
            .field("note_count", &self.notes.len())
            .field("open_sticky_count", &self.open_sticky_windows.len())
            .field("storage_mode", &self.storage_mode)
            .finish_non_exhaustive()
    }
}

impl AppStore {
    /// 메모와 자동 실행 설정을 불러오고 조회에 실패한 항목에는 기본값을 사용합니다.
    pub(crate) fn new(
        repo: SqliteNoteRepository,
        storage_mode: StorageMode,
        db_path: PathBuf,
        auto_start: OsAutoStart,
        bridge: DesktopBridge,
    ) -> Self {
        let filter = NoteFilter::default();
        let notes = repo.list(&filter).inspect_err(
            |error| tracing::error!(%error, db = %db_path.display(), "초기 메모 목록 조회 실패"),
        );
        let enabled = auto_start
            .is_enabled()
            .inspect_err(|error| tracing::error!(%error, "자동 실행 설정 조회 실패"));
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

    /// 현재 허브 필터에 맞는 메모 목록을 반환합니다.
    pub(crate) fn notes(&self) -> &[Note] {
        self.results.as_deref().unwrap_or(&self.notes)
    }

    /// 필터 적용 전의 메모 수를 반환합니다.
    pub(crate) fn total(&self) -> usize {
        self.notes.len()
    }

    /// 허브 필터와 무관하게 편집할 메모를 조회합니다.
    pub(crate) fn note(&self, id: NoteId) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }

    /// 허브에 적용한 검색어와 색상 조건을 반환합니다.
    pub(crate) fn filter(&self) -> &NoteFilter {
        &self.filter
    }

    /// 현재 저장 모드를 반환합니다.
    pub(crate) fn storage_mode(&self) -> StorageMode {
        self.storage_mode
    }

    /// 로그인 시 자동 실행 여부를 반환합니다.
    pub(crate) fn auto_start_enabled(&self) -> bool {
        self.auto_start_enabled
    }

    /// 허브에 표시할 마지막 오류 메시지를 반환합니다.
    pub(crate) fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// 메모 창이 열려 있는지 확인합니다.
    pub(crate) fn is_window_open(&self, id: NoteId) -> bool {
        self.open_sticky_windows.contains_key(&id)
    }

    /// 오류를 기록하고 허브에 표시할 메시지를 갱신합니다.
    pub(crate) fn report(&mut self, error: impl fmt::Display, cx: &mut Context<'_, Self>) {
        tracing::error!(%error, db = %self.db_path.display());
        self.last_error = Some(error.to_string());
        cx.notify();
    }

    /// 기본 필터에서는 전체 목록을 재사용하고 조건이 있을 때만 저장소를 조회합니다.
    fn load_results(&mut self) -> Result<(), StorageError> {
        self.results = (self.filter != NoteFilter::default())
            .then(|| self.repo.list(&self.filter))
            .transpose()?;
        Ok(())
    }

    /// 조회에 실패하면 이전 검색 결과를 비우고 오류를 보고합니다.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        if let Err(error) = self.load_results() {
            self.results = Some(Vec::new());
            self.report(error, cx);
        }
        cx.notify();
    }

    /// 저장한 메모를 목록 맨 앞으로 옮기고 검색 결과를 갱신합니다.
    fn record(&mut self, note: Note, cx: &mut Context<'_, Self>) {
        self.notes.retain(|n| n.id != note.id);
        self.notes.insert(0, note);
        self.refresh(cx);
    }

    /// 변경 사항을 저장하고 성공한 경우에만 메모 목록에 반영합니다.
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

    /// 첫 실행 시 환영 메모를 생성해 목록에 반영합니다.
    pub(crate) fn seed_welcome_note_if_empty(&mut self, cx: &mut Context<'_, Self>) {
        if self.notes.is_empty() {
            match seed_welcome(&self.repo) {
                Ok(Some(note)) => self.record(note, cx),
                Ok(None) => (),
                Err(error) => self.report(error, cx),
            }
        }
    }

    /// 검색어를 변경하고 허브 목록을 갱신합니다.
    pub(crate) fn set_search(&mut self, query: String, cx: &mut Context<'_, Self>) {
        self.filter.search = query;
        self.refresh(cx);
    }

    /// 색상 조건을 변경하고 허브 목록을 갱신합니다.
    pub(crate) fn set_color_filter(
        &mut self,
        color: Option<StickyColor>,
        cx: &mut Context<'_, Self>,
    ) {
        self.filter.color = color;
        self.refresh(cx);
    }

    /// 열린 메모 창과 생성 중인 메모 창의 수에 따라 위치를 조정해 새 메모를 엽니다.
    pub(crate) fn create_and_open_note(&mut self, color: StickyColor, cx: &mut Context<'_, Self>) {
        let mut note = Note::new("", color, SystemTime::now().into());
        let count = self.open_sticky_windows.len()
            + self
                .opening
                .iter()
                .filter(|target| matches!(target, WindowTarget::Sticky(_)))
                .count();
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

    /// 기존 창을 활성화하거나 생성 중인 창의 중복 요청을 차단합니다.
    fn begin_open(
        &mut self,
        target: WindowTarget,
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
        self.opening.insert(target)
    }

    /// 비동기 창 생성에 실패하면 재시도를 허용하고 오류를 보고합니다.
    fn watch_open<V: gpui_kit::Render>(
        target: WindowTarget,
        task: gpui_kit::Task<anyhow::Result<(AnyWindowHandle, gpui_kit::Entity<V>)>>,
        cx: &Context<'_, Self>,
    ) {
        cx.spawn(async move |store, cx| {
            if let Err(error) = task.await {
                let _ = store.update(cx, |store, cx| {
                    store.opening.remove(&target);
                    store.report(error, cx);
                });
            }
        })
        .detach();
    }

    /// 기존 메모 창을 활성화하거나 현재 모니터에 맞게 위치를 조정해 엽니다.
    pub(crate) fn open_note_window(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        let Some(note) = self.note(id) else { return };
        let bounds = clamp_bounds_to_monitors(note.bounds, &active_monitors());
        let target = WindowTarget::Sticky(id);
        if !self.begin_open(target, self.open_sticky_windows.get(&id).copied(), cx) {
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
                store.opening.remove(&target);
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
        Self::watch_open(target, task, cx);
    }

    /// 허브 필터와 무관하게 열 대상 메모의 식별자를 목록 역순으로 반환합니다.
    fn ids_to_open(&self, mode: OpenMode) -> Vec<NoteId> {
        self.notes
            .iter()
            .rev()
            .filter(|n| mode == OpenMode::All || n.is_open)
            .map(|n| n.id)
            .collect()
    }

    fn open_notes(&mut self, mode: OpenMode, cx: &mut Context<'_, Self>) {
        for id in self.ids_to_open(mode) {
            self.open_note_window(id, cx);
        }
    }

    /// 이전에 열린 상태로 저장된 메모 창을 복원합니다.
    pub(crate) fn open_all_restored_notes(&mut self, cx: &mut Context<'_, Self>) {
        self.open_notes(OpenMode::RestoreOpen, cx);
    }

    /// 허브 창을 열거나 기존 창을 활성화합니다.
    pub(crate) fn open_or_focus_hub(&mut self, cx: &mut Context<'_, Self>) {
        if !self.begin_open(WindowTarget::Hub, self.hub_window, cx) {
            return;
        }
        let options = WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::centered(
                None,
                size(px(380.0), px(580.0)),
                cx,
            )),
            window_min_size: Some(size(px(320.0), px(400.0))),
            ..TitleBar::window_options()
        };
        let store = cx.entity();
        let task = gpui_kit::open_window(options, cx, move |window, cx| {
            store.update(cx, |store, _| {
                store.opening.remove(&WindowTarget::Hub);
                store.hub_window = Some(window.window_handle());
            });
            cx.new(|cx| NoteHubView::new(store, window, cx))
        });
        Self::watch_open(WindowTarget::Hub, task, cx);
    }

    /// 열린 창 목록에 남아 있는 메모의 최종 위치와 닫힘 상태를 저장합니다.
    pub(crate) fn on_sticky_window_closed(
        &mut self,
        id: NoteId,
        bounds: WindowBounds,
        cx: &mut Context<'_, Self>,
    ) {
        if self.open_sticky_windows.remove(&id).is_some() {
            self.save(
                id,
                &NotePatch {
                    is_open: Some(false),
                    bounds: Some(bounds),
                    ..Default::default()
                },
                cx,
            );
        }
    }

    /// 닫힌 허브 창의 핸들을 해제합니다.
    pub(crate) fn on_hub_window_closed(&mut self, cx: &mut Context<'_, Self>) {
        self.hub_window = None;
        cx.notify();
    }

    /// 창 위치나 크기가 변경된 경우에만 저장합니다.
    pub(crate) fn update_bounds(
        &mut self,
        id: NoteId,
        bounds: WindowBounds,
        cx: &mut Context<'_, Self>,
    ) {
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

    /// 메모 본문을 저장하고 성공 여부를 반환합니다.
    pub(crate) fn update_body(
        &mut self,
        id: NoteId,
        body: String,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        self.save(
            id,
            &NotePatch {
                body: Some(body),
                ..Default::default()
            },
            cx,
        )
    }

    /// 메모 색상을 저장합니다.
    pub(crate) fn update_color(
        &mut self,
        id: NoteId,
        color: StickyColor,
        cx: &mut Context<'_, Self>,
    ) {
        self.save(
            id,
            &NotePatch {
                color: Some(color),
                ..Default::default()
            },
            cx,
        );
    }

    /// 창 고정 상태를 전환하고 저장에 실패하면 이전 상태로 복구를 시도합니다.
    pub(crate) fn toggle_always_on_top(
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

    /// 메모를 소프트 삭제하고 열린 편집기 창을 닫습니다.
    pub(crate) fn soft_delete_note(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        if let Err(error) = self.repo.soft_delete(id, SystemTime::now().into()) {
            self.report(error, cx);
            return;
        }
        self.notes.retain(|note| note.id != id);
        if let Some(handle) = self.open_sticky_windows.remove(&id) {
            // 삭제 버튼을 누른 창 자체의 이벤트 처리가 끝난 뒤 닫습니다.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            });
        }
        self.refresh(cx);
    }

    /// 자동 실행 설정을 전환하고 성공하면 화면에 반영합니다.
    pub(crate) fn toggle_auto_start(&mut self, cx: &mut Context<'_, Self>) {
        let enabled = !self.auto_start_enabled;
        match self.auto_start.set_enabled(enabled) {
            Ok(()) => {
                self.auto_start_enabled = enabled;
                cx.notify();
            }
            Err(error) => self.report(error, cx),
        }
    }

    /// 트레이와 전역 단축키에서 전달된 이벤트를 순서대로 처리합니다.
    pub(crate) fn poll_platform_events(&mut self, cx: &mut Context<'_, Self>) {
        for event in self.bridge.poll_events() {
            match event {
                PlatformEvent::NewNote => self.create_and_open_note(StickyColor::default(), cx),
                PlatformEvent::ShowHub | PlatformEvent::ToggleHub => self.open_or_focus_hub(cx),
                PlatformEvent::ShowAllNotes => self.open_notes(OpenMode::All, cx),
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
    use anyhow::Context as _;

    use super::*;

    #[test]
    fn hub_filters_do_not_hide_editors_or_limit_restoration() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let open = seed_welcome(&repo)?.context("빈 저장소에 환영 메모가 생성되지 않았습니다")?;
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
            assert_eq!(store.ids_to_open(OpenMode::RestoreOpen), [open.id]);
            assert_eq!(store.ids_to_open(OpenMode::All).len(), 2);
        }
        Ok(())
    }

    #[test]
    fn welcome_is_not_recreated_after_soft_delete() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let note = seed_welcome(&repo)?.context("빈 저장소에 환영 메모가 생성되지 않았습니다")?;
        assert!(note.is_open);
        assert_eq!(note.checklist_stats().completed, 1);
        assert!(seed_welcome(&repo)?.is_none());
        repo.soft_delete(note.id, SystemTime::now().into())?;
        assert!(seed_welcome(&repo)?.is_none());
        assert_eq!(repo.list(&NoteFilter::default())?, Vec::<Note>::new());
        Ok(())
    }
}
