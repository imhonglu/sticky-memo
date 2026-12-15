//! 데스크톱 기능별 오류와 운영체제의 입출력 오류를 구분합니다.

/// 데스크톱 기능과 운영체제 연동 중 발생하는 오류를 나타냅니다.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// [`SingleInstanceGuard::acquire`](crate::SingleInstanceGuard::acquire) 호출 시
    /// 같은 이름의 잠금이 이미 사용 중임을 나타냅니다.
    #[error("이미 실행 중입니다")]
    AlreadyRunning,
    /// 트레이 아이콘을 생성하거나 메뉴를 구성하지 못한 이유를 전달합니다.
    #[error("트레이 초기화 실패: {0}")]
    TrayInit(String),
    /// 전역 단축키를 해석하거나 등록하지 못한 이유를 전달합니다.
    #[error("단축키 {shortcut} 등록 실패: {reason}")]
    HotkeyRegister {
        /// 등록을 시도한 단축키의 원래 표기를 보존합니다.
        shortcut: String,
        /// 단축키 해석 또는 등록 과정에서 발생한 오류 메시지를 보존합니다.
        reason: String,
    },
    /// `Win32` 창 핸들을 얻지 못했거나 항상 위에 표시 설정 또는 검증에 실패했음을 나타냅니다.
    #[error("창 제어 실패: {0}")]
    WindowControl(String),
    /// [`AutoStart`](crate::AutoStart)에서 실행 명령을 검증하거나 설정을 조회·변경하지 못한 이유를 전달합니다.
    #[error("자동 실행 설정 실패: {0}")]
    AutoStart(String),
    /// 운영체제의 입출력 오류를 전달합니다.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
