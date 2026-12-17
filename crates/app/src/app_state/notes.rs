//! 전체 메모 목록과 허브 검색 결과를 관리합니다.

use time::OffsetDateTime;

use sticky_memo_domain::{Note, NoteFilter, NoteId, NotePatch, StickyColor, WindowBounds};
use sticky_memo_storage::{NoteRepository, StorageError};

use crate::shortcuts::LocalShortcut;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CatalogLoadState {
    Ready,
    LoadFailed,
}

/// 편집기와 창 복원에 필요한 전체 목록을 허브 필터와 독립적으로 유지합니다.
#[derive(Debug)]
pub(super) struct NoteCatalog<R: NoteRepository> {
    repo: R,
    notes: Vec<Note>,
    filter: NoteFilter,
    results: Option<Vec<Note>>,
    load_state: CatalogLoadState,
}

impl<R: NoteRepository> NoteCatalog<R> {
    /// 초기 조회가 실패해도 같은 저장소로 재시도할 수 있도록 유지합니다.
    pub(super) fn new(repo: R) -> Self {
        let mut catalog = Self {
            repo,
            notes: Vec::new(),
            filter: NoteFilter::default(),
            results: None,
            load_state: CatalogLoadState::LoadFailed,
        };
        if let Err(error) = catalog.reload() {
            tracing::error!(%error, "초기 메모 목록 조회 실패");
        }
        catalog
    }

    /// 메모와 같은 저장소에서 앱 설정을 읽고 쓸 수 있도록 합니다.
    pub(super) fn repo(&self) -> &R {
        &self.repo
    }

    /// 전체 목록을 다시 불러와야 하는지 확인합니다.
    pub(super) fn is_load_failed(&self) -> bool {
        self.load_state == CatalogLoadState::LoadFailed
    }

    /// 전체 목록을 먼저 갱신하고 현재 필터를 다시 적용합니다.
    pub(super) fn reload(&mut self) -> Result<(), StorageError> {
        self.notes = self.repo.list(&NoteFilter::default()).inspect_err(|_| {
            self.load_state = CatalogLoadState::LoadFailed;
            // 편집기의 마지막 전체 목록은 유지하고 이전 필터 결과는 숨깁니다.
            self.results = Some(Vec::new());
        })?;
        self.load_state = CatalogLoadState::Ready;
        self.load_results()
    }

    /// 전체 목록을 불러오지 못한 경우 필터 조회만 성공하는 상황을 방지합니다.
    pub(super) fn refresh(&mut self) -> Result<(), StorageError> {
        if self.is_load_failed() {
            return self.reload();
        }
        self.load_results()
    }

    fn load_results(&mut self) -> Result<(), StorageError> {
        if self.filter == NoteFilter::default() {
            self.results = None;
        } else {
            // 검색 실패 시 이전 조건의 결과가 남지 않도록 합니다.
            self.results = Some(Vec::new());
            self.results = Some(self.repo.list(&self.filter)?);
        }
        Ok(())
    }

    /// 필터 적용 전의 메모 목록을 반환합니다.
    pub(super) fn all(&self) -> &[Note] {
        &self.notes
    }

    /// 현재 허브에 표시할 메모 목록을 반환합니다.
    pub(super) fn notes(&self) -> &[Note] {
        self.results.as_deref().unwrap_or(&self.notes)
    }

    /// 허브 검색에서 제외된 메모도 전체 목록에서 조회합니다.
    pub(super) fn note(&self, id: NoteId) -> Option<&Note> {
        self.notes.iter().find(|note| note.id == id)
    }

    /// 현재 허브의 검색 조건을 반환합니다.
    pub(super) fn filter(&self) -> &NoteFilter {
        &self.filter
    }

    /// 검색 조건을 함께 변경한 뒤 결과를 한 번만 갱신합니다.
    pub(super) fn set_filter(
        &mut self,
        change: impl FnOnce(&mut NoteFilter),
    ) -> Result<(), StorageError> {
        change(&mut self.filter);
        self.refresh()
    }

