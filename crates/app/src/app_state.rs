use std::{
    collections::{HashMap, HashSet},
    fmt,
    path::PathBuf,
    time::SystemTime,
};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, DisplayId, WeakEntity, Window,
    WindowOptions, component::TitleBar, point, px, size,
};
use time::{OffsetDateTime, UtcOffset};

use sticky_memo_domain::{
    MIN_STICKY_HEIGHT, MIN_STICKY_WIDTH, MonitorRect, Note, NoteFilter, NoteId, NotePatch,
    StickyColor, WindowBounds, clamp_bounds_to_monitors,
};
use sticky_memo_platform::{
    AutoStart, DesktopBridge, OsAutoStart, PlatformError, PlatformEvent, active_monitors,
    set_window_always_on_top,
};
use sticky_memo_storage::{NoteRepository, SqliteNoteRepository, StorageError, StorageMode};

use crate::{hub_view::NoteHubView, sticky_view::StickyNoteView};

/// 현재 운영체제의 기본 보조 키로 단축키를 표시합니다.
pub(crate) fn shortcut_label(key: char) -> String {
    #[cfg(target_os = "macos")]
    let modifier = "⌘";
    #[cfg(not(target_os = "macos"))]
    let modifier = "Ctrl+";
    format!("{modifier}{key}")
}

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
        format!(
            "# Sticky Memo\n\n- [ ] 새 메모 ({})\n- [ ] 미리보기 ({})에서 체크박스 클릭\n- [x] 자동 저장 켜짐",
            shortcut_label('N'), shortcut_label('E')
        ),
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

struct StickyWindow {
    handle: AnyWindowHandle,
    view: WeakEntity<StickyNoteView>,
    effective_pinned: bool,
}

/// 논리 좌표로 복원 위치를 보정하고 창 중심이 놓일 디스플레이를 선택합니다.
fn restore_bounds(
    bounds: WindowBounds,
    displays: &[(DisplayId, MonitorRect)],
) -> (WindowBounds, Option<DisplayId>) {
    if displays.is_empty() {
        return (clamp_bounds_to_monitors(bounds, &active_monitors()), None);
    }
    let monitors = displays.iter().map(|(_, rect)| *rect).collect::<Vec<_>>();
    let bounds = clamp_bounds_to_monitors(bounds, &monitors);
    let center_x = bounds.x.unwrap_or_default() + bounds.width / 2.0;
    let center_y = bounds.y.unwrap_or_default() + bounds.height / 2.0;
    let display = displays
        .iter()
        .find(|(_, rect)| rect.contains_point(center_x, center_y));
    (bounds, display.map(|(id, _)| *id))
}

