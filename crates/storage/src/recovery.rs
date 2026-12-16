//! 저장하지 못한 메모 변경을 데이터 디렉터리에 기록하고 다음 실행 시 복구합니다.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use sticky_memo_domain::{Note, NoteColor, NoteId, NotePatch, WindowBounds};

use crate::{NoteRepository, StorageError};

const FILE_NAME: &str = "unsaved-recovery.json";
const VERSION: u32 = 1;

/// [`save_unsaved_recovery`]로 보존할 메모 한 건의 미저장 변경을 나타냅니다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnsavedNoteRecovery {
    /// [`NoteRepository::get`]으로 원본을 조회할 메모 ID를 지정합니다.
    pub note_id: NoteId,
    /// 외부 변경을 감지하기 위해 저장 시도 전 데이터베이스의 본문을 기록합니다.
    pub base_body: Option<String>,
    /// 저장하지 못한 최신 본문을 기록하며 본문 변경이 없으면 `None`을 사용합니다.
    pub body: Option<String>,
    /// 저장하지 못한 최신 창 위치와 크기를 기록하며 변경이 없으면 `None`을 사용합니다.
    pub bounds: Option<WindowBounds>,
}

/// [`apply_unsaved_recovery`]가 처리한 항목 수와 파일 격리 여부를 보고합니다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecoveryReport {
    /// 기존 활성 메모에 적용한 항목 수를 기록합니다.
    pub applied: usize,
    /// 원본의 외부 변경, 삭제 또는 누락으로 별도 메모에 보존한 항목 수를 기록합니다.
    pub preserved_as_copies: usize,
    /// 이미 저장했거나 보존할 본문이 없어 건너뛴 항목 수를 기록합니다.
    pub skipped: usize,
    /// 손상되었거나 지원하지 않는 버전의 복구 파일을 격리했는지 표시합니다.
    pub quarantined_corrupt_file: bool,
}

#[derive(Serialize, Deserialize)]
struct RecoveryFile {
    version: u32,
    entries: Vec<RecoveryRecord>,
}

#[derive(Serialize, Deserialize)]
struct RecoveryRecord {
    #[serde(flatten)]
    entry: UnsavedNoteRecovery,
    #[serde(default = "NoteId::new")]
    copy_id: NoteId,
}

impl RecoveryRecord {
    fn merge(&mut self, incoming: &UnsavedNoteRecovery) {
        if incoming.body.is_some() {
            if incoming.body != self.entry.body {
                self.copy_id = NoteId::new();
                self.entry.body.clone_from(&incoming.body);
            }
            self.entry.base_body.clone_from(&incoming.base_body);
        }
        if incoming.bounds.is_some() {
            self.entry.bounds = incoming.bounds;
        }
    }
}

enum RecoveryState {
    Missing,
    Quarantined,
    Ready(RecoveryFile),
}

