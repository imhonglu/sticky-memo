/// 메모 데이터의 형식이나 범위가 잘못된 경우를 나타냅니다.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DomainError {
    #[error("잘못된 메모 ID '{0}'")]
    InvalidNoteId(String),
    #[error("지원하지 않는 메모 색상 '{0}'")]
    InvalidColor(String),
    #[error("잘못된 창 크기 {width}×{height}")]
    InvalidBounds { width: i32, height: i32 },
    #[error("잘못된 체크박스 바이트 범위 {start}..{end}")]
    InvalidTaskMarkerRange { start: usize, end: usize },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_dimensions_are_reported_without_clamping() {
        let error = DomainError::InvalidBounds {
            width: -1,
            height: 0,
        };
        assert!(error.to_string().contains("-1×0"));
    }
}
