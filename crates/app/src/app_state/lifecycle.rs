//! 허브와 메모 창의 수명 주기를 관리하고 플랫폼 이벤트를 처리합니다.

use std::ops::ControlFlow;

use gpui_kit::{AnyWindowHandle, AppContext as _, Context};
use time::OffsetDateTime;

use sticky_memo_domain::{Note, NoteColor, NoteId, NotePatch, StickyColor, WindowBounds};
use sticky_memo_platform::PlatformEvent;

use super::{
    AppStore,
    errors::{NoteErrorAction, StoreErrorKind},
    placement,
    windows::WindowTarget,
};
use crate::{hub_view::NoteHubView, sticky_view::StickyNoteView};

/// 최신순 목록에서 열려 있던 메모의 ID를 오래된 순으로 선택합니다.
fn select_restored_notes(notes: &[Note]) -> Vec<NoteId> {
    notes
        .iter()
        .rev()
        .filter(|note| note.is_open)
        .map(|note| note.id)
        .collect()
}

impl AppStore {
    /// 열린 메모 창과 생성 중인 메모 창의 수에 따라 위치를 조정해 새 메모를 엽니다.
    pub(crate) fn create_and_open_note(
        &mut self,
        color: impl Into<NoteColor>,
        cx: &mut Context<'_, Self>,
    ) {
        let mut note = Note::new("", color, OffsetDateTime::now_utc());
        let position = placement::next_position(self.windows.sticky_count_including_opening());
        note.bounds.x = Some(position);
        note.bounds.y = Some(position);
        note.is_open = false;
        match self.catalog.create(&note) {
            Ok(id) => {
                if self.is_load_failed() {
                    self.reload_notes(cx);
                } else {
                    self.refresh();
                    cx.notify();
                }
                self.open_sticky_window(id, cx);
            }
            Err(error) => self.report(error, cx),
        }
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
                    store.windows.cancel_open(target);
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
        if !self.windows.begin_open(target, cx) {
            return;
        }
        let (options, bounds) = placement::sticky_options(bounds, cx);
        let store = cx.entity();
        let task = gpui_kit::open_window(options, cx, move |window, cx| {
            let view = cx.new(|cx| StickyNoteView::new(store.clone(), id, window, cx));
            store.update(cx, |store, cx| {
                let Some(note) = store.note(id) else {
                    store.windows.cancel_open(target);
                    window.remove_window();
                    return;
                };
                let saved_pin = note.always_on_top;
                let changed = !note.is_open || note.bounds != bounds;
                store
                    .windows
                    .register_sticky(id, window.window_handle(), view.downgrade());
                if changed
                    && !store.save(
                        id,
                        &NotePatch {
                            is_open: Some(true),
                            bounds: Some(bounds),
                            ..Default::default()
                        },
                        cx,
                    )
                {
                    view.update(cx, |view, cx| view.open_save_failed(bounds, cx));
                }
                // 복원도 일반 요청과 같은 경로에서 검증하고, 실패 시 저장된 설정으로 재시도합니다.
                if saved_pin
                    && let Err(message) = store.set_always_on_top(id, saved_pin, window, cx)
                {
                    view.update(cx, |view, cx| view.pin_failed(saved_pin, message, cx));
                }
                cx.notify();
            });
            view
        });
        Self::watch_open(target, task, cx);
    }

    /// 이전에 열린 상태로 저장된 메모 창을 복원합니다.
    pub(crate) fn open_all_restored_notes(&mut self, cx: &mut Context<'_, Self>) {
        for id in select_restored_notes(self.catalog.all()) {
            self.open_sticky_window(id, cx);
        }
    }

