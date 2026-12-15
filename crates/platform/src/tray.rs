use std::collections::HashMap;
use std::fmt;

use tray_icon::menu::{Menu, MenuEvent, MenuEventReceiver, MenuId, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::desktop::PlatformEvent;
use crate::error::PlatformError;

const TRAY_ITEMS: [(&str, PlatformEvent); 3] = [
    ("새 메모", PlatformEvent::NewNote),
    ("허브 창 열기", PlatformEvent::ShowHub),
    ("종료", PlatformEvent::Quit),
];

/// 트레이 아이콘을 유지하고 메뉴 선택을 앱 이벤트로 변환합니다.
pub(crate) struct TrayController {
    icon: TrayIcon,
    menu_events: HashMap<MenuId, PlatformEvent>,
}

impl fmt::Debug for TrayController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrayController")
            .field("icon_id", self.icon.id())
            .field("menu_events", &self.menu_events)
            .finish()
    }
}

impl TrayController {
    /// 트레이 아이콘을 생성하고 메뉴를 연결합니다.
    pub(crate) fn new() -> Result<Self, PlatformError> {
        // macOS에서는 트레이 생성이 메인 스레드 여부를 먼저 검사합니다.
        let icon = TrayIconBuilder::new()
            .with_icon(note_icon()?)
            .build()
            .map_err(tray_error)?;
        let menu = Menu::new();
        let mut menu_events = HashMap::new();
        for (label, event) in TRAY_ITEMS {
            let item = MenuItem::new(label, true, None);
            menu.append(&item).map_err(tray_error)?;
            menu_events.insert(item.id().clone(), event);
        }
        icon.set_menu(Some(Box::new(menu)));
        Ok(Self { icon, menu_events })
    }

    /// 이 트레이에 속한 메뉴 이벤트를 수신 순서대로 추가합니다.
    pub(crate) fn collect_events(&self, events: &mut Vec<PlatformEvent>) {
        drain_menu_events(MenuEvent::receiver(), &self.menu_events, events);
    }
}

fn drain_menu_events(
    receiver: &MenuEventReceiver,
    menu_events: &HashMap<MenuId, PlatformEvent>,
    events: &mut Vec<PlatformEvent>,
) {
    events.extend(
        receiver
            .try_iter()
            .filter_map(|item| menu_events.get(&item.id).copied()),
    );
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
    fn builds_note_icon() {
        assert!(note_icon().is_ok());
    }

    #[test]
    fn tray_items_keep_menu_order_and_actions() {
        assert_eq!(
            TRAY_ITEMS,
            [
                ("새 메모", PlatformEvent::NewNote),
                ("허브 창 열기", PlatformEvent::ShowHub),
                ("종료", PlatformEvent::Quit),
            ]
        );
    }

    #[test]
    fn drains_known_menu_ids_once_in_receive_order() {
        let (sender, receiver) = crossbeam_channel::unbounded();
        let menu_events = HashMap::from([
            (MenuId::new("new"), PlatformEvent::NewNote),
            (MenuId::new("hub"), PlatformEvent::ShowHub),
        ]);
        for id in ["hub", "unknown", "new"] {
            sender
                .send(MenuEvent {
                    id: MenuId::new(id),
                })
                .unwrap();
        }

        let mut events = Vec::new();
        drain_menu_events(&receiver, &menu_events, &mut events);
        assert_eq!(events, [PlatformEvent::ShowHub, PlatformEvent::NewNote]);
        events.clear();
        drain_menu_events(&receiver, &menu_events, &mut events);
        assert_eq!(events, []);
    }
}
