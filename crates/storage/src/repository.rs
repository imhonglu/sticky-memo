//! 메모와 사용자 지정 색상 프리셋, 앱 설정에 관한 저장소 계약을 정의합니다.

use time::OffsetDateTime;

use sticky_memo_domain::{
    AppSettings, ColorPresetId, CustomColorPreset, Note, NoteFilter, NoteId, NotePatch,
};

use crate::error::StorageError;

/// [`Note`]의 조회, 저장, 삭제 및 복원 작업을 정의합니다.
///
/// [`Self::soft_delete`]로 휴지통에 옮긴 메모는 [`Self::restore`]로 복원할 수 있습니다.
/// [`Self::purge`]로 영구 삭제하면 [`Self::get`]에서도 조회할 수 없습니다.
///
/// # Examples
///
/// ```rust
/// use time::OffsetDateTime;
///
/// use sticky_memo_domain::{Note, NoteFilter, StickyColor};
/// use sticky_memo_storage::{NoteRepository, SqliteNoteRepository, StorageError};
///
/// let repo = SqliteNoteRepository::open_in_memory()?;
/// let now = OffsetDateTime::UNIX_EPOCH;
/// let note = repo.create(&Note::new("장보기", StickyColor::Mint, now))?;
///
/// repo.soft_delete(note.id, now)?;
/// assert!(repo.list(&NoteFilter::default())?.is_empty());
/// assert!(repo.get(note.id)?.is_some_and(|saved| saved.is_deleted()));
/// assert!(matches!(
///     repo.soft_delete(note.id, now),
///     Err(StorageError::InvalidNoteState(id)) if id == note.id
/// ));
///
/// let restored = repo.restore(note.id, now)?;
/// assert!(restored.is_open && !restored.is_deleted());
/// assert_eq!(repo.list(&NoteFilter::default())?, [restored]);
/// # Ok::<(), StorageError>(())
/// ```
pub trait NoteRepository {
    /// [`NoteFilter`]에 맞는 메모를 최근 수정 순으로 반환하고, 수정 시각이 같으면 ID 내림차순으로 정렬합니다.
    ///
    /// 기본 필터는 휴지통을 제외하고, [`NoteFilter::include_deleted`]를 켜면 휴지통도 포함합니다.
    /// 검색어의 앞뒤 공백을 제거한 뒤 Rust의 [`str::to_lowercase()`]로 검색어와 본문을 소문자로 변환합니다.
    /// 변환한 검색어가 본문의 부분 문자열인지 확인하며, 검색어가 비어 있으면 본문을 제한하지 않습니다.
    ///
    /// # Errors
    ///
    /// 조회에 실패하면 [`StorageError::Sqlite`], 저장된 ID나 색상이 잘못되면 [`StorageError::Domain`],
    /// 시각을 해석할 수 없으면 [`StorageError::InvalidTimestamp`]를 반환합니다.
    fn list(&self, filter: &NoteFilter) -> Result<Vec<Note>, StorageError>;

    /// 휴지통을 포함해 [`NoteId`]로 메모를 조회하고 일치하는 메모가 없으면 `Ok(None)`을 반환합니다.
    ///
    /// # Errors
    ///
    /// 조회에 실패하면 [`StorageError::Sqlite`], 저장된 ID나 색상이 잘못되면 [`StorageError::Domain`],
    /// 시각을 해석할 수 없으면 [`StorageError::InvalidTimestamp`]를 반환합니다.
    fn get(&self, id: NoteId) -> Result<Option<Note>, StorageError>;

    /// 새 메모의 창 위치와 크기를 [`WindowBounds::sanitized`](sticky_memo_domain::WindowBounds::sanitized)로
    /// 보정한 뒤 저장하고 그 결과를 반환합니다.
    ///
    /// # Errors
    ///
    /// 시각을 변환할 수 없으면 [`StorageError::InvalidTimestamp`]를 반환합니다.
    /// ID가 중복되거나 데이터베이스에 쓰지 못하면 [`StorageError::Sqlite`]를 반환합니다.
    fn create(&self, note: &Note) -> Result<Note, StorageError>;

    /// [`NotePatch`]에 지정한 필드만 변경하고 수정 시각을 `now`로 갱신한 메모를 반환합니다.
    ///
    /// `patch.bounds`가 `Some(...)`일 때만 [`WindowBounds::sanitized`](sticky_memo_domain::WindowBounds::sanitized)로
    /// 창 위치와 크기를 보정합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없으면 [`StorageError::NoteNotFound`], 휴지통에 있으면 [`StorageError::InvalidNoteState`]를 반환합니다.
    /// 저장된 ID나 색상이 잘못되면 [`StorageError::Domain`], 시각 변환에 실패하면
    /// [`StorageError::InvalidTimestamp`], 쓰기나 조회에 실패하면 [`StorageError::Sqlite`]를 반환합니다.
    fn update(
        &self,
        id: NoteId,
        patch: &NotePatch,
        now: OffsetDateTime,
    ) -> Result<Note, StorageError>;

    /// 메모를 닫고 휴지통으로 이동하며 삭제 시각과 수정 시각을 `now`로 기록합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없으면 [`StorageError::NoteNotFound`], 이미 휴지통에 있으면 [`StorageError::InvalidNoteState`]를 반환합니다.
    /// 시각을 변환할 수 없으면 [`StorageError::InvalidTimestamp`], 삭제 상태를 저장하지 못하면
    /// [`StorageError::Sqlite`]를 반환합니다.
    fn soft_delete(&self, id: NoteId, now: OffsetDateTime) -> Result<(), StorageError>;

