use std::collections::HashMap;

use crossbeam_channel::{Receiver, Sender, unbounded};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::PlatformError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformEvent {
    NewNote,
    ToggleHub,
    ShowAllNotes,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyConfig {
    pub new_note_label: &'static str,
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

pub struct DesktopBridge {
    tray: Option<TrayIcon>,
    manager: Option<GlobalHotKeyManager>,
    menu_events: HashMap<MenuId, PlatformEvent>,
    hotkey_events: HashMap<u32, PlatformEvent>,
    sender: Sender<PlatformEvent>,
    receiver: Receiver<PlatformEvent>,
}

impl DesktopBridge {
    pub fn inactive() -> Self {
        let (sender, receiver) = unbounded();
        Self {
            tray: None,
            manager: None,
            menu_events: HashMap::new(),
            hotkey_events: HashMap::new(),
            sender,
            receiver,
        }
    }

    /// 데스크톱 이벤트 루프가 실행되는 메인 스레드에서 호출한다.
    pub fn try_start(config: HotkeyConfig) -> Self {
        let mut bridge = Self::inactive();
        if let Err(error) = bridge.start_tray() {
            tracing::warn!(%error);
        }
        match GlobalHotKeyManager::new() {
            Ok(manager) => {
                for (label, event) in [
                    (config.new_note_label, PlatformEvent::NewNote),
                    (config.toggle_hub_label, PlatformEvent::ToggleHub),
                ] {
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
        // macOS에서는 트레이 생성이 메인 스레드 여부를 먼저 검사한다.
        let tray = TrayIconBuilder::new()
            .with_icon(note_icon()?)
            .build()
            .map_err(tray_error)?;
        let menu = Menu::new();
        let mut events = HashMap::new();
        for (label, event) in [
            ("새 스티키 메모", PlatformEvent::NewNote),
            ("전체 목록 열기", PlatformEvent::ToggleHub),
            ("모든 메모 보기", PlatformEvent::ShowAllNotes),
            ("종료", PlatformEvent::Quit),
        ] {
            let item = MenuItem::new(label, true, None);
            menu.append(&item).map_err(tray_error)?;
            events.insert(item.id().clone(), event);
        }
        tray.set_menu(Some(Box::new(menu)));
        self.tray = Some(tray);
        self.menu_events = events;
        Ok(())
    }

    pub fn is_tray_active(&self) -> bool {
        self.tray.is_some()
    }

    /// 단축키가 하나라도 등록되었으면 활성 상태다.
    pub fn is_hotkey_active(&self) -> bool {
        self.manager.is_some() && !self.hotkey_events.is_empty()
    }

    pub fn emit_for_test(&self, event: PlatformEvent) {
        let _ = self.sender.send(event);
    }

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

fn tray_error(error: impl std::fmt::Display) -> PlatformError {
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
    fn builds_16_by_16_note_icon() {
        assert!(note_icon().is_ok());
    }

    #[test]
    fn default_shortcuts_match_note_and_hub_keys() {
        use global_hotkey::hotkey::{Code, Modifiers};
        let config = HotkeyConfig::default();
        for (label, code) in [
            (config.new_note_label, Code::KeyN),
            (config.toggle_hub_label, Code::KeyM),
        ] {
            let key = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
            assert_eq!(label.parse::<HotKey>().unwrap().id(), key.id());
        }
    }
}
