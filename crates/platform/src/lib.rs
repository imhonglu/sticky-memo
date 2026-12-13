//! 데스크톱 이벤트와 운영체제별 창·프로세스 관리.
pub mod autostart;
pub mod desktop;
pub mod error;
pub mod instance;
pub mod window;

pub use autostart::{AutoStartManager, OsAutoStart};
pub use desktop::{DesktopBridge, HotkeyConfig, PlatformEvent};
pub use error::PlatformError;
pub use instance::SingleInstanceGuard;
pub use window::{active_monitors, set_window_always_on_top};
