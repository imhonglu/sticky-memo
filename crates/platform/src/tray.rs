use std::collections::HashMap;
use std::fmt;

use tray_icon::menu::{Menu, MenuEvent, MenuEventReceiver, MenuId, MenuItem};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent, TrayIconId,
};

use crate::desktop::PlatformEvent;
use crate::error::PlatformError;

const TRAY_ITEMS: [(&str, PlatformEvent); 3] = [
    ("새 메모", PlatformEvent::NewNote),
    ("메모 목록 열기", PlatformEvent::ShowHub),
    ("종료", PlatformEvent::Quit),
];

/// 트레이 아이콘을 유지하고 메뉴 선택과 아이콘 클릭을 앱 이벤트로 변환합니다.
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
            .with_tooltip("Sticky Memo")
            // 좌클릭은 메모 목록을 열고 우클릭은 메뉴를 표시합니다.
            // https://docs.rs/tray-icon/latest/tray_icon/struct.TrayIconBuilder.html#method.with_menu_on_left_click
            .with_menu_on_left_click(false)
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

    /// 이 트레이의 메뉴 선택과 아이콘 클릭을 차례로 추가합니다.
    pub(crate) fn collect_events(&self, events: &mut Vec<PlatformEvent>) {
        drain_menu_events(MenuEvent::receiver(), &self.menu_events, events);
        events.extend(drain_tray_events(
            TrayIconEvent::receiver().try_iter(),
            self.icon.id(),
        ));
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

fn drain_tray_events(
    events: impl IntoIterator<Item = TrayIconEvent>,
    icon_id: &TrayIconId,
) -> impl Iterator<Item = PlatformEvent> {
    events.into_iter().filter_map(move |event| match event {
        TrayIconEvent::Click {
            id,
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } if id == *icon_id => Some(PlatformEvent::ShowHub),
        _ => None,
    })
}

fn tray_error(error: impl fmt::Display) -> PlatformError {
    PlatformError::TrayInit(error.to_string())
}

const SIDE: u32 = 16;

fn note_icon() -> Result<Icon, PlatformError> {
    Icon::from_rgba(note_icon_rgba(), SIDE, SIDE).map_err(tray_error)
}

fn note_icon_rgba() -> Vec<u8> {
    let mut pixels = Vec::with_capacity((SIDE * SIDE * 4) as usize);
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
    pixels
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use tray_icon::Rect;

    use super::*;

    #[test]
    fn builds_note_icon() {
        let pixels = note_icon_rgba();
        assert_eq!(pixels.len(), (SIDE * SIDE * 4) as usize);
        let rgba = pixels.as_chunks::<4>().0;
        assert!(rgba.iter().any(|pixel| pixel[3] == 0));
        assert!(rgba.contains(&[255, 228, 93, 255]));
        assert!(rgba.contains(&[145, 108, 35, 255]));
        assert!(note_icon().is_ok());
    }

    #[test]
    fn tray_items_keep_menu_order_and_actions() {
        let mut labels = HashSet::new();
        let mut actions = HashSet::new();
        for (label, action) in TRAY_ITEMS {
            let label = label.trim();
            assert_ne!(label, "");
            assert!(labels.insert(label));
            assert!(actions.insert(action));
        }
        assert_eq!(
            actions,
            HashSet::from([
                PlatformEvent::NewNote,
                PlatformEvent::ShowHub,
                PlatformEvent::Quit,
            ])
        );
        assert_eq!(TRAY_ITEMS.last().unwrap().1, PlatformEvent::Quit);
    }

    #[test]
    fn drain_tray_events_opens_list_only_on_matching_left_button_release() {
        let icon_id = TrayIconId::new("memo");
        let rect = Rect::default();
        let position = rect.position;
        let click = |id, button, button_state| TrayIconEvent::Click {
            id,
            position,
            rect,
            button,
            button_state,
        };
        let release = click(icon_id.clone(), MouseButton::Left, MouseButtonState::Up);
        assert!(drain_tray_events([release], &icon_id).eq([PlatformEvent::ShowHub]));

        let ignored = [
            click(
                TrayIconId::new("other"),
                MouseButton::Left,
                MouseButtonState::Up,
            ),
            click(icon_id.clone(), MouseButton::Right, MouseButtonState::Up),
            click(icon_id.clone(), MouseButton::Left, MouseButtonState::Down),
            TrayIconEvent::Move {
                id: icon_id.clone(),
                position,
                rect,
            },
            TrayIconEvent::Enter {
                id: icon_id.clone(),
                position,
                rect,
            },
            TrayIconEvent::Leave {
                id: icon_id.clone(),
                position,
                rect,
            },
        ];
        assert!(drain_tray_events(ignored, &icon_id).next().is_none());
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