    /// 삭제한 메모까지 포함해 저장소가 비어 있을 때만 환영 메모를 생성합니다.
    pub(super) fn seed_welcome(&mut self) -> Result<bool, StorageError> {
        if self.is_load_failed() || !self.notes.is_empty() {
            return Ok(false);
        }
        let all = NoteFilter {
            include_deleted: true,
            ..Default::default()
        };
        if !self.repo.list(&all)?.is_empty() {
            return Ok(false);
        }
        self.create(&Note::new(
            welcome_markdown(),
            StickyColor::default(),
            OffsetDateTime::now_utc(),
        ))?;
        Ok(true)
    }

    /// 새 메모를 저장한 뒤 전체 목록에 추가합니다.
    pub(super) fn create(&mut self, note: &Note) -> Result<NoteId, StorageError> {
        let created = self.repo.create(note)?;
        let id = created.id;
        self.insert_sorted(created);
        Ok(id)
    }

    /// 저장에 성공한 메모만 전체 목록에서 다시 정렬합니다.
    pub(super) fn update(&mut self, id: NoteId, patch: &NotePatch) -> Result<(), StorageError> {
        let saved = self.repo.update(id, patch, OffsetDateTime::now_utc())?;
        self.notes.retain(|note| note.id != id);
        self.insert_sorted(saved);
        Ok(())
    }

    /// 저장소 조회 순서와 동일하게 수정 시각과 식별자의 내림차순으로 삽입합니다.
    fn insert_sorted(&mut self, note: Note) {
        let key = (note.updated_at, note.id.as_uuid());
        let index = self
            .notes
            .partition_point(|other| (other.updated_at, other.id.as_uuid()) > key);
        self.notes.insert(index, note);
    }

    /// 편집기 변경 사항을 한 번에 저장하고 실제 쓰기 여부를 반환합니다.
    pub(super) fn save_editor(
        &mut self,
        id: NoteId,
        body: Option<String>,
        bounds: Option<WindowBounds>,
    ) -> Result<bool, StorageError> {
        let note = self.note(id).ok_or(StorageError::NoteNotFound(id))?;
        let body = body.filter(|body| *body != note.body);
        let bounds = bounds.filter(|bounds| *bounds != note.bounds);
        if body.is_none() && bounds.is_none() && note.is_open {
            return Ok(false);
        }
        self.update(
            id,
            &NotePatch {
                body,
                bounds,
                is_open: Some(true),
                ..Default::default()
            },
        )?;
        Ok(true)
    }

    /// 휴지통으로 이동한 메모를 전체 목록에서 제외합니다.
    pub(super) fn soft_delete(&mut self, id: NoteId) -> Result<(), StorageError> {
        self.repo.soft_delete(id, OffsetDateTime::now_utc())?;
        self.notes.retain(|note| note.id != id);
        Ok(())
    }

    /// 저장소에서 영구 삭제한 뒤 전체 목록에서도 메모를 제거했는지 반환합니다.
    pub(super) fn purge(&mut self, id: NoteId) -> Result<bool, StorageError> {
        self.repo.purge(id)?;
        let before = self.notes.len();
        self.notes.retain(|note| note.id != id);
        Ok(self.notes.len() != before)
    }

    /// 휴지통에서 복원한 메모를 전체 목록에 수정 시각순으로 다시 삽입합니다.
    pub(super) fn restore(&mut self, id: NoteId) -> Result<Note, StorageError> {
        let restored = self.repo.restore(id, OffsetDateTime::now_utc())?;
        self.notes.retain(|note| note.id != id);
        self.insert_sorted(restored.clone());
        Ok(restored)
    }
}

