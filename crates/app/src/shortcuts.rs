//! 앱 내부 단축키의 GPUI 액션과 화면 표시를 함께 관리합니다.

use gpui_kit::{App, KeyBinding, OperatingSystem, component::kbd::Kbd};
#[cfg(target_os = "macos")]
use gpui_kit::{Menu, MenuItem};

gpui_kit::actions!(
    sticky_memo,
    [
        NewStickyNote,
        ShowNoteList,
        TogglePreview,
        ToggleBold,
        ToggleItalic,
        ToggleUnderline,
        ToggleAlwaysOnTop,
        FocusSearch,
        QuitApp
    ]
);

const SHORTCUT_OS: OperatingSystem = if cfg!(target_os = "macos") {
    OperatingSystem::Mac
} else {
    OperatingSystem::Windows
};

/// 허브와 메모 창에서 사용하는 로컬 단축키를 정의합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalShortcut {
    NewNote,
    ShowNoteList,
    TogglePreview,
    ToggleBold,
    ToggleItalic,
    ToggleUnderline,
    ToggleAlwaysOnTop,
    FocusSearch,
}

impl LocalShortcut {
    const ALL: [Self; 8] = [
        Self::NewNote,
        Self::ShowNoteList,
        Self::TogglePreview,
        Self::ToggleBold,
        Self::ToggleItalic,
        Self::ToggleUnderline,
        Self::ToggleAlwaysOnTop,
        Self::FocusSearch,
    ];

    fn binding(self, os: OperatingSystem) -> KeyBinding {
        // secondary-를 해석하는 KeyBinding::load에는 App이 필요하므로 정적 바인딩에는 보조 키를 명시합니다.
        // https://docs.rs/gpui-pre/0.3.16/gpui/struct.KeyBinding.html#method.new
        let stroke = |mac, other| {
            if os == OperatingSystem::Mac {
                mac
            } else {
                other
            }
        };
        match self {
            Self::NewNote => KeyBinding::new(stroke("cmd-n", "ctrl-n"), NewStickyNote, None),
            Self::ShowNoteList => KeyBinding::new(stroke("cmd-m", "ctrl-m"), ShowNoteList, None),
            Self::TogglePreview => KeyBinding::new(stroke("cmd-e", "ctrl-e"), TogglePreview, None),
            Self::ToggleBold => KeyBinding::new(stroke("cmd-b", "ctrl-b"), ToggleBold, None),
            Self::ToggleItalic => KeyBinding::new(stroke("cmd-i", "ctrl-i"), ToggleItalic, None),
            Self::ToggleUnderline => {
                KeyBinding::new(stroke("cmd-u", "ctrl-u"), ToggleUnderline, None)
            }
            Self::ToggleAlwaysOnTop => {
                KeyBinding::new(stroke("cmd-p", "ctrl-p"), ToggleAlwaysOnTop, None)
            }
            Self::FocusSearch => KeyBinding::new(stroke("cmd-f", "ctrl-f"), FocusSearch, None),
        }
    }

    /// 단축키에 등록한 문자를 현재 운영체제의 보조 키와 함께 표시합니다.
    pub(crate) fn label(self) -> String {
        label_for_key(&self.binding(SHORTCUT_OS))
    }
}

/// 창 단축키를 등록하고 macOS에서는 앱 메뉴와 종료 단축키를 연결합니다.
pub(crate) fn register(cx: &mut App) {
    cx.bind_keys(key_bindings());
    #[cfg(target_os = "macos")]
    {
        cx.bind_keys([macos_quit_binding()]);
        cx.set_menus([
            Menu::new("Sticky Memo").items([MenuItem::action("Sticky Memo 종료", QuitApp)])
        ]);
    }
}

#[cfg(any(target_os = "macos", test))]
fn macos_quit_binding() -> KeyBinding {
    KeyBinding::new("cmd-q", QuitApp, None)
}