    /// 허브 창을 열거나 기존 창을 활성화합니다.
    pub(crate) fn open_or_focus_hub(&mut self, cx: &mut Context<'_, Self>) {
        if !self.windows.begin_open(WindowTarget::Hub, cx) {
            return;
        }
        let options = placement::hub_options(cx);
        let store = cx.entity();
        let task = gpui_kit::open_window(options, cx, move |window, cx| {
            store.update(cx, |store, _| {
                store.windows.register_hub(window.window_handle());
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
        if !self.windows.is_open(id) {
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
        self.windows.remove_sticky(id);
        true
    }

    /// 닫는 중인 편집기에 다시 접근하지 않고 빈 메모를 영구 삭제합니다.
    pub(crate) fn purge_empty_sticky_window(
        &mut self,
        id: NoteId,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let purged = self.purge_empty_note(id);
        if purged {
            self.windows.remove_sticky(id);
        }
        cx.notify();
        purged
    }

    fn purge_empty_note(&mut self, id: NoteId) -> bool {
        let result = self.catalog.purge(id);
        if !self.finish_note_action(id, NoteErrorAction::Delete, result.map(|_| ())) {
            return false;
        }
        if let Some(dir) = self.data_dir()
            && let Err(error) = sticky_memo_storage::purge_note_attachments(dir, id)
        {
            tracing::warn!(%id, ?error, "영구 삭제한 메모의 첨부 디렉터리를 정리하지 못했습니다.");
        }
        if self.last_deleted == Some(id) {
            self.last_deleted = None;
        }
        self.resolve(StoreErrorKind::Pin(id));
        true
    }

    /// 창이 직접 제거된 경우에도 이전 창의 핸들을 정리합니다.
    pub(crate) fn forget_window(&mut self, window: gpui_kit::WindowId, cx: &mut Context<'_, Self>) {
        self.windows.forget(window);
        cx.notify();
    }

    /// 편집 내용을 저장한 뒤 빈 메모만 영구 삭제하고 나머지는 휴지통으로 보냅니다.
    fn delete_after_flush(&mut self, id: NoteId) -> bool {
        if self.catalog.note(id).is_some_and(Note::is_empty) {
            return self.purge_empty_note(id);
        }
        let result = self.catalog.soft_delete(id);
        if !self.finish_note_action(id, NoteErrorAction::Delete, result) {
            return false;
        }
        self.last_deleted = Some(id);
        self.resolve(StoreErrorKind::Pin(id));
        true
    }

    /// 열린 편집기의 변경 사항을 먼저 저장하고 삭제에 성공한 창만 닫습니다.
    pub(crate) fn soft_delete_note(&mut self, id: NoteId, cx: &mut Context<'_, Self>) {
        if !self.flush_window(id, cx) {
            return;
        }
        if self.delete_after_flush(id)
            && let Some(handle) = self.windows.remove_sticky(id)
        {
            // 삭제 버튼을 누른 창 자체의 이벤트 처리가 끝난 뒤 닫습니다.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            });
        }
        cx.notify();
    }

    /// 마지막으로 삭제한 메모를 다시 열고 복원에 실패하면 재시도 대상을 유지합니다.
    pub(crate) fn restore_last_deleted(&mut self, cx: &mut Context<'_, Self>) {
        let Some(id) = self.last_deleted else { return };
        let result = self.catalog.restore(id);
        if self.finish_note_action(id, NoteErrorAction::Restore, result.map(|_| ())) {
            self.last_deleted = None;
            self.open_sticky_window(id, cx);
        }
        cx.notify();
    }

    /// 모든 편집기를 저장한 경우에만 앱을 종료합니다.
    pub(crate) fn request_quit(&mut self, cx: &mut Context<'_, Self>) {
        if self.flush_all_interactive(cx) {
            cx.quit();
        }
    }

    /// 열려 있는 허브를 닫고, 닫을 창이 없으면 허브를 엽니다.
    fn toggle_hub_window(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(handle) = self.windows.take_hub()
            && handle
                .update(cx, |_, window, _| window.remove_window())
                .is_ok()
        {
            return;
        }
        self.open_or_focus_hub(cx);
    }

    /// 종료 요청을 받으면 이번 폴링에서 남은 이벤트 처리를 중단합니다.
    pub(super) fn handle_platform_event(
        &mut self,
        event: PlatformEvent,
        cx: &mut Context<'_, Self>,
    ) -> ControlFlow<()> {
        match event {
            PlatformEvent::NewNote => self.create_and_open_note(StickyColor::default(), cx),
            PlatformEvent::ShowHub => self.open_or_focus_hub(cx),
            PlatformEvent::ToggleHub => self.toggle_hub_window(cx),
            PlatformEvent::Quit => {
                self.request_quit(cx);
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf};

    use time::UtcOffset;

    use sticky_memo_platform::{DesktopBridge, OsAutoStart};
    use sticky_memo_storage::{
        AttachmentFormat, SqliteNoteRepository, StorageError, StorageMode,
        resolve_note_attachment_path, save_note_attachment,
    };

    use super::*;

    fn test_store() -> Result<AppStore, StorageError> {
        Ok(store_with_repo(
            SqliteNoteRepository::open_in_memory()?,
            PathBuf::new(),
        ))
    }

    fn store_with_repo(repo: SqliteNoteRepository, db_path: PathBuf) -> AppStore {
        AppStore::new(
            repo,
            StorageMode::Standard,
            db_path,
            OsAutoStart::new("sticky-memo-test", PathBuf::new()),
            DesktopBridge::inactive(),
            UtcOffset::UTC,
        )
    }

    struct TestDataDir(PathBuf);

    impl Drop for TestDataDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn store_in_temp_dir() -> anyhow::Result<(TestDataDir, AppStore)> {
        let path = env::temp_dir().join(format!("sticky-memo-purge-{}", NoteId::new()));
        fs::create_dir(&path)?;
        let dir = TestDataDir(path);
        let db_path = dir.0.join("sticky-memo.sqlite");
        let store = store_with_repo(SqliteNoteRepository::open(&db_path)?, db_path);
        Ok((dir, store))
    }

    #[test]
    fn only_successful_purge_removes_the_note_attachment_directory() -> anyhow::Result<()> {
        let (_dir, mut store) = store_in_temp_dir()?;
        let note = Note::new("", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        let data = store.attachment_data_dir().unwrap();
        let src = save_note_attachment(data, note.id, AttachmentFormat::Png, b"\x89PNG\r\n\x1a\n")?;
        let file = resolve_note_attachment_path(data, note.id, &src).unwrap();

        assert!(!store.purge_empty_note(note.id));
        assert!(file.is_file());
        store.catalog.create(&note)?;
        assert!(store.purge_empty_note(note.id));
        assert!(!file.parent().unwrap().exists());
        Ok(())
    }

    #[test]
    fn attachment_cleanup_failure_does_not_undo_purge() -> anyhow::Result<()> {
        let (dir, mut store) = store_in_temp_dir()?;
        let note = Note::new("", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        let id = store.catalog.create(&note)?;
        let attachments = dir.0.join("attachments");
        fs::create_dir(&attachments)?;
        // 디렉터리 대신 일반 파일이 있으면 권한 설정과 무관하게 정리가 실패합니다.
        let file = attachments.join(id.to_string());
        fs::write(&file, b"keep")?;
        assert!(store.purge_empty_note(id));
        store.catalog.reload()?;
        assert!(store.note(id).is_none());
        assert!(file.is_file());
        Ok(())
    }

    #[test]
    fn closing_an_emptied_editor_purges_even_a_stale_saved_body() -> anyhow::Result<()> {
        let mut store = test_store()?;
        let note = Note::new(
            "지우기 전 본문",
            StickyColor::Mint,
            OffsetDateTime::UNIX_EPOCH,
        );
        let id = store.catalog.create(&note)?;
        store.show_error(StoreErrorKind::Pin(NoteId::new()), "다른 창");
        store.show_error(StoreErrorKind::Pin(id), "닫는 창");

        assert!(store.purge_empty_note(id));
        assert_eq!(store.last_error(), Some("다른 창"));
        assert_eq!(store.last_deleted(), None);
        store.catalog.reload()?;
        assert!(store.note(id).is_none());
        assert!(matches!(
            store.catalog.restore(id),
            Err(StorageError::NoteNotFound(missing)) if missing == id
        ));
        Ok(())
    }

    #[test]
    fn deleting_whitespace_after_flush_preserves_previous_undo() -> anyhow::Result<()> {
        let mut store = test_store()?;
        let now = OffsetDateTime::UNIX_EPOCH;
        let previous = store
            .catalog
            .create(&Note::new("복원 대상", StickyColor::Mint, now))?;
        assert!(store.delete_after_flush(previous));
        let id = store
            .catalog
            .create(&Note::new("편집 전", StickyColor::Sky, now))?;
        store.catalog.save_editor(id, Some(" \t\n".into()), None)?;

        assert!(store.delete_after_flush(id));
        assert!(store.note(id).is_none());
        assert_eq!(store.last_deleted(), Some(previous));
        assert!(matches!(
            store.catalog.restore(id),
            Err(StorageError::NoteNotFound(_))
        ));
        assert_eq!(store.catalog.restore(previous)?.body, "복원 대상");
        Ok(())
    }

    #[test]
    fn only_successful_purge_clears_a_matching_undo_target() -> anyhow::Result<()> {
        let mut store = test_store()?;
        let note = Note::new("", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        store.last_deleted = Some(note.id);
        assert!(!store.purge_empty_note(note.id));
        assert_eq!(store.last_deleted(), Some(note.id));
        store.catalog.create(&note)?;
        assert!(store.delete_after_flush(note.id));
        assert_eq!(store.last_deleted(), None);
        Ok(())
    }

    #[test]
    fn nonempty_note_survives_close_and_can_be_restored_after_delete() -> anyhow::Result<()> {
        let mut store = test_store()?;
        let note = Note::new("", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        let id = store.catalog.create(&note)?;
        store
            .catalog
            .save_editor(id, Some("새 본문".into()), None)?;
        store.catalog.update(
            id,
            &NotePatch {
                is_open: Some(false),
                ..Default::default()
            },
        )?;
        store.catalog.reload()?;
        assert!(
            store
                .note(id)
                .is_some_and(|note| !note.is_open && note.body == "새 본문")
        );
        assert!(store.delete_after_flush(id));
        assert!(store.note(id).is_none());
        assert_eq!(store.last_deleted(), Some(id));
        let restored = store.catalog.restore(id)?;
        assert!(restored.is_open);
        assert_eq!(restored.body, "새 본문");
        assert_eq!(store.note(id), Some(&restored));
        Ok(())
    }

    #[test]
    fn restore_skips_closed_notes_and_opens_oldest_first() {
        let oldest = Note::new("이전", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        let mut closed = Note::new("닫힘", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        closed.is_open = false;
        let newest = Note::new(
            "최근",
            StickyColor::Mint,
            OffsetDateTime::UNIX_EPOCH + time::Duration::SECOND,
        );
        let notes = [newest, closed, oldest];
        assert_eq!(select_restored_notes(&notes), [notes[2].id, notes[0].id]);
    }
}