/// [`crate::AppDataPaths::data_dir`] 아래 `unsaved-recovery.json`에 미저장 변경을 필드별로 병합합니다.
///
/// 같은 [`NoteId`]에 본문을 지정하면 빈 문자열을 포함해 새 본문과 기준 본문을 함께 반영합니다.
/// 창 위치와 크기는 본문과 독립적으로 병합하고 [`WindowBounds::sanitized`]로 보정합니다.
/// 지정하지 않은 변경은 보존하며, 재시도에 사용할 복구본 ID는 본문이 바뀔 때만 새로 발급합니다.
/// 입력이 비어 있으면 파일을 그대로 유지하고, 손상되었거나 지원하지 않는 파일은 먼저 격리합니다.
///
/// # Examples
///
/// ```rust
/// use sticky_memo_domain::NoteId;
/// use sticky_memo_storage::{StorageError, UnsavedNoteRecovery, save_unsaved_recovery};
///
/// let id = NoteId::new();
/// let dir = std::env::temp_dir().join(format!("sticky-memo-{id}"));
/// # struct Cleanup<'a>(&'a std::path::Path);
/// # impl Drop for Cleanup<'_> {
/// #     fn drop(&mut self) {
/// #         let _ = std::fs::remove_dir_all(self.0);
/// #     }
/// # }
/// # let _cleanup = Cleanup(&dir);
/// let entry = UnsavedNoteRecovery {
///     note_id: id,
///     base_body: Some("장보기".into()),
///     body: Some("장보기\n- 우유".into()),
///     bounds: None,
/// };
/// save_unsaved_recovery(&dir, &[entry])?;
/// assert!(dir.join("unsaved-recovery.json").is_file());
/// # Ok::<(), StorageError>(())
/// ```
///
/// # Errors
///
/// 기존 파일 읽기·격리, 디렉터리 생성, 병합한 항목과 복구본 ID의 JSON 직렬화,
/// 임시 파일 쓰기·동기화 또는 원자적 교체에 실패하면 [`StorageError::Io`]를 반환합니다.
pub fn save_unsaved_recovery(
    data_dir: &Path,
    entries: &[UnsavedNoteRecovery],
) -> Result<(), StorageError> {
    if entries.is_empty() {
        return Ok(());
    }

    let mut file = match read_recovery(data_dir)? {
        RecoveryState::Ready(file) => file,
        RecoveryState::Missing | RecoveryState::Quarantined => RecoveryFile {
            version: VERSION,
            entries: Vec::new(),
        },
    };
    let mut positions: HashMap<_, _> = file
        .entries
        .iter()
        .enumerate()
        .map(|(index, record)| (record.entry.note_id, index))
        .collect();
    for incoming in entries {
        if let Some(&index) = positions.get(&incoming.note_id) {
            file.entries[index].merge(incoming);
        } else {
            positions.insert(incoming.note_id, file.entries.len());
            file.entries.push(RecoveryRecord {
                entry: incoming.clone(),
                copy_id: NoteId::new(),
            });
        }
    }
    for record in &mut file.entries {
        let entry = &mut record.entry;
        entry.bounds = entry.bounds.map(WindowBounds::sanitized);
    }
    write_recovery(data_dir, &file)?;
    Ok(())
}

/// [`save_unsaved_recovery`]로 기록한 변경을 적용하며 재시도 시 같은 ID의 복구본 생성을 건너뜁니다.
///
/// 활성 메모가 기준 본문과 일치하면 미저장 본문을 적용합니다. 본문 변경이 없거나 이미
/// 반영된 경우에는 기준 본문과 무관하게 원본의 창 위치와 크기를 복구하고 닫힌 창을 엽니다.
/// 본문이 충돌하면 원본 색상으로 복구본을 생성합니다. 원본이 삭제되었거나 누락된 경우에는
/// 비어 있지 않은 본문만 기본 색상으로 복구합니다. 복구본 ID가 없는 이전 형식은 읽을 때
/// ID를 발급하며, 파일에 ID를 기록한 이후부터 재시도 시 중복 생성을 방지합니다.
/// 모든 항목을 처리하면 복구 파일을 삭제합니다.
/// 복구 파일이 없으면 빈 [`RecoveryReport`]를, 손상되었거나 버전을 지원하지 않으면
/// 파일을 격리한 뒤 [`RecoveryReport::quarantined_corrupt_file`]을 설정해 반환합니다.
///
/// # Examples
///
/// ```rust
/// use time::OffsetDateTime;
///
/// use sticky_memo_domain::{Note, StickyColor};
/// use sticky_memo_storage::{
///     NoteRepository, SqliteNoteRepository, StorageError, UnsavedNoteRecovery,
///     apply_unsaved_recovery, save_unsaved_recovery,
/// };
///
/// let repo = SqliteNoteRepository::open_in_memory()?;
/// let now = OffsetDateTime::UNIX_EPOCH;
/// let note = repo.create(&Note::new("초안", StickyColor::Mint, now))?;
/// let dir = std::env::temp_dir().join(format!("sticky-memo-{}", note.id));
/// # struct Cleanup<'a>(&'a std::path::Path);
/// # impl Drop for Cleanup<'_> {
/// #     fn drop(&mut self) {
/// #         let _ = std::fs::remove_dir_all(self.0);
/// #     }
/// # }
/// # let _cleanup = Cleanup(&dir);
/// save_unsaved_recovery(&dir, &[UnsavedNoteRecovery {
///     note_id: note.id,
///     base_body: Some(note.body),
///     body: Some("수정본".into()),
///     bounds: None,
/// }])?;
/// let report = apply_unsaved_recovery(&repo, &dir, now)?;
/// assert_eq!(report.applied, 1);
/// assert!(repo.get(note.id)?.is_some_and(|saved| saved.body == "수정본"));
/// # Ok::<(), StorageError>(())
/// ```
///
/// # Errors
///
/// [`NoteRepository::get`], [`NoteRepository::update`] 또는 [`NoteRepository::create`]가
/// 실패하면 저장소 오류를 반환합니다. 첫 항목에서 실패하면 파일을 그대로 두고, 이후 항목에서
/// 실패하면 해당 항목부터 남은 항목만 다시 기록합니다. 재기록도 실패하면 두 오류를
/// [`StorageError::RecoveryPersistFailed`]에 보존합니다. 파일 읽기·격리·삭제에 실패하면
/// [`StorageError::Io`]를 반환합니다.
pub fn apply_unsaved_recovery(
    repo: &impl NoteRepository,
    data_dir: &Path,
    now: OffsetDateTime,
) -> Result<RecoveryReport, StorageError> {
    match read_recovery(data_dir)? {
        RecoveryState::Missing => Ok(RecoveryReport::default()),
        RecoveryState::Quarantined => Ok(RecoveryReport {
            quarantined_corrupt_file: true,
            ..RecoveryReport::default()
        }),
        RecoveryState::Ready(file) => apply_file(repo, data_dir, now, file),
    }
}

