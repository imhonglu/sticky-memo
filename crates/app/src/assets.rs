use std::borrow::Cow;

use gpui_kit::{
    AssetSource, SharedString,
    assets::{Assets, icon_assets},
};

icon_assets!(ExtraIcons, [Pin, PinOff, Pencil, Trash, ListChecks, Power]);

pub struct AppAssets;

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
    use super::*;
    use gpui_kit::assets::IconName;

    #[test]
    fn loads_toolbar_and_default_icons() {
        for icon in [
            IconName::Pin,
            IconName::PinOff,
            IconName::Pencil,
            IconName::Trash,
            IconName::ListChecks,
            IconName::Power,
            IconName::Plus,
            IconName::Search,
            IconName::Eye,
            IconName::Palette,
            IconName::Check,
        ] {
            let path = icon.path();
            let data = AppAssets.load(&path).unwrap().unwrap();
            assert!(data.windows(4).any(|part| part == b"<svg"), "{path}");
        }
    }
}
