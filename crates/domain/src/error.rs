//! 메모 식별자, 색상, 체크박스 범위를 검증할 때 발생하는 오류를 정의합니다.

/// 검증에 실패한 입력을 원래 문자열이나 바이트 범위로 보존합니다.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DomainError {
    /// [`crate::NoteId`]로 읽을 문자열이 유효한 `UUID` 형식이 아님을 나타냅니다.
    #[error("잘못된 메모 ID입니다('{value}').")]
    InvalidNoteId {
        /// 식별자로 해석하지 못한 원문을 보존합니다.
        value: String,
        /// 구문 분석에 실패한 원인을 [`uuid::Error`]로 보존합니다.
        #[source]
        source: uuid::Error,
    },
    /// [`crate::StickyColor`]의 소문자 식별자와 일치하지 않는 원문을 보존합니다.
    #[error("메모 색상 '{0}'을 지원하지 않습니다.")]
    InvalidColor(String),
    /// [`crate::apply_task_toggle`]에서 체크박스 마커와 일치하지 않은 `UTF-8` 바이트 범위를 보존합니다.
    #[error("체크박스 바이트 범위 {start}..{end}가 유효하지 않습니다.")]
    InvalidTaskMarkerRange {
        /// 본문 시작부터 센 첫 바이트의 위치를 기록합니다.
        start: usize,
        /// 범위에 포함하지 않는 끝 위치를 본문 시작부터 바이트 단위로 기록합니다.
        end: usize,
    },
}
