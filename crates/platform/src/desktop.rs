use std::collections::HashMap;
use std::fmt;

#[cfg(test)]
use crossbeam_channel::{Receiver, Sender, unbounded};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::PlatformError;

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

const TRAY_ITEMS: [(&str, PlatformEvent); 3] = [
    ("새 메모", PlatformEvent::NewNote),
    ("허브 창 열기", PlatformEvent::ShowHub),
    ("종료", PlatformEvent::Quit),
];

/// 새 메모와 허브 창에 사용할 전역 단축키를 지정합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HotkeyConfig {
    /// 새 메모 생성 단축키를 지정합니다.
    pub new_note_label: &'static str,
    /// 허브 창 표시 전환 단축키를 지정합니다.
    pub toggle_hub_label: &'static str,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            new_note_label: "Ctrl+Alt+N",
            toggle_hub_label: "Ctrl+Alt+M",
        }
    }
}

impl HotkeyConfig {
    fn bindings(self) -> [(&'static str, PlatformEvent); 2] {
        [
            (self.new_note_label, PlatformEvent::NewNote),
            (self.toggle_hub_label, PlatformEvent::ToggleHub),
        ]
    }
}

/// 트레이와 전역 단축키를 관리하고 입력을 앱 이벤트로 변환합니다.
pub struct DesktopBridge {
    tray: Option<TrayIcon>,
    manager: Option<GlobalHotKeyManager>,
    menu_events: HashMap<MenuId, PlatformEvent>,
    hotkey_events: HashMap<u32, PlatformEvent>,
    #[cfg(test)]
    sender: Sender<PlatformEvent>,
    #[cfg(test)]
    receiver: Receiver<PlatformEvent>,
}

impl fmt::Debug for DesktopBridge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DesktopBridge")
            .field("tray_active", &self.is_tray_active())
            .field("hotkey_active", &self.is_hotkey_active())
            .finish()
    }
}

impl Default for DesktopBridge {
    fn default() -> Self {
        Self::inactive()
    }
}

impl DesktopBridge {
    /// 트레이와 전역 단축키를 등록하지 않은 상태로 생성합니다.
    pub fn inactive() -> Self {
        #[cfg(test)]
        let (sender, receiver) = unbounded();
        Self {
            tray: None,
            manager: None,
            menu_events: HashMap::new(),
            hotkey_events: HashMap::new(),
            #[cfg(test)]
            sender,
            #[cfg(test)]
            receiver,
        }
    }

    /// 데스크톱 이벤트 루프가 실행되는 메인 스레드에서 트레이와 전역 단축키를 초기화합니다.
    ///
    /// 트레이 초기화나 단축키 등록에 실패하면 경고를 기록하고 성공한 기능은 계속 사용합니다.
    pub fn try_start(config: HotkeyConfig) -> Self {
        let mut bridge = Self::inactive();
        if let Err(error) = bridge.start_tray() {
            tracing::warn!(%error);
        }
        match GlobalHotKeyManager::new() {
            Ok(manager) => {
                for (label, event) in config.bindings() {
                    match register(&manager, label) {
                        Ok(id) => {
                            bridge.hotkey_events.insert(id, event);
                        }
                        Err(error) => tracing::warn!(%error),
                    }
                }
                bridge.manager = Some(manager);
            }
            Err(error) => tracing::warn!(%error, "전역 단축키 초기화 실패"),
        }
        bridge
    }

    fn start_tray(&mut self) -> Result<(), PlatformError> {
        // macOS에서는 트레이 생성이 메인 스레드 여부를 먼저 검사합니다.
        let tray = TrayIconBuilder::new()
            .with_icon(note_icon()?)
            .build()
            .map_err(tray_error)?;
        let menu = Menu::new();
        let mut events = HashMap::new();
        for (label, event) in TRAY_ITEMS {
            let item = MenuItem::new(label, true, None);
            menu.append(&item).map_err(tray_error)?;
            events.insert(item.id().clone(), event);
        }
        tray.set_menu(Some(Box::new(menu)));
        self.tray = Some(tray);
        self.menu_events = events;
        Ok(())
    }

