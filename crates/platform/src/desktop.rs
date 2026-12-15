//! 트레이와 전역 단축키의 입력을 모아 앱에 전달합니다.

use std::fmt;

use crate::hotkey::{HotKeyController, HotkeyConfig};
use crate::tray::TrayController;

/// [`DesktopBridge::poll_events`]가 앱에 전달하는 작업 요청을 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlatformEvent {
    /// 새 메모 생성을 요청합니다.
    NewNote,
    /// 허브 창을 열거나 앞으로 가져오도록 요청합니다.
    ShowHub,
    /// 허브 창의 표시 상태 전환을 요청합니다.
    ToggleHub,
    /// 모든 메모를 화면에 표시하도록 요청합니다.
    ShowAllNotes,
    /// 앱 종료를 요청합니다.
    Quit,
}

/// 트레이와 전역 단축키를 관리하고 입력을 [`PlatformEvent`]로 변환합니다.
///
/// 같은 프로세스의 인스턴스들은 트레이 메뉴의 `MenuEvent` 수신기와 전역 단축키의
/// `GlobalHotKeyEvent` 수신기를 공유합니다. 한 인스턴스가 꺼낸 이벤트는
/// 다른 인스턴스가 받을 수 없으므로 프로세스당 하나만 활성 상태로 유지해야 합니다.
#[derive(Default)]
pub struct DesktopBridge {
    tray: Option<TrayController>,
    hotkeys: Option<HotKeyController>,
}

impl fmt::Debug for DesktopBridge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DesktopBridge")
            .field("tray_active", &self.is_tray_active())
            .field("hotkey_active", &self.is_hotkey_active())
            .finish()
    }
}

impl DesktopBridge {
    /// 트레이와 전역 단축키를 등록하지 않은 상태로 생성합니다.
    ///
    /// # Examples
    ///
    /// ```
    /// use sticky_memo_platform::DesktopBridge;
    ///
    /// let bridge = DesktopBridge::inactive();
    /// assert!(!bridge.is_tray_active());
    /// assert!(!bridge.is_hotkey_active());
    /// assert!(bridge.poll_events().is_empty());
    /// ```
    pub fn inactive() -> Self {
        Self::default()
    }

    /// 데스크톱 이벤트 루프가 실행되는 메인 스레드에서 트레이와 전역 단축키를 초기화합니다.
    ///
    /// 트레이와 [`HotkeyConfig`]의 각 단축키를 독립적으로 등록합니다.
    /// 실패하면 경고를 기록하고 등록에 성공한 기능은 계속 사용합니다.
    /// [`Self::is_tray_active`]와 [`Self::is_hotkey_active`]로 결과를 확인합니다.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use sticky_memo_platform::{DesktopBridge, HotkeyConfig, PlatformEvent};
    ///
    /// let bridge = DesktopBridge::try_start(HotkeyConfig::default());
    /// for event in bridge.poll_events() {
    ///     if event == PlatformEvent::Quit {
    ///         // 앱 종료를 요청하고 이번 목록의 처리를 중단합니다.
    ///         break;
    ///     }
    ///     // 여기서 메모 생성 등 요청한 작업을 처리합니다.
    /// }
    /// ```
    pub fn try_start(config: HotkeyConfig) -> Self {
        let tray = TrayController::new()
            .inspect_err(|error| tracing::warn!(%error))
            .ok();
        let hotkeys = HotKeyController::new(config)
            .inspect_err(|error| tracing::warn!(%error, "전역 단축키 초기화 실패"))
            .ok();
        Self { tray, hotkeys }
    }

    /// 트레이 아이콘 등록에 성공해 메뉴 이벤트를 수신할 수 있는지 반환합니다.
    pub fn is_tray_active(&self) -> bool {
        self.tray.is_some()
    }

    /// 전역 단축키가 하나 이상 등록되었는지 반환합니다.
    pub fn is_hotkey_active(&self) -> bool {
        self.hotkeys
            .as_ref()
            .is_some_and(HotKeyController::is_active)
    }

    /// 입력을 기다리지 않고 대기 중인 [`PlatformEvent`]를 한 번씩 꺼내 반환합니다.
    ///
    /// 트레이 메뉴 이벤트를 먼저 수집한 뒤 전역 단축키 이벤트를 수집합니다.
    /// 앱은 반환된 순서대로 이벤트를 처리하다가 [`PlatformEvent::Quit`]을 만나면
    /// 종료를 요청하고 이번 호출에서 반환된 나머지 이벤트의 처리를 중단합니다.
    pub fn poll_events(&self) -> Vec<PlatformEvent> {
        let mut events = Vec::new();
        if let Some(tray) = &self.tray {
            tray.collect_events(&mut events);
        }
        if let Some(hotkeys) = &self.hotkeys {
            hotkeys.collect_events(&mut events);
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inactive_bridge_has_no_event_sources() {
        let bridge = DesktopBridge::inactive();
        assert!(!bridge.is_tray_active());
        assert!(!bridge.is_hotkey_active());
        assert_eq!(bridge.poll_events(), []);
    }

    #[test]
    fn default_bridge_reports_only_inactive_flags() {
        let bridge = DesktopBridge::default();
        assert_eq!(
            format!("{bridge:?}"),
            "DesktopBridge { tray_active: false, hotkey_active: false }"
        );
    }
}
