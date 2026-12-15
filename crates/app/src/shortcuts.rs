//! 앱 내부 단축키의 GPUI 액션과 화면 표시를 함께 관리합니다.

use gpui_kit::{KeyBinding, OperatingSystem, component::kbd::Kbd};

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

impl LocalShortcut {
    const ALL: [Self; 4] = [
        Self::NewNote,
        Self::TogglePreview,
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
            Self::TogglePreview => KeyBinding::new(stroke("cmd-e", "ctrl-e"), TogglePreview, None),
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

/// 현재 운영체제의 로컬 단축키를 등록할 순서대로 반환합니다.
pub(crate) fn key_bindings() -> [KeyBinding; 4] {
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
    fn shortcuts_use_command_on_mac_and_control_on_windows() {
        for (shortcut, letter) in LocalShortcut::ALL.into_iter().zip(['n', 'e', 'p', 'f']) {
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