    /// 트레이 아이콘의 활성 여부를 반환합니다.
    pub fn is_tray_active(&self) -> bool {
        self.tray.is_some()
    }

    /// 전역 단축키가 하나 이상 등록되었는지 반환합니다.
    pub fn is_hotkey_active(&self) -> bool {
        self.manager.is_some() && !self.hotkey_events.is_empty()
    }

    #[cfg(test)]
    fn emit_for_test(&self, event: PlatformEvent) {
        let _ = self.sender.send(event);
    }

    /// 대기 중인 이벤트를 꺼내 한 번씩 반환합니다.
    ///
    /// 트레이 메뉴 이벤트를 먼저 수집한 뒤 전역 단축키 이벤트를 수집합니다.
    /// 앱은 [`PlatformEvent::Quit`]을 수신하면 종료 절차를 우선 적용합니다.
    pub fn poll_events(&self) -> Vec<PlatformEvent> {
        let mut events = Vec::new();
        if self.is_tray_active() {
            while let Ok(item) = MenuEvent::receiver().try_recv() {
                events.extend(self.menu_events.get(&item.id).copied());
            }
        }
        if self.is_hotkey_active() {
            while let Ok(key) = GlobalHotKeyEvent::receiver().try_recv() {
                if key.state() == HotKeyState::Pressed {
                    events.extend(self.hotkey_events.get(&key.id()).copied());
                }
            }
        }
        #[cfg(test)]
        events.extend(self.receiver.try_iter());
        events
    }
}

fn register(manager: &GlobalHotKeyManager, label: &str) -> Result<u32, PlatformError> {
    let error = |reason| PlatformError::HotkeyRegister {
        shortcut: label.into(),
        reason,
    };
    let key = label.parse::<HotKey>().map_err(|e| error(e.to_string()))?;
    manager.register(key).map_err(|e| error(e.to_string()))?;
    Ok(key.id())
}

fn tray_error(error: impl fmt::Display) -> PlatformError {
    PlatformError::TrayInit(error.to_string())
}

fn note_icon() -> Result<Icon, PlatformError> {
    const SIDE: u32 = 16;
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let color = match (x, y) {
                _ if x + y > 25 => [0, 0, 0, 0],
                (11.., 11..) => [220, 155, 35, 255],
                (3..=12, 4 | 7) => [145, 108, 35, 255],
                _ => [255, 228, 93, 255],
            };
            pixels.extend(color);
        }
    }
    Icon::from_rgba(pixels, SIDE, SIDE).map_err(tray_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inactive_bridge_drains_only_injected_events_once() {
        let bridge = DesktopBridge::inactive();
        assert!(!bridge.is_tray_active());
        assert!(!bridge.is_hotkey_active());
        let events = [
            PlatformEvent::NewNote,
            PlatformEvent::ShowHub,
            PlatformEvent::ToggleHub,
            PlatformEvent::ShowAllNotes,
            PlatformEvent::Quit,
        ];
        for event in events {
            bridge.emit_for_test(event);
        }
        assert_eq!(bridge.poll_events(), events);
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

    #[test]
    fn builds_note_icon() {
        assert!(note_icon().is_ok());
    }

    #[test]
    fn default_shortcuts_match_note_and_hub_keys() {
        use global_hotkey::hotkey::{Code, Modifiers};
        assert!(TRAY_ITEMS.contains(&("허브 창 열기", PlatformEvent::ShowHub)));
        let expected = [
            (Code::KeyN, PlatformEvent::NewNote),
            (Code::KeyM, PlatformEvent::ToggleHub),
        ];
        for ((label, event), (code, expected_event)) in
            HotkeyConfig::default().bindings().into_iter().zip(expected)
        {
            assert_eq!(event, expected_event);
            let key = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
            assert_eq!(label.parse::<HotKey>().unwrap().id(), key.id());
        }
    }
}