fn welcome_markdown() -> String {
    format!(
        "# Sticky Memo\n\n- [ ] 새 메모 ({})\n- [ ] 체크박스를 클릭해 완료 상태 전환 · 원문 전환 ({})\n- [ ] 상단 고정 ({})으로 화면 위에 유지\n- [x] 자동 저장 켜짐",
        LocalShortcut::NewNote.label(),
        LocalShortcut::TogglePreview.label(),
        LocalShortcut::ToggleAlwaysOnTop.label(),
    )
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use anyhow::Context as _;

    use sticky_memo_storage::SqliteNoteRepository;

    use super::*;

    struct FaultyRepository {
        inner: SqliteNoteRepository,
        fail_load: Cell<bool>,
        fail_search: Cell<bool>,
        fail_update: Cell<bool>,
        update_time: Option<OffsetDateTime>,
        queries: RefCell<Vec<NoteFilter>>,
    }

    impl FaultyRepository {
        fn new() -> Result<Self, StorageError> {
            Ok(Self {
                inner: SqliteNoteRepository::open_in_memory()?,
                fail_load: Cell::default(),
                fail_search: Cell::default(),
                fail_update: Cell::default(),
                update_time: None,
                queries: RefCell::default(),
            })
        }
    }

    impl NoteRepository for FaultyRepository {
        fn list(&self, filter: &NoteFilter) -> Result<Vec<Note>, StorageError> {
            self.queries.borrow_mut().push(filter.clone());
            let failed = if *filter == NoteFilter::default() {
                self.fail_load.get()
            } else {
                self.fail_search.get()
            };
            if failed {
                return Err(StorageError::DataDirUnavailable);
            }
            self.inner.list(filter)
        }

        fn get(&self, id: NoteId) -> Result<Option<Note>, StorageError> {
            self.inner.get(id)
        }

        fn create(&self, note: &Note) -> Result<Note, StorageError> {
            self.inner.create(note)
        }

        fn update(
            &self,
            id: NoteId,
            patch: &NotePatch,
            now: OffsetDateTime,
        ) -> Result<Note, StorageError> {
            if self.fail_update.get() {
                return Err(StorageError::DataDirUnavailable);
            }
            self.inner
                .update(id, patch, self.update_time.unwrap_or(now))
        }

        fn soft_delete(&self, id: NoteId, now: OffsetDateTime) -> Result<(), StorageError> {
            self.inner.soft_delete(id, now)
        }

        fn restore(&self, id: NoteId, now: OffsetDateTime) -> Result<Note, StorageError> {
            self.inner.restore(id, self.update_time.unwrap_or(now))
        }

        fn purge(&self, id: NoteId) -> Result<(), StorageError> {
            self.inner.purge(id)
        }
    }

    #[test]
    fn purge_removes_only_the_target_from_storage_and_catalog() -> anyhow::Result<()> {
        let mut catalog = NoteCatalog::new(SqliteNoteRepository::open_in_memory()?);
        let now = OffsetDateTime::UNIX_EPOCH;
        let id = catalog.create(&Note::new("", StickyColor::Mint, now))?;
        let other = Note::new("유지", StickyColor::Mint, now);
        catalog.create(&other)?;

        assert!(catalog.purge(id)?);
        assert!(catalog.repo.get(id)?.is_none());
        assert_eq!(catalog.all(), &[other]);
        Ok(())
    }

    #[test]
    fn failed_purge_preserves_the_catalog_entry() -> anyhow::Result<()> {
        let mut catalog = NoteCatalog::new(SqliteNoteRepository::open_in_memory()?);
        let note = Note::new("", StickyColor::Mint, OffsetDateTime::UNIX_EPOCH);
        catalog.create(&note)?;
        catalog.repo.purge(note.id)?;
        assert!(matches!(
            catalog.purge(note.id),
            Err(StorageError::NoteNotFound(id)) if id == note.id
        ));
        assert_eq!(catalog.note(note.id), Some(&note));
        Ok(())
    }

    #[test]
    fn equal_timestamps_use_descending_ids_after_create_and_update() -> anyhow::Result<()> {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut repo = FaultyRepository::new()?;
        repo.update_time = Some(now);
        let mut catalog = NoteCatalog::new(repo);
        let higher = "01234567-0000-7000-8000-000000000002".parse()?;
        let lower = "01234567-0000-7000-8000-000000000001".parse()?;
        catalog.create(&Note::with_id(higher, "큰 ID", StickyColor::Mint, now))?;
        catalog.create(&Note::with_id(lower, "작은 ID", StickyColor::Mint, now))?;
        assert_eq!(catalog.all(), catalog.repo.list(&NoteFilter::default())?);

        catalog.update(lower, &NotePatch::default())?;
        assert_eq!(catalog.all(), catalog.repo.list(&NoteFilter::default())?);
        Ok(())
    }

    #[test]
    fn clock_rollback_preserves_repository_order_after_create_and_update() -> anyhow::Result<()> {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut repo = FaultyRepository::new()?;
        repo.update_time = Some(now);
        let mut catalog = NoteCatalog::new(repo);
        let first = catalog.create(&Note::new(
            "먼저 생성",
            StickyColor::Mint,
            now + time::Duration::seconds(2),
        ))?;
        catalog.create(&Note::new(
            "나중에 생성",
            StickyColor::Mint,
            now + time::Duration::seconds(1),
        ))?;
        assert_eq!(catalog.all(), catalog.repo.list(&NoteFilter::default())?);

        catalog.update(first, &NotePatch::default())?;
        assert_eq!(catalog.all(), catalog.repo.list(&NoteFilter::default())?);
        Ok(())
    }

    #[test]
    fn clearing_both_filters_skips_intermediate_search() -> anyhow::Result<()> {
        let mut catalog = NoteCatalog::new(FaultyRepository::new()?);
        assert!(catalog.seed_welcome()?);
        catalog.set_filter(|filter| {
            filter.search = "회의록".into();
            filter.color = Some(StickyColor::Mint.into());
        })?;
        assert_eq!(catalog.notes(), []);
        catalog.repo.queries.borrow_mut().clear();
        catalog.set_filter(|filter| *filter = NoteFilter::default())?;
        assert_eq!(catalog.filter(), &NoteFilter::default());
        assert_eq!(catalog.notes(), catalog.all());
        assert_eq!(*catalog.repo.queries.borrow(), []);
        Ok(())
    }

    #[test]
    fn failed_initial_load_blocks_seed_and_retries_before_filtering() -> anyhow::Result<()> {
        let repo = FaultyRepository::new()?;
        repo.fail_load.set(true);
        let mut catalog = NoteCatalog::new(repo);
        assert!(catalog.is_load_failed());
        assert!(!catalog.seed_welcome()?);
        assert_eq!(
            catalog.repo.inner.list(&NoteFilter::default())?,
            Vec::<Note>::new()
        );

        let now = OffsetDateTime::now_utc();
        let hit = catalog
            .repo
            .create(&Note::new("회의록", StickyColor::Mint, now))?;
        let other = catalog
            .repo
            .create(&Note::new("할 일", StickyColor::Mint, now))?;
        assert!(
            catalog
                .set_filter(|filter| filter.search = "회의".into())
                .is_err()
        );
        assert!(catalog.is_load_failed());
        assert_eq!(catalog.notes(), []);
        assert_eq!(
            *catalog.repo.queries.borrow(),
            [NoteFilter::default(), NoteFilter::default()]
        );

        catalog.repo.fail_load.set(false);
        catalog.set_filter(|filter| filter.color = Some(StickyColor::Mint.into()))?;
        assert!(!catalog.is_load_failed());
        assert_eq!(catalog.all().len(), 2);
        assert_eq!(catalog.notes(), std::slice::from_ref(&hit));
        assert_eq!(catalog.note(hit.id), Some(&hit));
        assert_eq!(catalog.note(other.id), Some(&other));
        assert_eq!(
            &catalog.repo.queries.borrow()[2..],
            &[NoteFilter::default(), catalog.filter().clone()]
        );
        Ok(())
    }

    #[test]
    fn manual_creation_during_load_failure_survives_reload_without_duplicates() -> anyhow::Result<()>
    {
        let repo = FaultyRepository::new()?;
        repo.fail_load.set(true);
        let mut catalog = NoteCatalog::new(repo);
        let note = Note::new("새 메모", StickyColor::Mint, OffsetDateTime::now_utc());
        let id = catalog.create(&note)?;
        assert!(catalog.reload().is_err());
        assert!(catalog.is_load_failed());
        assert_eq!(catalog.note(id), Some(&note));
        catalog.repo.fail_load.set(false);
        catalog.reload()?;
        assert_eq!(catalog.all(), &[note]);
        assert_eq!(catalog.notes(), catalog.all());
        Ok(())
    }

    #[test]
    fn search_recovers_an_existing_note_after_initial_load_failure() -> anyhow::Result<()> {
        let repo = FaultyRepository::new()?;
        let note = repo.create(&Note::new(
            "회의록",
            StickyColor::Mint,
            OffsetDateTime::now_utc(),
        ))?;
        repo.fail_load.set(true);
        let mut catalog = NoteCatalog::new(repo);
        assert!(catalog.is_load_failed());
        assert!(!catalog.seed_welcome()?);
        catalog.repo.fail_load.set(false);
        catalog.set_filter(|filter| filter.search = "회의록".into())?;
        assert!(!catalog.is_load_failed());
        assert_eq!(catalog.all().len(), 1);
        assert_eq!(catalog.notes(), std::slice::from_ref(&note));
        assert_eq!(catalog.note(note.id), Some(&note));

        catalog.repo.fail_load.set(true);
        assert!(catalog.reload().is_err());
        assert!(catalog.is_load_failed());
        assert_eq!(catalog.notes(), []);
        assert_eq!(catalog.note(note.id), Some(&note));
        catalog.repo.fail_load.set(false);
        catalog.reload()?;
        assert!(!catalog.is_load_failed());
        assert_eq!(catalog.notes(), &[note]);
        Ok(())
    }

    #[test]
    fn reload_recovers_all_notes_even_if_search_fails() -> anyhow::Result<()> {
        let repo = FaultyRepository::new()?;
        let note = repo.create(&Note::new(
            "회의",
            StickyColor::Mint,
            OffsetDateTime::now_utc(),
        ))?;
        repo.fail_load.set(true);
        let mut catalog = NoteCatalog::new(repo);
        assert!(
            catalog
                .set_filter(|filter| filter.search = "회의".into())
                .is_err()
        );
        catalog.repo.fail_load.set(false);
        catalog.repo.fail_search.set(true);
        assert!(catalog.reload().is_err());
        assert!(!catalog.is_load_failed());
        assert_eq!(catalog.note(note.id), Some(&note));
        assert_eq!(catalog.all().len(), 1);
        assert_eq!(catalog.notes(), []);
        catalog.repo.fail_search.set(false);
        catalog.reload()?;
        assert_eq!(catalog.notes(), &[note]);
        Ok(())
    }

    #[test]
    fn failed_edit_keeps_saved_body_and_retry_preserves_open_state() -> anyhow::Result<()> {
        let mut catalog = NoteCatalog::new(FaultyRepository::new()?);
        assert!(catalog.seed_welcome()?);
        let note = catalog.all()[0].clone();
        let bounds = WindowBounds {
            x: Some(-460.0),
            y: Some(60.0),
            ..WindowBounds::default()
        };
        let save = |catalog: &mut NoteCatalog<FaultyRepository>| {
            catalog.save_editor(note.id, Some("마지막 편집".into()), Some(bounds))
        };
        catalog.repo.fail_update.set(true);
        assert!(save(&mut catalog).is_err());
        assert_eq!(catalog.note(note.id), Some(&note));
        assert_eq!(catalog.repo.get(note.id)?.as_ref(), Some(&note));
        catalog.repo.fail_update.set(false);
        assert!(save(&mut catalog)?);
        assert!(!save(&mut catalog)?);
        let saved = catalog
            .repo
            .get(note.id)?
            .context("저장한 메모가 없습니다.")?;
        assert_eq!(catalog.note(note.id), Some(&saved));
        assert!(saved.is_open);
        assert_eq!(saved.body, "마지막 편집");
        assert_eq!(saved.bounds, bounds);
        catalog.soft_delete(note.id)?;
        let restored = catalog.restore(note.id)?;
        assert_eq!(restored.body, saved.body);
        Ok(())
    }

    #[test]
    fn restored_note_is_ordered_open_and_searchable_after_refresh() -> anyhow::Result<()> {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut repo = FaultyRepository::new()?;
        repo.update_time = Some(now);
        let mut catalog = NoteCatalog::new(repo);
        let older = Note::new("이전", StickyColor::Mint, now - time::Duration::SECOND);
        let newer = Note::new("최근", StickyColor::Mint, now + time::Duration::SECOND);
        catalog.create(&older)?;
        catalog.create(&newer)?;
        let note = Note::new("주간 회의록", StickyColor::Sky, now);
        let id = catalog.create(&note)?;
        catalog.soft_delete(id)?;
        catalog.set_filter(|filter| filter.search = "회의록".into())?;
        assert!(catalog.note(id).is_none());
        assert_eq!(catalog.notes(), []);

        let restored = catalog.restore(id)?;
        assert_eq!(restored.body, note.body);
        assert!(restored.is_open);
        assert_eq!(catalog.all(), &[newer, restored.clone(), older]);
        catalog.refresh()?;
        assert_eq!(catalog.notes(), std::slice::from_ref(&restored));
        catalog.reload()?;
        assert_eq!(catalog.note(id), Some(&restored));
        assert_eq!(catalog.notes(), &[restored]);
        Ok(())
    }

    #[test]
    fn restore_replaces_a_stale_catalog_entry_after_external_deletion() -> anyhow::Result<()> {
        let mut catalog = NoteCatalog::new(SqliteNoteRepository::open_in_memory()?);
        let now = OffsetDateTime::UNIX_EPOCH;
        let id = catalog.create(&Note::new("회의록", StickyColor::Mint, now))?;
        catalog.repo.soft_delete(id, now)?;
        let restored = catalog.restore(id)?;
        assert_eq!(catalog.all(), &[restored]);
        Ok(())
    }

    #[test]
    fn hub_filters_do_not_hide_editors_or_limit_restoration() -> anyhow::Result<()> {
        let mut catalog = NoteCatalog::new(SqliteNoteRepository::open_in_memory()?);
        assert!(catalog.seed_welcome()?);
        let open = catalog.all()[0].clone();
        let mut closed = Note::new("회의록 정리", StickyColor::Mint, OffsetDateTime::now_utc());
        closed.is_open = false;
        catalog.create(&closed)?;
        catalog.set_filter(|filter| filter.color = Some(StickyColor::Mint.into()))?;
        for query in ["회의", "회의록"] {
            catalog.set_filter(|filter| filter.search = query.into())?;
            assert_eq!(catalog.notes(), std::slice::from_ref(&closed));
            assert_eq!(catalog.all().len(), 2);
            assert_eq!(catalog.note(open.id), Some(&open));
            assert_eq!(catalog.all().iter().find(|note| note.is_open), Some(&open));
        }
        Ok(())
    }

    #[test]
    fn welcome_is_not_recreated_after_soft_delete() -> anyhow::Result<()> {
        let mut catalog = NoteCatalog::new(SqliteNoteRepository::open_in_memory()?);
        assert!(catalog.seed_welcome()?);
        let note = &catalog.all()[0];
        let id = note.id;
        assert!(note.is_open);
        assert!(note.body.contains(&LocalShortcut::NewNote.label()));
        assert_eq!(note.body.lines().next(), Some("# Sticky Memo"));
        assert!(!note.body.contains("미리보기"));
        assert!(note.body.contains(&format!(
            "원문 전환 ({})",
            LocalShortcut::TogglePreview.label()
        )));
        assert!(note.body.contains(&format!(
            "상단 고정 ({})으로 화면 위에 유지",
            LocalShortcut::ToggleAlwaysOnTop.label()
        )));
        assert!(note.body.contains("자동 저장 켜짐"));
        let stats = note.checklist_stats();
        assert_eq!(stats.total, 4);
        assert_eq!(stats.completed, 1);
        assert!(!catalog.seed_welcome()?);
        catalog.soft_delete(id)?;
        assert!(!catalog.seed_welcome()?);
        assert_eq!(
            catalog.repo.list(&NoteFilter::default())?,
            Vec::<Note>::new()
        );
        Ok(())
    }
}
