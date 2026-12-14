/// 메모 데이터의 형식이나 범위가 잘못된 경우를 나타냅니다.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DomainError {
    #[error("잘못된 메모 ID입니다('{value}').")]
    InvalidNoteId {
        value: String,
        #[source]
        source: uuid::Error,
    },
    #[error("메모 색상 '{0}'을 지원하지 않습니다.")]
    InvalidColor(String),
    #[error("체크박스 바이트 범위 {start}..{end}가 유효하지 않습니다.")]
    InvalidTaskMarkerRange { start: usize, end: usize },
}