/// 메모와 검색 결과를 관리하고 창 상태를 저장소와 동기화합니다.
pub(crate) struct AppStore {
    repo: SqliteNoteRepository,
    notes: Vec<Note>,
    // 검색에서 제외된 메모도 열린 편집기에서 계속 접근합니다.
    results: Option<Vec<Note>>,
    filter: NoteFilter,
    hub_window: Option<AnyWindowHandle>,
    open_sticky_windows: HashMap<NoteId, StickyWindow>,
    opening: HashSet<WindowTarget>,
    auto_start: OsAutoStart,
    auto_start_enabled: bool,
    storage_mode: StorageMode,
    db_path: PathBuf,
    bridge: DesktopBridge,
    last_error: Option<&'static str>,
    local_offset: UtcOffset,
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
        local_offset: UtcOffset,
    ) -> Self {
        let filter = NoteFilter::default();
        let notes = repo.list(&filter).inspect_err(
            |error| tracing::error!(%error, db = %db_path.display(), "초기 메모 목록 조회 실패"),
        );
        let enabled = auto_start
            .is_enabled()
            .inspect_err(|error| tracing::error!(%error, "자동 실행 설정 조회 실패"));
        let last_error = if notes.is_err() {
            Some("메모 목록을 불러오지 못했습니다.")
        } else if enabled.is_err() {
            Some("자동 실행 설정을 확인하지 못했습니다.")
        } else {
            None
        };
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
            local_offset,
        }
    }

    /// 상대 날짜 표시에 사용할 현지 시각을 반환합니다.
    pub(crate) fn now_local(&self) -> OffsetDateTime {
        #[cfg(target_os = "windows")]
        {
            OffsetDateTime::now_local()
                .unwrap_or_else(|_| OffsetDateTime::now_utc().to_offset(self.local_offset))
        }
        #[cfg(not(target_os = "windows"))]
        {
            OffsetDateTime::now_utc().to_offset(self.local_offset)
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
    pub(crate) fn last_error(&self) -> Option<&'static str> {
        self.last_error
    }

    /// 메모 창이 열려 있는지 확인합니다.
    pub(crate) fn is_window_open(&self, id: NoteId) -> bool {
        self.open_sticky_windows.contains_key(&id)
    }

    /// 열린 창은 마지막으로 적용된 고정 상태를, 닫힌 메모는 저장된 설정을 표시합니다.
    pub(crate) fn effective_pinned(&self, note: &Note) -> bool {
        self.open_sticky_windows
            .get(&note.id)
            .map_or(note.always_on_top, |entry| entry.effective_pinned)
    }

    /// 오류를 기록하고 허브에 표시할 메시지를 갱신합니다.
    pub(crate) fn report(&mut self, error: impl fmt::Display, cx: &mut Context<'_, Self>) {
        self.set_error(error, "작업을 완료하지 못했습니다.");
        cx.notify();
    }

    fn set_error(&mut self, error: impl fmt::Display, message: &'static str) -> &'static str {
        tracing::error!(%error, db = %self.db_path.display());
        self.last_error = Some(message);
        message
    }

    /// 이전 오류를 해제하고 허브를 갱신합니다.
    pub(crate) fn clear_error(&mut self, cx: &mut Context<'_, Self>) {
        if self.last_error.take().is_some() {
            cx.notify();
        }
    }

    /// 기본 필터에서는 전체 목록을 재사용하고 조건이 있을 때만 저장소를 조회합니다.
    fn load_results(&mut self) -> Result<(), StorageError> {
        self.results = (self.filter != NoteFilter::default())
            .then(|| self.repo.list(&self.filter))
            .transpose()?;
        Ok(())
    }

    /// 조회에 실패하면 이전 검색 결과를 비우고 오류를 보고합니다.
    fn refresh(&mut self) {
        match self.load_results() {
            Ok(()) => self.last_error = None,
            Err(error) => {
                self.results = Some(Vec::new());
                self.set_error(error, "메모를 검색하지 못했습니다.");
            }
        }
    }

    /// 저장한 메모를 목록 맨 앞으로 옮기고 검색 결과를 갱신합니다.
    fn record(&mut self, note: Note) {
        self.notes.retain(|n| n.id != note.id);
        self.notes.insert(0, note);
        self.refresh();
    }

    /// 저장에 성공한 변경만 목록에 반영합니다. 화면 갱신은 호출자가 요청합니다.
    fn persist(&mut self, id: NoteId, patch: &NotePatch) -> bool {
        match self.repo.update(id, patch, SystemTime::now().into()) {
            Ok(note) => {
                self.record(note);
                true
            }
            Err(error) => {
                self.set_error(error, "저장하지 못했습니다.");
                false
            }
        }
    }

    fn save(&mut self, id: NoteId, patch: &NotePatch, cx: &mut Context<'_, Self>) -> bool {
        let saved = self.persist(id, patch);
        cx.notify();
        saved
    }

    /// 첫 실행 시 환영 메모를 생성해 목록에 반영합니다.
    pub(crate) fn seed_welcome_note_if_empty(&mut self, cx: &mut Context<'_, Self>) {
        if self.notes.is_empty() {
            match seed_welcome(&self.repo) {
                Ok(Some(note)) => {
                    self.record(note);
                    cx.notify();
                }
                Ok(None) => (),
                Err(error) => self.report(error, cx),
            }
        }
    }

    /// 검색어를 변경하고 허브 목록을 갱신합니다.
    pub(crate) fn set_search(&mut self, query: String, cx: &mut Context<'_, Self>) {
        self.filter.search = query;
        self.refresh();
        cx.notify();
    }

    /// 색상 조건을 변경하고 허브 목록을 갱신합니다.
    pub(crate) fn set_color_filter(
        &mut self,
        color: Option<StickyColor>,
        cx: &mut Context<'_, Self>,
    ) {
        self.filter.color = color;
        self.refresh();
        cx.notify();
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
                self.record(created);
                cx.notify();
                self.open_sticky_window(id, cx);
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
    pub(crate) fn open_sticky_window(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        let Some(note) = self.note(id) else { return };
        let bounds = note.bounds;
        let target = WindowTarget::Sticky(id);
        if !self.begin_open(
            target,
            self.open_sticky_windows.get(&id).map(|entry| entry.handle),
            cx,
        ) {
            return;
        }
        let displays = cx
            .displays()
            .into_iter()
            .map(|display| {
                let area = display.visible_bounds();
                (
                    display.id(),
                    MonitorRect {
                        x: area.origin.x.into(),
                        y: area.origin.y.into(),
                        width: area.size.width.into(),
                        height: area.size.height.into(),
                    },
                )
            })
            .collect::<Vec<_>>();
        let (bounds, display_id) = restore_bounds(bounds, &displays);
        let options = WindowOptions {
            display_id,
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
            let view = cx.new(|cx| StickyNoteView::new(store.clone(), id, window, cx));
            store.update(cx, |store, cx| {
                store.opening.remove(&target);
                let Some(note) = store.note(id) else {
                    window.remove_window();
                    return;
                };
                let pinned = note.always_on_top;
                let changed = !note.is_open || note.bounds != bounds;
                store.open_sticky_windows.insert(
                    id,
                    StickyWindow {
                        handle: window.window_handle(),
                        view: view.downgrade(),
                        effective_pinned: false,
                    },
                );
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
                if pinned && let Err(message) = store.set_always_on_top(id, true, window, cx) {
                    view.update(cx, |view, cx| view.pin_failed(true, message, cx));
                }
                cx.notify();
            });
            view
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
            self.open_sticky_window(id, cx);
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

    /// 닫힘 상태와 마지막 유효 좌표를 저장한 후에만 창 추적을 종료합니다.
    pub(crate) fn close_sticky_window(
        &mut self,
        id: NoteId,
        bounds: Option<WindowBounds>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if !self.open_sticky_windows.contains_key(&id) {
            return true;
        }
        let patch = NotePatch {
            is_open: Some(false),
            bounds,
            ..Default::default()
        };
        if !self.save(id, &patch, cx) {
            return false;
        }
        self.open_sticky_windows.remove(&id);
        true
    }

    /// 창이 직접 제거된 경우에도 이전 창의 핸들을 정리합니다.
    pub(crate) fn forget_window(&mut self, window: gpui_kit::WindowId, cx: &mut Context<'_, Self>) {
        if self
            .hub_window
            .is_some_and(|handle| handle.window_id() == window)
        {
            self.hub_window = None;
        }
        self.open_sticky_windows
            .retain(|_, entry| entry.handle.window_id() != window);
        cx.notify();
    }

    /// 편집기의 변경 사항을 한 번에 저장하고 열림 상태를 유지합니다.
    pub(crate) fn save_editor(
        &mut self,
        id: NoteId,
        body: Option<String>,
        bounds: Option<WindowBounds>,
    ) -> bool {
        let Some(note) = self.note(id) else {
            self.set_error(StorageError::NoteNotFound(id), "저장하지 못했습니다.");
            return false;
        };
        let body = body.filter(|body| *body != note.body);
        let bounds = bounds.filter(|bounds| *bounds != note.bounds);
        if body.is_none() && bounds.is_none() && note.is_open {
            return true;
        }
        self.persist(
            id,
            &NotePatch {
                body,
                bounds,
                is_open: Some(true),
                ..Default::default()
            },
        )
    }

    /// 저장소를 다시 대여하지 않고 열린 편집기의 대기 중인 변경을 저장합니다.
    fn flush_window(&mut self, id: NoteId, cx: &mut App) -> bool {
        let Some(entry) = self.open_sticky_windows.get(&id) else {
            return true;
        };
        let Some(view) = entry.view.upgrade() else {
            self.open_sticky_windows.remove(&id);
            return true;
        };
        view.update(cx, |view, cx| view.flush_editor(self, cx))
    }

    /// 한 창에서 실패해도 나머지 창의 저장을 계속합니다.
    pub(crate) fn flush_all(&mut self, cx: &mut App) -> bool {
        let windows = self
            .open_sticky_windows
            .iter()
            .map(|(&id, entry)| (id, entry.handle))
            .collect::<Vec<_>>();
        let mut failed = None;
        for (id, handle) in windows {
            if !self.flush_window(id, cx) {
                failed = Some(handle);
            }
        }
        if let Some(handle) = failed {
            self.last_error = Some("저장하지 못했습니다.");
            if let Err(error) = handle.update(cx, |_, window, _| window.activate_window()) {
                tracing::error!(%error, "저장에 실패한 메모 창을 활성화하지 못했습니다.");
            }
            return false;
        }
        true
    }

    /// 모든 편집기를 저장한 경우에만 앱을 종료합니다.
    pub(crate) fn request_quit(&mut self, cx: &mut App) {
        if self.flush_all(cx) {
            cx.quit();
        }
    }

    /// 메모 색상을 저장하고 성공 여부를 반환합니다.
    pub(crate) fn update_color(
        &mut self,
        id: NoteId,
        color: StickyColor,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let saved = self.persist(
            id,
            &NotePatch {
                color: Some(color),
                ..Default::default()
            },
        );
        if !saved {
            self.last_error = Some("메모 색상을 저장하지 못했습니다.");
        }
        cx.notify();
        saved
    }

    /// 재시도해도 같은 상태가 되도록 고정 여부를 명시적으로 적용합니다.
    ///
    /// # Errors
    /// 창 제어, 설정 저장 또는 복구에 실패하면 메모와 허브에 표시할 메시지를 반환합니다.
    pub(crate) fn set_always_on_top(
        &mut self,
        id: NoteId,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Result<bool, &'static str> {
        let result = if let Some(entry) = self.open_sticky_windows.get(&id) {
            let mut pinned = entry.effective_pinned;
            let result = self.apply_pin(id, &mut pinned, enabled, |value| {
                set_window_always_on_top(window, value)
            });
            if let Some(entry) = self.open_sticky_windows.get_mut(&id) {
                entry.effective_pinned = pinned;
            }
            result
        } else {
            Err(self.set_error(id, "고정할 메모 창을 찾지 못했습니다."))
        };
        cx.notify();
        result
    }

    fn apply_pin(
        &mut self,
        id: NoteId,
        pinned: &mut bool,
        enabled: bool,
        mut apply: impl FnMut(bool) -> Result<(), PlatformError>,
    ) -> Result<bool, &'static str> {
        const RESTORE_FAILED: &str = "창 고정을 복원하지 못했습니다.";
        const ROLLBACK_FAILED: &str = "창 고정 저장과 복구에 실패했습니다.";
        let Some(note) = self.note(id) else {
            return Err(self.set_error(StorageError::NoteNotFound(id), "메모를 찾지 못했습니다."));
        };
        let saved = note.always_on_top;
        let previous = *pinned;
        if enabled != previous {
            apply(enabled).map_err(|error| {
                let message = if saved && enabled {
                    RESTORE_FAILED
                } else {
                    "창 고정을 변경하지 못했습니다."
                };
                self.set_error(error, message)
            })?;
            *pinned = enabled;
        }
        // 복원하거나 저장된 상태로 되돌릴 때는 메모 수정 시각을 변경하지 않습니다.
        if saved == enabled {
            if matches!(self.last_error, Some(RESTORE_FAILED | ROLLBACK_FAILED)) {
                self.last_error = None;
            }
            return Ok(enabled);
        }
        if self.persist(
            id,
            &NotePatch {
                always_on_top: Some(enabled),
                ..Default::default()
            },
        ) {
            return Ok(enabled);
        }
        if previous != enabled {
            apply(previous).map_err(|error| self.set_error(error, ROLLBACK_FAILED))?;
            *pinned = previous;
        }
        let message = "창 고정 설정을 저장하지 못했습니다.";
        self.last_error = Some(message);
        Err(message)
    }

    /// 메모를 소프트 삭제하고 열린 편집기 창을 닫습니다.
    pub(crate) fn soft_delete_note(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        if !self.flush_window(id, cx) {
            return;
        }
        if let Err(error) = self.repo.soft_delete(id, SystemTime::now().into()) {
            self.set_error(error, "메모를 삭제하지 못했습니다.");
            cx.notify();
            return;
        }
        self.notes.retain(|note| note.id != id);
        if let Some(StickyWindow { handle, .. }) = self.open_sticky_windows.remove(&id) {
            // 삭제 버튼을 누른 창 자체의 이벤트 처리가 끝난 뒤 닫습니다.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            });
        }
        self.refresh();
        cx.notify();
    }

    /// 자동 실행 설정을 전환하고 성공하면 화면에 반영합니다.
    pub(crate) fn toggle_auto_start(&mut self, cx: &mut Context<'_, Self>) {
        let enabled = !self.auto_start_enabled;
        match self.auto_start.set_enabled(enabled) {
            Ok(()) => {
                self.auto_start_enabled = enabled;
                self.clear_error(cx);
                cx.notify();
            }
            Err(error) => {
                self.set_error(error, "자동 실행 설정을 변경하지 못했습니다.");
                cx.notify();
            }
        }
    }

    /// 트레이와 전역 단축키에서 전달된 이벤트를 순서대로 처리합니다.
    pub(crate) fn poll_platform_events(&mut self, cx: &mut Context<'_, Self>) {
        for event in self.bridge.poll_events() {
            match event {
                PlatformEvent::NewNote => self.create_and_open_note(StickyColor::default(), cx),
                PlatformEvent::ShowHub => self.open_or_focus_hub(cx),
                PlatformEvent::ToggleHub => {
                    if let Some(handle) = self.hub_window.take()
                        && handle
                            .update(cx, |_, window, _| window.remove_window())
                            .is_ok()
                    {
                        continue;
                    }
                    self.open_or_focus_hub(cx);
                }
                PlatformEvent::ShowAllNotes => self.open_notes(OpenMode::All, cx),
                PlatformEvent::Quit => {
                    self.request_quit(cx);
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

    fn test_store(repo: SqliteNoteRepository) -> AppStore {
        AppStore::new(
            repo,
            StorageMode::Standard,
            PathBuf::new(),
            OsAutoStart::new("sticky-memo-test", PathBuf::new()),
            DesktopBridge::inactive(),
            UtcOffset::UTC,
        )
    }

    #[test]
    fn pin_failure_and_restore_retry_use_actual_window_state() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let note = seed_welcome(&repo)?.context("환영 메모가 없습니다.")?;
        let mut store = test_store(repo);
        let mut pinned = false;
        let fail = |_| Err(PlatformError::WindowControl("테스트".into()));
        assert_eq!(
            store.apply_pin(note.id, &mut pinned, true, fail),
            Err("창 고정을 변경하지 못했습니다.")
        );
        assert!(!pinned);
        assert_eq!(store.note(note.id), Some(&note));
        assert_eq!(
            store.apply_pin(note.id, &mut pinned, true, |_| Ok(())),
            Ok(true)
        );
        assert!(pinned);
        let saved = store
            .repo
            .get(note.id)?
            .context("저장된 메모가 없습니다.")?;
        assert!(saved.always_on_top);

        // 새 창은 저장된 설정과 관계없이 비고정 상태에서 복원을 시작합니다.
        pinned = false;
        assert_eq!(
            store.apply_pin(note.id, &mut pinned, true, fail),
            Err("창 고정을 복원하지 못했습니다.")
        );
        assert_eq!(store.last_error(), Some("창 고정을 복원하지 못했습니다."));
        assert!(!pinned);
        assert_eq!(
            store.apply_pin(note.id, &mut pinned, true, |_| Ok(())),
            Ok(true)
        );
        assert!(pinned);
        assert_eq!(store.last_error(), None);
        assert_eq!(store.repo.get(note.id)?, Some(saved));
        assert_eq!(
            store.apply_pin(note.id, &mut pinned, false, |_| Ok(())),
            Ok(false)
        );
        assert!(!pinned);
        Ok(())
    }

    #[test]
    fn pin_save_failure_rolls_back_or_retries_only_the_write() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let note = seed_welcome(&repo)?.context("환영 메모가 없습니다.")?;
        let mut store = test_store(repo);
        store.repo.purge(note.id)?;
        let mut pinned = false;
        let mut calls = Vec::new();
        let result = store.apply_pin(note.id, &mut pinned, true, |enabled| {
            calls.push(enabled);
            Ok(())
        });
        assert_eq!(result, Err("창 고정 설정을 저장하지 못했습니다."));
        assert_eq!(store.last_error(), result.err());
        assert_eq!(calls, [true, false]);
        assert!(!pinned);
        let result = store.apply_pin(note.id, &mut pinned, true, |enabled| {
            if enabled {
                Ok(())
            } else {
                Err(PlatformError::WindowControl("테스트".into()))
            }
        });
        assert_eq!(result, Err("창 고정 저장과 복구에 실패했습니다."));
        assert_eq!(store.last_error(), result.err());
        assert!(pinned);
        assert_eq!(store.note(note.id), Some(&note));

        store.repo.create(&note)?;
        calls.clear();
        let result = store.apply_pin(note.id, &mut pinned, true, |enabled| {
            calls.push(enabled);
            Ok(())
        });
        assert_eq!(result, Ok(true));
        assert_eq!(calls, Vec::<bool>::new());
        assert!(pinned);
        assert!(
            store
                .repo
                .get(note.id)?
                .context("저장된 메모가 없습니다.")?
                .always_on_top
        );
        Ok(())
    }

    #[test]
    fn restored_center_selects_the_logical_display_after_clamping() {
        let primary = MonitorRect {
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let left = MonitorRect {
            x: -1280.0,
            y: 0.0,
            width: 1280.0,
            height: 720.0,
        };
        let displays = [(DisplayId::new(1), primary), (DisplayId::new(2), left)];
        let mut bounds = WindowBounds {
            x: Some(-400.0),
            y: Some(30.0),
            ..WindowBounds::default()
        };
        assert_eq!(
            restore_bounds(bounds, &displays),
            (bounds, Some(displays[1].0))
        );
        bounds.x = Some(-80.0);
        assert_eq!(
            restore_bounds(bounds, &displays),
            (bounds, Some(displays[0].0))
        );
        bounds.x = Some(-3000.0);
        let (clamped, display) = restore_bounds(bounds, &displays);
        assert_eq!(clamped.x, Some(0.0));
        assert_eq!(display, Some(displays[0].0));
    }

    #[test]
    fn failed_edit_keeps_saved_body_and_retry_preserves_open_state() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let note = seed_welcome(&repo)?.context("환영 메모가 없습니다.")?;
        let mut store = test_store(repo);
        let bounds = WindowBounds {
            x: Some(-460.0),
            y: Some(60.0),
            ..WindowBounds::default()
        };
        let save = |store: &mut AppStore| {
            store.save_editor(note.id, Some("마지막 편집".into()), Some(bounds))
        };
        store.repo.purge(note.id)?;
        assert!(!save(&mut store));
        assert_eq!(store.note(note.id), Some(&note));
        assert_eq!(store.last_error(), Some("저장하지 못했습니다."));
        store.repo.create(&note)?;
        assert!(save(&mut store));
        assert!(store.last_error().is_none());
        let saved = store
            .repo
            .get(note.id)?
            .context("저장한 메모가 없습니다.")?;
        assert!(saved.is_open);
        assert_eq!(saved.body, "마지막 편집");
        assert_eq!(saved.bounds, bounds);
        store.repo.soft_delete(note.id, OffsetDateTime::now_utc())?;
        let restored = store.repo.restore(note.id, OffsetDateTime::now_utc())?;
        assert_eq!(restored.body, saved.body);
        Ok(())
    }

    #[test]
    fn hub_filters_do_not_hide_editors_or_limit_restoration() -> anyhow::Result<()> {
        let repo = SqliteNoteRepository::open_in_memory()?;
        let open = seed_welcome(&repo)?.context("빈 저장소에 환영 메모가 생성되지 않았습니다")?;
        let mut closed = Note::new("회의록 정리", StickyColor::Mint, SystemTime::now().into());
        closed.is_open = false;
        repo.create(&closed)?;
        let mut store = test_store(repo);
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
        assert!(note.body.contains(&shortcut_label('N')));
        assert!(note.body.contains(&shortcut_label('E')));
        assert!(note.body.contains("자동 저장 켜짐"));
        assert_eq!(note.checklist_stats().completed, 1);
        assert!(seed_welcome(&repo)?.is_none());
        repo.soft_delete(note.id, SystemTime::now().into())?;
        assert!(seed_welcome(&repo)?.is_none());
        assert_eq!(repo.list(&NoteFilter::default())?, Vec::<Note>::new());
        Ok(())
    }
}
