/// 데스크톱 기능과 운영체제 연동 중 발생하는 오류를 나타냅니다.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// 같은 앱이 이미 실행 중임을 나타냅니다.
    #[error("이미 실행 중입니다")]
    AlreadyRunning,
    /// 트레이 초기화 실패를 나타냅니다.
    #[error("트레이 초기화 실패: {0}")]
    TrayInit(String),
    /// 전역 단축키 등록 실패를 나타냅니다.
    #[error("단축키 {shortcut} 등록 실패: {reason}")]
    HotkeyRegister { shortcut: String, reason: String },
    /// 창 제어 실패를 나타냅니다.
    #[error("창 제어 실패: {0}")]
    WindowControl(String),
    /// 자동 실행 설정 조회 또는 변경 실패를 나타냅니다.
    #[error("자동 실행 설정 실패: {0}")]
    AutoStart(String),
    /// 운영체제의 입출력 오류를 전달합니다.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