fn apply_file(
    repo: &impl NoteRepository,
    data_dir: &Path,
    now: OffsetDateTime,
    mut file: RecoveryFile,
) -> Result<RecoveryReport, StorageError> {
    let mut report = RecoveryReport::default();
    for (index, record) in file.entries.iter().enumerate() {
        if let Err(err) = apply_entry(repo, record, now, &mut report) {
            if index == 0 {
                return Err(err);
            }
            file.entries.drain(..index);
            if let Err(persist) = write_recovery(data_dir, &file) {
                return Err(StorageError::RecoveryPersistFailed {
                    apply: Box::new(err),
                    persist,
                });
            }
            return Err(err);
        }
    }
    if let Err(err) = fs::remove_file(data_dir.join(FILE_NAME))
        && err.kind() != io::ErrorKind::NotFound
    {
        return Err(err.into());
    }
    Ok(report)
}

fn apply_entry(
    repo: &impl NoteRepository,
    record: &RecoveryRecord,
    now: OffsetDateTime,
    report: &mut RecoveryReport,
) -> Result<(), StorageError> {
    let entry = &record.entry;
    let active = repo.get(entry.note_id)?.filter(Note::can_edit);
    if let Some(note) = &active {
        let body_update = entry.body.as_ref().filter(|body| **body != note.body);
        let bounds_update = entry
            .bounds
            .map(WindowBounds::sanitized)
            .filter(|bounds| *bounds != note.bounds.sanitized());
        if body_update.is_none() && bounds_update.is_none() && note.is_open {
            report.skipped += 1;
            return Ok(());
        }
        if body_update.is_none() || entry.base_body.as_ref() == Some(&note.body) {
            let patch = NotePatch {
                body: body_update.cloned(),
                bounds: bounds_update,
                is_open: Some(true),
                ..NotePatch::default()
            };
            repo.update(note.id, &patch, now)?;
            report.applied += 1;
            return Ok(());
        }
    }

    let Some(body) = entry
        .body
        .as_deref()
        .filter(|body| active.is_some() || !body.is_empty())
    else {
        report.skipped += 1;
        return Ok(());
    };
    if repo.get(record.copy_id)?.is_some() {
        report.skipped += 1;
        return Ok(());
    }
    let color = active.map_or_else(NoteColor::default, |note| note.color);
    let mut copy = Note::with_id(record.copy_id, body, color, now);
    if let Some(bounds) = entry.bounds {
        copy.bounds = bounds.sanitized();
    }
    repo.create(&copy)?;
    report.preserved_as_copies += 1;
    Ok(())
}

