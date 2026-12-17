use std::borrow::Cow;

use gpui_kit::{
    AssetSource, SharedString,
    assets::{Assets, icon_assets},
};

icon_assets!(
    ExtraIcons,
    [Pin, PinOff, Pencil, Trash, ListChecks, LayoutList, ImageOff]
);

/// 앱 전용 아이콘과 GPUI 기본 에셋을 함께 제공합니다.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        let mut paths = ExtraIcons.list(path)?;
        paths.extend(Assets.list(path)?);
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::assets::IconName;

    use super::*;

    #[test]
    fn loads_toolbar_and_default_icons() {
        for icon in [
            IconName::Pin,
            IconName::PinOff,
            IconName::Pencil,
            IconName::Trash,
            IconName::ListChecks,
            IconName::LayoutList,
            IconName::ImageOff,
            IconName::Settings,
            IconName::Plus,
            IconName::Search,
            IconName::Eye,
            IconName::Palette,
            IconName::Check,
        ] {
            let path = icon.path();
            let data = AppAssets
                .load(&path)
                .expect("아이콘 에셋을 읽을 수 없습니다")
                .expect("도구 모음 또는 기본 아이콘 에셋이 누락되었습니다");
            assert!(data.windows(4).any(|part| part == b"<svg"), "{path}");
        }
    }
}
