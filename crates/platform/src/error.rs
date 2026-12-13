#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("이미 실행 중입니다")]
    AlreadyRunning,
    #[error("트레이 초기화 실패: {0}")]
    TrayInit(String),
    #[error("단축키 {shortcut} 등록 실패: {reason}")]
    HotkeyRegister { shortcut: String, reason: String },
    #[error("창 제어 실패: {0}")]
    WindowControl(String),
    #[error("자동 실행 설정 실패: {0}")]
    AutoStart(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