    /// 휴지통에서 메모를 복원하고 수정 시각을 `now`로 갱신한 뒤 열린 상태로 반환합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없으면 [`StorageError::NoteNotFound`], 휴지통에 없으면 [`StorageError::InvalidNoteState`]를 반환합니다.
    /// 저장된 ID나 색상이 잘못되면 [`StorageError::Domain`], 시각 변환에 실패하면
    /// [`StorageError::InvalidTimestamp`], 복원이나 조회에 실패하면 [`StorageError::Sqlite`]를 반환합니다.
    fn restore(&self, id: NoteId, now: OffsetDateTime) -> Result<Note, StorageError>;

    /// 휴지통 포함 여부와 관계없이 메모를 영구 삭제합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없으면 [`StorageError::NoteNotFound`], 삭제에 실패하면 [`StorageError::Sqlite`]를 반환합니다.
    fn purge(&self, id: NoteId) -> Result<(), StorageError>;
}

/// 모든 메모에서 공유하는 사용자 지정 색상 프리셋의 조회, 저장, 삭제를 정의합니다.
pub trait ColorPresetRepository {
    /// 프리셋을 표시 순서, 생성 시각, ID 순으로 각각 오름차순 정렬해 반환합니다.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use sticky_memo_storage::{ColorPresetRepository, SqliteNoteRepository, StorageError};
    ///
    /// let repo = SqliteNoteRepository::open_in_memory()?;
    /// assert!(repo.list_color_presets()?.is_empty());
    /// # Ok::<(), StorageError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// ID, 이름 또는 배경색이 유효하지 않으면 [`StorageError::Domain`], 생성 시각을 해석하지
    /// 못하면 [`StorageError::InvalidTimestamp`], 조회나 열 읽기에 실패하면 [`StorageError::Sqlite`]를 반환합니다.
    fn list_color_presets(&self) -> Result<Vec<CustomColorPreset>, StorageError>;

    /// 이름의 앞뒤 공백을 제거한 뒤 프리셋을 저장하고 같은 ID가 있으면 교체합니다.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use sticky_memo_domain::CustomColorPreset;
    /// use sticky_memo_storage::{ColorPresetRepository, SqliteNoteRepository};
    /// use time::OffsetDateTime;
    ///
    /// let repo = SqliteNoteRepository::open_in_memory()?;
    /// let mut preset = CustomColorPreset::new("바다", 0x12_34_AB, 0, OffsetDateTime::UNIX_EPOCH)?;
    /// repo.upsert_color_preset(&preset)?;
    /// preset.name = "깊은 바다".into();
    /// repo.upsert_color_preset(&preset)?;
    /// assert_eq!(repo.list_color_presets()?, [preset]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// 이름이 유효하지 않거나 배경색이 24비트 범위를 벗어나면 [`StorageError::Domain`],
    /// 생성 시각을 변환하지 못하면 [`StorageError::InvalidTimestamp`],
    /// 저장에 실패하면 [`StorageError::Sqlite`]를 반환합니다.
    fn upsert_color_preset(&self, preset: &CustomColorPreset) -> Result<(), StorageError>;

    /// 휴지통을 포함해 해당 ID를 쓰는 메모를 기본 크림색(`yellow`)으로 바꾸고 프리셋을 삭제합니다.
    ///
    /// 두 변경은 한 트랜잭션으로 처리하며, 프리셋을 삭제하면 `true`, 이미 없으면 `false`를 반환합니다.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use sticky_memo_domain::{CustomColorPreset, Note, StickyColor};
    /// use sticky_memo_storage::{ColorPresetRepository, NoteRepository, SqliteNoteRepository};
    /// use time::OffsetDateTime;
    ///
    /// let repo = SqliteNoteRepository::open_in_memory()?;
    /// let now = OffsetDateTime::UNIX_EPOCH;
    /// let preset = CustomColorPreset::new("바다", 0x12_34_AB, 0, now)?;
    /// repo.upsert_color_preset(&preset)?;
    /// let note = repo.create(&Note::new("여행 일정", preset.id, now))?;
    /// assert!(repo.delete_color_preset(preset.id)?);
    /// assert!(repo.get(note.id)?.is_some_and(|saved| saved.color == StickyColor::Yellow));
    /// assert!(!repo.delete_color_preset(preset.id)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// 메모 색상 변경, 프리셋 삭제 또는 트랜잭션 처리에 실패하면 [`StorageError::Sqlite`]를 반환합니다.
    fn delete_color_preset(&self, id: ColorPresetId) -> Result<bool, StorageError>;
}

/// 모든 메모에서 공유하는 [`AppSettings`]의 조회와 저장을 정의합니다.
///
/// # Examples
///
/// ```rust
/// use sticky_memo_domain::BodyFontSize;
/// use sticky_memo_storage::{SettingsRepository, SqliteNoteRepository, StorageError};
///
/// let repo = SqliteNoteRepository::open_in_memory()?;
/// let settings = repo.load_settings()?.with_body_font_size(BodyFontSize::Large);
/// repo.save_settings(&settings)?;
/// assert_eq!(repo.load_settings()?, settings);
/// # Ok::<(), StorageError>(())
/// ```
pub trait SettingsRepository {
    /// 저장된 설정을 읽고 누락되거나 유효하지 않은 항목에만 기본값을 적용합니다.
    ///
    /// # Errors
    ///
    /// 설정 조회에 실패하면 [`StorageError::Sqlite`]를 반환합니다.
    fn load_settings(&self) -> Result<AppSettings, StorageError>;

    /// 글꼴 이름과 크기를 한 번에 저장하며 이름이 `None`이면 시스템 기본 글꼴로 복원합니다.
    ///
    /// # Errors
    ///
    /// 설정을 저장하거나 트랜잭션을 완료하지 못하면 [`StorageError::Sqlite`]를 반환합니다.
    fn save_settings(&self, settings: &AppSettings) -> Result<(), StorageError>;
}
