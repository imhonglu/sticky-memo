//! 앱 내부 단축키의 GPUI 액션과 화면 표시를 함께 관리합니다.

use gpui_kit::{KeyBinding, OperatingSystem};

gpui_kit::actions!(
    sticky_memo,
    [NewStickyNote, TogglePreview, ToggleAlwaysOnTop, FocusSearch]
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
    TogglePreview,
    ToggleAlwaysOnTop,
    FocusSearch,
}

struct ShortcutKey {
    letter: char,
    mac: &'static str,
    windows: &'static str,
}

impl LocalShortcut {
    const ALL: [Self; 4] = [
        Self::NewNote,
        Self::TogglePreview,
        Self::ToggleAlwaysOnTop,
        Self::FocusSearch,
    ];

    fn key(self) -> ShortcutKey {
        // KeyBinding::new는 명시적인 보조 키가 포함된 정적 문자열만 받으므로 빌드 시 조합합니다.
        macro_rules! key {
            ($letter:literal) => {
                ShortcutKey {
                    letter: $letter.to_ascii_uppercase(),
                    mac: concat!("cmd-", $letter),
                    windows: concat!("ctrl-", $letter),
                }
            };
        }

        match self {
            Self::NewNote => key!('n'),
            Self::TogglePreview => key!('e'),
            Self::ToggleAlwaysOnTop => key!('p'),
            Self::FocusSearch => key!('f'),
        }
    }

    fn binding(self, os: OperatingSystem) -> KeyBinding {
        let key = self.key();
        let stroke = if os == OperatingSystem::Mac {
            key.mac
        } else {
            key.windows
        };
        match self {
            Self::NewNote => KeyBinding::new(stroke, NewStickyNote, None),
            Self::TogglePreview => KeyBinding::new(stroke, TogglePreview, None),
            Self::ToggleAlwaysOnTop => KeyBinding::new(stroke, ToggleAlwaysOnTop, None),
            Self::FocusSearch => KeyBinding::new(stroke, FocusSearch, None),
        }
    }

    /// 단축키에 등록한 문자를 현재 운영체제의 보조 키와 함께 표시합니다.
    pub(crate) fn label(self) -> String {
        label_for_key(self.key().letter)
    }
}

/// 현재 운영체제의 로컬 단축키를 등록할 순서대로 반환합니다.
pub(crate) fn key_bindings() -> [KeyBinding; 4] {
    LocalShortcut::ALL.map(|shortcut| shortcut.binding(SHORTCUT_OS))
}

/// 지정한 키 문자를 현재 운영체제의 단축키 표기법으로 표시합니다.
pub(crate) fn label_for_key(key: char) -> String {
    if SHORTCUT_OS == OperatingSystem::Mac {
        format!("⌘{key}")
    } else {
        format!("Ctrl+{key}")
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::Keystroke;

    use super::*;

    #[test]
    fn shortcuts_use_command_on_mac_and_control_on_windows() {
        for shortcut in LocalShortcut::ALL {
            let key = format!("secondary-{}", shortcut.key().letter.to_ascii_lowercase());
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
    fn shortcut_labels_match_registered_keys_and_actions() {
        let expected: [(LocalShortcut, char, &dyn gpui_kit::Action); 4] = [
            (LocalShortcut::NewNote, 'N', &NewStickyNote),
            (LocalShortcut::TogglePreview, 'E', &TogglePreview),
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