fn read_recovery(data_dir: &Path) -> io::Result<RecoveryState> {
    let path = data_dir.join(FILE_NAME);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(RecoveryState::Missing),
        Err(err) => return Err(err),
    };
    if let Ok(file) = serde_json::from_slice::<RecoveryFile>(&bytes)
        && file.version == VERSION
    {
        return Ok(RecoveryState::Ready(file));
    }

    let timestamp = OffsetDateTime::now_utc().unix_timestamp_nanos();
    let stem = format!("unsaved-recovery.corrupt.{timestamp}");
    let mut destination = data_dir.join(format!("{stem}.json"));
    let mut suffix = 0_u64;
    while destination.try_exists()? {
        suffix += 1;
        destination = data_dir.join(format!("{stem}.{suffix}.json"));
    }
    fs::rename(path, destination)?;
    Ok(RecoveryState::Quarantined)
}

fn write_recovery(data_dir: &Path, recovery: &RecoveryFile) -> io::Result<()> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(data_dir)?;
    let bytes = serde_json::to_vec(recovery)?;
    let pid = std::process::id();
    loop {
        let counter = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let tmp = data_dir.join(format!("unsaved-recovery.{pid}.{counter}.tmp"));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        };
        let result = file.write_all(&bytes).and_then(|()| file.sync_all());
        drop(file);
        let result = result.and_then(|()| fs::rename(&tmp, data_dir.join(FILE_NAME)));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        return result;
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use sticky_memo_domain::{NoteFilter, StickyColor};

    use super::*;
    use crate::{SqliteNoteRepository, test_temp_dir::TestTempDir};

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn change(note_id: NoteId, body: &str) -> UnsavedNoteRecovery {
        UnsavedNoteRecovery {
            note_id,
            base_body: Some("원본".into()),
            body: Some(body.into()),
            bounds: None,
        }
    }

    fn records(dir: &TestTempDir) -> Vec<RecoveryRecord> {
        let bytes = fs::read(dir.path().join(FILE_NAME)).unwrap();
        let file: RecoveryFile = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(file.version, 1);
        file.entries
    }

    fn pending(dir: &TestTempDir) -> Vec<UnsavedNoteRecovery> {
        records(dir)
            .into_iter()
            .map(|record| record.entry)
            .collect()
    }

    #[test]
    fn applies_once_and_reopens_the_note() {
        let dir = TestTempDir::new();
        let data_dir = dir.path().join("data");
        save_unsaved_recovery(&data_dir, &[]).unwrap();
        assert!(!data_dir.try_exists().unwrap());

        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let mut note = Note::new("원본", StickyColor::Sky, NOW);
        note.is_open = false;
        repo.create(&note).unwrap();
        let bounds = WindowBounds {
            x: Some(50.0),
            width: f32::NAN,
            ..note.bounds
        };
        let entry = UnsavedNoteRecovery {
            bounds: Some(bounds),
            ..change(note.id, "수정본")
        };
        save_unsaved_recovery(&data_dir, &[entry]).unwrap();
        let report = apply_unsaved_recovery(&repo, &data_dir, NOW).unwrap();
        assert_eq!(
            report,
            RecoveryReport {
                applied: 1,
                ..RecoveryReport::default()
            }
        );
        let saved = repo.get(note.id).unwrap().unwrap();
        assert!(saved.is_open);
        assert_eq!(saved.body, "수정본");
        assert_eq!(saved.bounds, bounds.sanitized());
        assert!(!data_dir.join(FILE_NAME).try_exists().unwrap());
        assert_eq!(
            apply_unsaved_recovery(&repo, &data_dir, NOW).unwrap(),
            RecoveryReport::default()
        );
    }

    #[test]
    fn merge_preserves_other_notes_and_updates_body_and_bounds_independently() {
        let dir = TestTempDir::new();
        let first = change(NoteId::new(), "그대로");
        let mut second = change(NoteId::new(), "수정본");
        let third = change(NoteId::new(), "추가");
        save_unsaved_recovery(dir.path(), &[first.clone(), second.clone()]).unwrap();

        let bounds_only = UnsavedNoteRecovery {
            note_id: second.note_id,
            base_body: None,
            body: None,
            bounds: Some(WindowBounds::default()),
        };
        second.bounds = bounds_only.bounds;
        save_unsaved_recovery(dir.path(), &[bounds_only, third.clone()]).unwrap();
        assert_eq!(
            pending(&dir),
            [first.clone(), second.clone(), third.clone()]
        );

        let cleared = UnsavedNoteRecovery {
            base_body: None,
            ..change(second.note_id, "")
        };
        save_unsaved_recovery(dir.path(), &[cleared]).unwrap();
        save_unsaved_recovery(dir.path(), &[]).unwrap();
        second.base_body = None;
        second.body = Some(String::new());
        assert_eq!(pending(&dir), [first, second, third]);
    }

    #[test]
    fn merge_in_one_save_keeps_the_latest_bounds_and_body() {
        let dir = TestTempDir::new();
        let mut entry = change(NoteId::new(), "본문");
        let mut moved = UnsavedNoteRecovery {
            bounds: Some(WindowBounds::default()),
            base_body: None,
            body: None,
            note_id: entry.note_id,
        };
        save_unsaved_recovery(dir.path(), std::slice::from_ref(&moved)).unwrap();
        let previous_id = records(&dir)[0].copy_id;
        moved.bounds = Some(WindowBounds {
            x: Some(75.0),
            ..WindowBounds::default()
        });
        let latest_bounds = moved.bounds;
        save_unsaved_recovery(dir.path(), &[entry.clone(), moved]).unwrap();
        entry.bounds = latest_bounds;
        assert_eq!(pending(&dir), [entry]);
        assert_ne!(records(&dir)[0].copy_id, previous_id);
    }

    #[test]
    fn copy_id_changes_only_for_a_new_body() {
        let dir = TestTempDir::new();
        let mut entry = change(NoteId::new(), "수정본");
        save_unsaved_recovery(dir.path(), std::slice::from_ref(&entry)).unwrap();
        let copy_id = records(&dir)[0].copy_id;
        assert_ne!(copy_id, entry.note_id);

        let bounds_only = UnsavedNoteRecovery {
            note_id: entry.note_id,
            base_body: None,
            body: None,
            bounds: Some(WindowBounds::default()),
        };
        save_unsaved_recovery(dir.path(), &[bounds_only]).unwrap();
        assert_eq!(records(&dir)[0].copy_id, copy_id);

        entry.base_body = Some("다른 기준".into());
        save_unsaved_recovery(dir.path(), std::slice::from_ref(&entry)).unwrap();
        let same = records(&dir);
        assert_eq!(same[0].copy_id, copy_id);
        assert_eq!(same[0].entry.base_body, entry.base_body);

        entry.body = Some("새 본문".into());
        save_unsaved_recovery(dir.path(), &[entry]).unwrap();
        assert_ne!(records(&dir)[0].copy_id, copy_id);
    }

    #[test]
    fn save_sanitizes_nonfinite_coordinates_and_sizes_and_enforces_minimums() {
        let dir = TestTempDir::new();
        let mut entry = change(NoteId::new(), "본문");
        for bounds in [
            WindowBounds {
                x: Some(f32::NAN),
                y: Some(f32::NEG_INFINITY),
                width: 1.0,
                height: -1.0,
            },
            WindowBounds {
                width: f32::INFINITY,
                height: f32::NAN,
                ..WindowBounds::default()
            },
        ] {
            entry.bounds = Some(bounds);
            save_unsaved_recovery(dir.path(), std::slice::from_ref(&entry)).unwrap();
            let saved = pending(&dir)[0].bounds.unwrap();
            assert_eq!((saved.x, saved.y), (None, None));
            assert_eq!(saved, bounds.sanitized());
        }
    }

    #[test]
    fn bounds_only_changes_preserve_body_and_skip_equivalent_sizes() {
        let dir = TestTempDir::new();
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("외부 수정", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
        let bounds = WindowBounds {
            width: -1.0,
            ..note.bounds
        };
        let mut entry = UnsavedNoteRecovery {
            note_id: note.id,
            base_body: None,
            body: None,
            bounds: Some(bounds),
        };
        save_unsaved_recovery(dir.path(), std::slice::from_ref(&entry)).unwrap();
        assert_eq!(
            apply_unsaved_recovery(&repo, dir.path(), NOW)
                .unwrap()
                .applied,
            1
        );
        let saved = repo.get(note.id).unwrap().unwrap();
        assert_eq!(saved.body, note.body);
        assert_eq!(saved.bounds, bounds.sanitized());

        entry.body = Some(note.body);
        save_unsaved_recovery(dir.path(), &[entry]).unwrap();
        assert_eq!(
            apply_unsaved_recovery(&repo, dir.path(), NOW)
                .unwrap()
                .skipped,
            1
        );
        assert_eq!(repo.list(&NoteFilter::default()).unwrap(), [saved]);
    }

    #[test]
    fn matching_body_with_stale_base_updates_only_the_original_bounds() {
        let dir = TestTempDir::new();
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let mut note = Note::new("반영된 본문", StickyColor::Sky, NOW);
        repo.create(&note).unwrap();
        note.bounds.x = Some(90.0);
        let entry = UnsavedNoteRecovery {
            bounds: Some(note.bounds),
            ..change(note.id, &note.body)
        };
        save_unsaved_recovery(dir.path(), &[entry]).unwrap();
        let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
        assert_eq!(report.applied, 1);
        assert_eq!(report.preserved_as_copies, 0);
        assert_eq!(repo.list(&NoteFilter::default()).unwrap(), [note]);
    }

    #[test]
    fn reopens_closed_note_even_when_body_and_bounds_match() {
        let dir = TestTempDir::new();
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let mut note = Note::new("저장된 본문", StickyColor::Mint, NOW);
        note.is_open = false;
        repo.create(&note).unwrap();
        let entry = UnsavedNoteRecovery {
            bounds: Some(note.bounds),
            ..change(note.id, &note.body)
        };
        save_unsaved_recovery(dir.path(), &[entry]).unwrap();
        let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
        assert_eq!(report.applied, 1);
        assert_eq!(report.skipped, 0);
        note.is_open = true;
        assert_eq!(repo.list(&NoteFilter::default()).unwrap(), [note]);
    }

    #[test]
    fn conflict_preserves_original_and_copies_body_color_and_bounds() {
        let dir = TestTempDir::new();
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("외부 수정", StickyColor::Rose, NOW);
        repo.create(&note).unwrap();
        let bounds = WindowBounds {
            height: 0.0,
            y: Some(-10.0),
            ..note.bounds
        };
        let entry = UnsavedNoteRecovery {
            bounds: Some(bounds),
            ..change(note.id, "미저장")
        };
        save_unsaved_recovery(dir.path(), &[entry]).unwrap();
        let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
        assert_eq!(report.preserved_as_copies, 1);
        assert_eq!(repo.get(note.id).unwrap().as_ref(), Some(&note));
        let notes = repo.list(&NoteFilter::default()).unwrap();
        assert_eq!(notes.len(), 2);
        let copy = notes.iter().find(|n| n.id != note.id).unwrap();
        assert_eq!(copy.body, "미저장");
        assert_eq!(copy.color, note.color);
        assert_eq!(copy.bounds, bounds.sanitized());
    }

    #[test]
    fn deleted_and_missing_notes_only_recover_nonempty_bodies() {
        let dir = TestTempDir::new();
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("원본", StickyColor::Mint, NOW);
        repo.create(&note).unwrap();
        repo.soft_delete(note.id, NOW).unwrap();
        let deleted = repo.get(note.id).unwrap();
        let missing = NoteId::new();
        let entries = [
            change(note.id, "휴지통 복구"),
            change(missing, "누락 복구"),
            change(NoteId::new(), ""),
            UnsavedNoteRecovery {
                note_id: NoteId::new(),
                base_body: None,
                body: None,
                bounds: Some(WindowBounds::default()),
            },
        ];
        save_unsaved_recovery(dir.path(), &entries).unwrap();
        let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
        assert_eq!(report.preserved_as_copies, 2);
        assert_eq!(report.skipped, 2);
        assert_eq!(repo.get(note.id).unwrap(), deleted);
        assert_eq!(repo.get(missing).unwrap(), None);
        let copies = repo.list(&NoteFilter::default()).unwrap();
        assert_eq!(copies.len(), 2);
        assert!(copies.iter().all(|n| n.color == StickyColor::default()));
        for body in ["휴지통 복구", "누락 복구"] {
            assert!(copies.iter().any(|n| n.body == body));
        }
    }

    #[test]
    fn apply_and_save_quarantine_invalid_files_without_losing_bytes() {
        let dir = TestTempDir::new();
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let path = dir.path().join(FILE_NAME);
        let invalid = ["{", r#"{"version":99,"entries":[]}"#];
        for content in invalid {
            fs::write(&path, content).unwrap();
            let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
            assert!(report.quarantined_corrupt_file);
            assert!(!path.try_exists().unwrap());
        }
        fs::write(&path, "broken").unwrap();
        let entry = change(NoteId::new(), "새 변경");
        save_unsaved_recovery(dir.path(), std::slice::from_ref(&entry)).unwrap();
        assert_eq!(pending(&dir), [entry]);

        let quarantined: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|item| item.unwrap())
            .filter(|item| {
                item.file_name()
                    .to_string_lossy()
                    .starts_with("unsaved-recovery.corrupt.")
            })
            .map(|item| fs::read_to_string(item.path()).unwrap())
            .collect();
        assert_eq!(quarantined.len(), 3);
        for content in invalid.into_iter().chain(["broken"]) {
            assert!(quarantined.iter().any(|value| value == content));
        }
    }

    fn failing_update_repo(dir: &TestTempDir) -> (SqliteNoteRepository, Connection, Note) {
        let db = dir.path().join("notes.sqlite");
        let repo = SqliteNoteRepository::open(&db).unwrap();
        let note = Note::new("원본", StickyColor::Sky, NOW);
        repo.create(&note).unwrap();
        let conn = Connection::open(db).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER fail_update BEFORE UPDATE ON notes
             BEGIN SELECT RAISE(ABORT, 'write failed'); END;",
        )
        .unwrap();
        (repo, conn, note)
    }

    fn apply_with_blocked_path(repo: &SqliteNoteRepository, dir: &TestTempDir) -> StorageError {
        let RecoveryState::Ready(file) = read_recovery(dir.path()).unwrap() else {
            panic!("복구 파일이 필요합니다");
        };
        // 파일을 읽은 뒤 같은 경로에 디렉터리를 만들어 권한 설정 없이 교체·삭제 실패를 재현합니다.
        let path = dir.path().join(FILE_NAME);
        let backup = dir.path().join("backup.json");
        fs::rename(&path, &backup).unwrap();
        fs::create_dir(&path).unwrap();
        let err = apply_file(repo, dir.path(), NOW, file).unwrap_err();
        fs::remove_dir(&path).unwrap();
        fs::rename(backup, path).unwrap();
        err
    }

    #[test]
    fn first_failure_preserves_legacy_file_byte_for_byte() {
        let dir = TestTempDir::new();
        let (repo, conn, note) = failing_update_repo(&dir);
        let path = dir.path().join(FILE_NAME);
        let legacy = serde_json::json!({
            "version": 1,
            "entries": [change(note.id, "재시도")],
        });
        let bytes = serde_json::to_vec_pretty(&legacy).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(
            apply_unsaved_recovery(&repo, dir.path(), NOW),
            Err(StorageError::Sqlite(_))
        ));
        assert_eq!(fs::read(&path).unwrap(), bytes);

        conn.execute_batch("DROP TRIGGER fail_update").unwrap();
        let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
        assert_eq!(report.applied, 1);
        assert_eq!(repo.get(note.id).unwrap().unwrap().body, "재시도");
    }

    #[test]
    fn failed_update_keeps_only_unfinished_entries_for_retry() {
        let dir = TestTempDir::new();
        let (repo, conn, note) = failing_update_repo(&dir);
        let entries = [
            change(NoteId::new(), "먼저 복구"),
            change(note.id, "재시도"),
            change(NoteId::new(), "나중에 복구"),
        ];
        save_unsaved_recovery(dir.path(), &entries).unwrap();
        assert!(matches!(
            apply_unsaved_recovery(&repo, dir.path(), NOW),
            Err(StorageError::Sqlite(_))
        ));
        assert_eq!(pending(&dir), entries[1..]);
        assert_eq!(repo.get(note.id).unwrap().as_ref(), Some(&note));
        assert_eq!(repo.list(&NoteFilter::default()).unwrap().len(), 2);

        conn.execute_batch("DROP TRIGGER fail_update").unwrap();
        let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
        assert_eq!(report.applied, 1);
        assert_eq!(report.preserved_as_copies, 1);
        assert_eq!(repo.get(note.id).unwrap().unwrap().body, "재시도");
        assert_eq!(repo.list(&NoteFilter::default()).unwrap().len(), 3);
        assert!(!dir.path().join(FILE_NAME).try_exists().unwrap());
    }

    #[test]
    fn failed_rewrite_preserves_both_errors_and_retry_skips_existing_copy() {
        let dir = TestTempDir::new();
        let (repo, conn, note) = failing_update_repo(&dir);
        let entries = [
            change(NoteId::new(), "먼저 복구"),
            change(note.id, "재시도"),
        ];
        save_unsaved_recovery(dir.path(), &entries).unwrap();
        let copy_id = records(&dir)[0].copy_id;

        let err = apply_with_blocked_path(&repo, &dir);
        let StorageError::RecoveryPersistFailed { apply, persist } = err else {
            panic!("두 오류를 모두 보존해야 합니다: {err}");
        };
        assert!(matches!(*apply, StorageError::Sqlite(_)));
        assert!(persist.raw_os_error().is_some());
        assert_eq!(repo.get(copy_id).unwrap().unwrap().body, "먼저 복구");

        conn.execute_batch("DROP TRIGGER fail_update").unwrap();
        let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
        assert_eq!(report.skipped, 1);
        assert_eq!(report.applied, 1);
        assert_eq!(report.preserved_as_copies, 0);
        assert_eq!(repo.get(note.id).unwrap().unwrap().body, "재시도");
        assert_eq!(repo.list(&NoteFilter::default()).unwrap().len(), 2);
    }

    #[test]
    fn failed_file_removal_does_not_duplicate_conflict_copy_on_retry() {
        let dir = TestTempDir::new();
        let repo = SqliteNoteRepository::open_in_memory().unwrap();
        let note = Note::new("외부 수정", StickyColor::Rose, NOW);
        repo.create(&note).unwrap();
        save_unsaved_recovery(dir.path(), &[change(note.id, "미저장")]).unwrap();
        let copy_id = records(&dir)[0].copy_id;
        assert!(matches!(
            apply_with_blocked_path(&repo, &dir),
            StorageError::Io(_)
        ));
        assert_eq!(repo.get(copy_id).unwrap().unwrap().body, "미저장");

        let report = apply_unsaved_recovery(&repo, dir.path(), NOW).unwrap();
        assert_eq!(report.skipped, 1);
        assert_eq!(report.preserved_as_copies, 0);
        assert_eq!(repo.list(&NoteFilter::default()).unwrap().len(), 2);
        assert!(!dir.path().join(FILE_NAME).try_exists().unwrap());
    }

    #[test]
    fn failed_rename_removes_the_temporary_file() {
        let dir = TestTempDir::new();
        let target = dir.path().join(FILE_NAME);
        fs::create_dir(&target).unwrap();
        let file = RecoveryFile {
            version: VERSION,
            entries: Vec::new(),
        };
        assert!(write_recovery(dir.path(), &file).is_err());
        assert!(target.is_dir());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
