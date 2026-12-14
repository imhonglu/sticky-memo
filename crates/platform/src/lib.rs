//! 데스크톱 이벤트와 운영체제별 창·프로세스를 관리합니다.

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
pub use window::{active_monitors, set_window_always_on_top};
