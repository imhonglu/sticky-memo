use std::fmt;

use crate::hotkey::{HotKeyController, HotkeyConfig};
use crate::tray::TrayController;

/// 트레이 메뉴와 전역 단축키로 요청한 작업을 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlatformEvent {
    /// 새 메모 생성을 요청합니다.
    NewNote,
    /// 허브 창을 열거나 앞으로 가져오도록 요청합니다.
    ShowHub,
    /// 허브 창의 표시 상태 전환을 요청합니다.
    ToggleHub,
    /// 모든 메모 표시를 요청합니다.
    ShowAllNotes,
    /// 앱 종료를 요청합니다.
    Quit,
}

/// 트레이와 전역 단축키를 관리하고 입력을 앱 이벤트로 변환합니다.
///
/// `MenuEvent`와 `GlobalHotKeyEvent`의 전역 수신기를 공유하므로
/// 프로세스당 하나의 인스턴스만 활성 상태로 유지해야 합니다.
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
    pub fn inactive() -> Self {
        Self::default()
    }

    /// 데스크톱 이벤트 루프가 실행되는 메인 스레드에서 트레이와 전역 단축키를 초기화합니다.
    ///
    /// 트레이 초기화나 단축키 등록에 실패하면 경고를 기록하고 성공한 기능은 계속 사용합니다.
    pub fn try_start(config: HotkeyConfig) -> Self {
        let tray = TrayController::new()
            .inspect_err(|error| tracing::warn!(%error))
            .ok();
        let hotkeys = HotKeyController::new(config)
            .inspect_err(|error| tracing::warn!(%error, "전역 단축키 초기화 실패"))
            .ok();
        Self { tray, hotkeys }
    }

    /// 트레이 아이콘의 활성 여부를 반환합니다.
    pub fn is_tray_active(&self) -> bool {
        self.tray.is_some()
    }

    /// 전역 단축키가 하나 이상 등록되었는지 반환합니다.
    pub fn is_hotkey_active(&self) -> bool {
        self.hotkeys
            .as_ref()
            .is_some_and(HotKeyController::is_active)
    }

    /// 대기 중인 이벤트를 꺼내 한 번씩 반환합니다.
    ///
    /// 트레이 메뉴 이벤트를 먼저 수집한 뒤 전역 단축키 이벤트를 수집합니다.
    /// 앱은 [`PlatformEvent::Quit`]을 수신하면 종료 절차를 우선 적용합니다.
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
