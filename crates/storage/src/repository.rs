use time::OffsetDateTime;

use sticky_memo_domain::{Note, NoteFilter, NoteId, NotePatch};

use crate::error::StorageError;

/// 메모의 조회, 저장, 삭제 및 복원 작업을 정의합니다.
pub trait NoteRepository {
    /// 필터에 맞는 메모를 최근 수정 순으로 반환합니다.
    /// 검색어의 앞뒤 공백을 제거하고 검색어와 본문을 소문자로 변환해 부분 일치를 확인합니다.
    ///
    /// # Errors
    ///
    /// 조회 또는 저장된 값의 변환에 실패하면 [`StorageError`]를 반환합니다.
    fn list(&self, filter: &NoteFilter) -> Result<Vec<Note>, StorageError>;

    /// ID로 메모를 조회하고 일치하는 메모가 없으면 `None`을 반환합니다.
    ///
    /// # Errors
    ///
    /// 조회 또는 저장된 값의 변환에 실패하면 [`StorageError`]를 반환합니다.
    fn get(&self, id: NoteId) -> Result<Option<Note>, StorageError>;

    /// 새 메모를 저장하고 저장된 메모를 반환합니다.
    ///
    /// # Errors
    ///
    /// ID가 중복되거나 메모를 저장하지 못하면 [`StorageError`]를 반환합니다.
    fn create(&self, note: &Note) -> Result<Note, StorageError>;

    /// 지정한 필드와 수정 시각을 갱신하고 변경된 메모를 반환합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없으면 [`StorageError::NoteNotFound`], 휴지통에 있으면 [`StorageError::InvalidNoteState`]를 반환합니다.
    /// 변경 사항의 저장 또는 조회에 실패하면 해당 저장소 오류를 반환합니다.
    fn update(
        &self,
        id: NoteId,
        patch: &NotePatch,
        now: OffsetDateTime,
    ) -> Result<Note, StorageError>;

    /// 메모를 닫고 휴지통으로 이동합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없으면 [`StorageError::NoteNotFound`], 이미 휴지통에 있으면 [`StorageError::InvalidNoteState`]를 반환합니다.
    /// 삭제 상태를 저장하지 못하면 해당 저장소 오류를 반환합니다.
    fn soft_delete(&self, id: NoteId, now: OffsetDateTime) -> Result<(), StorageError>;

    /// 휴지통에서 메모를 복원하고 열린 상태로 반환합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없으면 [`StorageError::NoteNotFound`], 휴지통에 없으면 [`StorageError::InvalidNoteState`]를 반환합니다.
    /// 복원 또는 조회에 실패하면 해당 저장소 오류를 반환합니다.
    fn restore(&self, id: NoteId, now: OffsetDateTime) -> Result<Note, StorageError>;

    /// 휴지통 포함 여부와 관계없이 메모를 영구 삭제합니다.
    ///
    /// # Errors
    ///
    /// 메모가 없거나 삭제에 실패하면 [`StorageError`]를 반환합니다.
    fn purge(&self, id: NoteId) -> Result<(), StorageError>;
}
