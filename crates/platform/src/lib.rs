#![warn(missing_docs)]

//! 데스크톱 입력과 창 제어, 중복 실행 방지, 로그인 시 자동 실행을 지원합니다.
//!
//! [`DesktopBridge`]는 트레이와 전역 단축키 입력을 [`PlatformEvent`]로 변환합니다.
//! [`OsAutoStart`]는 [`AutoStart`]를 구현하며, 설정 조회나 변경에 실패하면
//! [`PlatformError`]를 반환합니다.
//!
//! # Examples
//!
//! 앱이 실행되는 동안 [`SingleInstanceGuard::acquire`]로 얻은 가드를 유지합니다.
//!
//! ```rust,no_run
//! use sticky_memo_platform::{PlatformError, SingleInstanceGuard};
//!
//! let app_id = "com.example.sticky-memo";
//! let _guard = SingleInstanceGuard::acquire(app_id)?;
//! assert!(matches!(
//!     SingleInstanceGuard::acquire(app_id),
//!     Err(PlatformError::AlreadyRunning)
//! ));
//! # Ok::<(), PlatformError>(())
//! ```

mod autostart;
mod desktop;
mod error;
mod hotkey;
mod instance;
mod tray;
mod window;

pub use autostart::{AutoStart, OsAutoStart};
pub use desktop::{DesktopBridge, PlatformEvent};
pub use error::PlatformError;
pub use hotkey::HotkeyConfig;
pub use instance::SingleInstanceGuard;
pub use window::{TopmostApplyOutcome, active_monitors, set_window_always_on_top};