/// 현재 운영체제의 로컬 단축키를 등록할 순서대로 반환합니다.
fn key_bindings() -> [KeyBinding; 8] {
    LocalShortcut::ALL.map(|shortcut| shortcut.binding(SHORTCUT_OS))
}

/// 등록된 키 조합을 현재 운영체제의 단축키 표기법으로 표시합니다.
fn label_for_key(binding: &KeyBinding) -> String {
    binding
        .keystrokes()
        .first()
        .map_or_default(|stroke| Kbd::format(stroke.inner()))
}

#[cfg(test)]
mod tests {
    use gpui_kit::Keystroke;

    use super::*;

    #[test]
    fn macos_command_q_quits_the_app() {
        let binding = macos_quit_binding();
        assert!(binding.action().partial_eq(&QuitApp));
        assert_eq!(binding.keystrokes().len(), 1);
        let stroke = binding.keystrokes()[0].inner();
        assert!(stroke.modifiers.platform);
        assert_eq!(stroke.key, "q");
        assert_eq!(
            stroke,
            &Keystroke::parse_with_os("cmd-q", OperatingSystem::Mac).unwrap()
        );
    }

    #[test]
    fn shortcuts_use_command_on_mac_and_control_on_windows() {
        for (shortcut, letter) in LocalShortcut::ALL
            .into_iter()
            .zip(['n', 'm', 'e', 'b', 'i', 'u', 'p', 'f'])
        {
            let key = format!("secondary-{letter}");
            let mac = Keystroke::parse_with_os(&key, OperatingSystem::Mac).unwrap();
            let windows = Keystroke::parse_with_os(&key, OperatingSystem::Windows).unwrap();
            assert!(mac.modifiers.platform && !mac.modifiers.control);
            assert!(windows.modifiers.control && !windows.modifiers.platform);
            assert_eq!(mac.key, windows.key);
            for (os, expected) in [
                (OperatingSystem::Mac, mac),
                (OperatingSystem::Windows, windows),
            ] {
                assert_eq!(shortcut.binding(os).keystrokes()[0].inner(), &expected);
            }
        }
    }

    #[test]
    fn editing_shortcuts_do_not_shadow_other_actions() {
        for os in [OperatingSystem::Mac, OperatingSystem::Windows] {
            let bindings = LocalShortcut::ALL.map(|shortcut| shortcut.binding(os));
            for (index, binding) in bindings.iter().enumerate() {
                let stroke = binding.keystrokes()[0].inner();
                assert!(
                    bindings[..index]
                        .iter()
                        .all(|other| { other.keystrokes()[0].inner() != stroke })
                );
            }
        }
    }

    #[test]
    fn shortcut_labels_match_registered_keys_and_actions() {
        let expected: [(LocalShortcut, char, &dyn gpui_kit::Action); 8] = [
            (LocalShortcut::NewNote, 'N', &NewStickyNote),
            (LocalShortcut::ShowNoteList, 'M', &ShowNoteList),
            (LocalShortcut::TogglePreview, 'E', &TogglePreview),
            (LocalShortcut::ToggleBold, 'B', &ToggleBold),
            (LocalShortcut::ToggleItalic, 'I', &ToggleItalic),
            (LocalShortcut::ToggleUnderline, 'U', &ToggleUnderline),
            (LocalShortcut::ToggleAlwaysOnTop, 'P', &ToggleAlwaysOnTop),
            (LocalShortcut::FocusSearch, 'F', &FocusSearch),
        ];
        for ((shortcut, letter, action), binding) in expected.into_iter().zip(key_bindings()) {
            assert!(binding.action().partial_eq(action));
            assert_eq!(binding.keystrokes().len(), 1);
            let stroke = binding.keystrokes()[0].inner();
            assert_eq!(stroke.key, letter.to_ascii_lowercase().to_string());
            assert!(!stroke.modifiers.shift);
            let modifier = if stroke.modifiers.platform {
                "⌘"
            } else {
                "Ctrl+"
            };
            assert_eq!(shortcut.label(), format!("{modifier}{letter}"));
        }
    }
}
