//! 전역 단축키를 등록하고 키 누름을 앱의 작업 요청으로 변환합니다.

use std::collections::HashMap;
use std::fmt;

use global_hotkey::hotkey::HotKey;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyEventReceiver, GlobalHotKeyManager, HotKeyState,
};

use crate::desktop::PlatformEvent;
use crate::error::PlatformError;

/// [`DesktopBridge::try_start`](crate::DesktopBridge::try_start)에 전달할 전역 단축키를 지정합니다.
///
/// # Examples
///
/// ```
/// use sticky_memo_platform::HotkeyConfig;
///
/// let config = HotkeyConfig::default();
/// assert_eq!(config.new_note_label, "Ctrl+Alt+N");
/// assert_eq!(config.toggle_hub_label, "Ctrl+Alt+M");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HotkeyConfig {
    /// 새 메모 생성 요청([`PlatformEvent::NewNote`])에 사용할 키 조합을 지정합니다.
    pub new_note_label: &'static str,
    /// 허브 창 표시 전환 요청([`PlatformEvent::ToggleHub`])에 사용할 키 조합을 지정합니다.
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

/// 전역 단축키 등록을 유지하고 키 누름을 앱 이벤트로 변환합니다.
pub(crate) struct HotKeyController {
    _manager: GlobalHotKeyManager,
    hotkey_events: HashMap<u32, PlatformEvent>,
}

impl fmt::Debug for HotKeyController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HotKeyController")
            .field("hotkey_events", &self.hotkey_events)
            .finish_non_exhaustive()
    }
}

impl HotKeyController {
    /// 전역 단축키 관리자를 초기화하고 각 단축키를 독립적으로 등록합니다.
    pub(crate) fn new(config: HotkeyConfig) -> global_hotkey::Result<Self> {
        let manager = GlobalHotKeyManager::new()?;
        let hotkey_events = register_bindings(config, |key| manager.register(key));
        Ok(Self {
            _manager: manager,
            hotkey_events,
        })
    }

    /// 단축키가 하나 이상 등록되었는지 반환합니다.
    pub(crate) fn is_active(&self) -> bool {
        !self.hotkey_events.is_empty()
    }

    /// 등록한 단축키의 누름 이벤트를 수신 순서대로 추가합니다.
    pub(crate) fn collect_events(&self, events: &mut Vec<PlatformEvent>) {
        if self.is_active() {
            drain_hotkey_events(GlobalHotKeyEvent::receiver(), &self.hotkey_events, events);
        }
    }
}

fn register_bindings(
    config: HotkeyConfig,
    register: impl Fn(HotKey) -> global_hotkey::Result<()>,
) -> HashMap<u32, PlatformEvent> {
    let mut hotkey_events = HashMap::new();
    for (label, event) in config.bindings() {
        match register_hotkey(label, &register) {
            Ok(id) => {
                hotkey_events.insert(id, event);
            }
            Err(error) => tracing::warn!(%error),
        }
    }
    hotkey_events
}

fn register_hotkey(
    label: &str,
    register: impl FnOnce(HotKey) -> global_hotkey::Result<()>,
) -> Result<u32, PlatformError> {
    let error = |reason| PlatformError::HotkeyRegister {
        shortcut: label.into(),
        reason,
    };
    let key = label.parse::<HotKey>().map_err(|e| error(e.to_string()))?;
    register(key).map_err(|e| error(e.to_string()))?;
    Ok(key.id())
}

fn drain_hotkey_events(
    receiver: &GlobalHotKeyEventReceiver,
    hotkey_events: &HashMap<u32, PlatformEvent>,
    events: &mut Vec<PlatformEvent>,
) {
    events.extend(
        receiver
            .try_iter()
            .filter(|key| key.state() == HotKeyState::Pressed)
            .filter_map(|key| hotkey_events.get(&key.id()).copied()),
    );
}

#[cfg(test)]
mod tests {
    use global_hotkey::hotkey::{Code, Modifiers};

    use super::*;

    #[test]
    fn default_shortcuts_match_note_and_hub_keys() {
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

    #[test]
    fn registration_continues_after_a_conflict() {
        let config = HotkeyConfig::default();
        let events = register_bindings(config, |key| {
            if key.key == Code::KeyN {
                Err(global_hotkey::Error::AlreadyRegistered(key))
            } else {
                Ok(())
            }
        });
        let hub = config.toggle_hub_label.parse::<HotKey>().unwrap();
        assert_eq!(
            events,
            HashMap::from([(hub.id(), PlatformEvent::ToggleHub)])
        );
    }

    #[test]
    fn invalid_label_keeps_previous_registration() {
        let config = HotkeyConfig {
            toggle_hub_label: "Ctrl++M",
            ..HotkeyConfig::default()
        };
        let events = register_bindings(config, |_| Ok(()));
        let note = config.new_note_label.parse::<HotKey>().unwrap();
        assert_eq!(events, HashMap::from([(note.id(), PlatformEvent::NewNote)]));
    }

    #[test]
    fn drains_only_registered_key_presses_once() {
        let (sender, receiver) = crossbeam_channel::unbounded();
        let hotkey_events = HashMap::from([(1, PlatformEvent::ToggleHub)]);
        for (id, state) in [
            (1, HotKeyState::Released),
            (2, HotKeyState::Pressed),
            (1, HotKeyState::Pressed),
        ] {
            sender.send(GlobalHotKeyEvent { id, state }).unwrap();
        }

        let mut events = vec![PlatformEvent::ShowHub];
        drain_hotkey_events(&receiver, &hotkey_events, &mut events);
        assert_eq!(events, [PlatformEvent::ShowHub, PlatformEvent::ToggleHub]);
        events.clear();
        drain_hotkey_events(&receiver, &hotkey_events, &mut events);
        assert_eq!(events, []);
    }
}
