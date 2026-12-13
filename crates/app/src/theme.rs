use gpui_kit::{Hsla, rgb};
use sticky_memo_domain::StickyColor;

pub struct StickyThemeColors {
    pub background: Hsla,
    pub header: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub muted_text: Hsla,
    pub swatch: Hsla,
}

pub fn sticky_theme(color: StickyColor) -> StickyThemeColors {
    let palette = color.palette();
    StickyThemeColors {
        background: rgb(palette.background).into(),
        header: rgb(palette.header).into(),
        border: rgb(palette.border).into(),
        text: rgb(palette.text).into(),
        muted_text: rgb(palette.muted_text).into(),
        swatch: rgb(palette.swatch).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_have_valid_channels_and_distinct_text() {
        for color in StickyColor::ALL {
            let t = sticky_theme(color);
            assert_ne!(t.background, t.text);
            for c in [
                t.background,
                t.header,
                t.border,
                t.text,
                t.muted_text,
                t.swatch,
            ] {
                assert!(
                    [c.h, c.s, c.l, c.a]
                        .into_iter()
                        .all(|v| (0.0..=1.0).contains(&v))
                );
            }
        }
    }
}
