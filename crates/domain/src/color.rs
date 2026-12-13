use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StickyColor {
    #[default]
    Yellow,
    Mint,
    Sky,
    Lavender,
    Rose,
    Graphite,
}

/// 각 필드는 알파 채널이 없는 0xRRGGBB 값이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickyPalette {
    pub background: u32,
    pub header: u32,
    pub border: u32,
    pub text: u32,
    pub muted_text: u32,
    pub swatch: u32,
}

impl StickyColor {
    pub const ALL: [Self; 6] = [
        Self::Yellow,
        Self::Mint,
        Self::Sky,
        Self::Lavender,
        Self::Rose,
        Self::Graphite,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Yellow => "yellow",
            Self::Mint => "mint",
            Self::Sky => "sky",
            Self::Lavender => "lavender",
            Self::Rose => "rose",
            Self::Graphite => "graphite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Yellow => "노랑",
            Self::Mint => "민트",
            Self::Sky => "하늘",
            Self::Lavender => "라벤더",
            Self::Rose => "로즈",
            Self::Graphite => "그래파이트",
        }
    }

    pub const fn palette(self) -> StickyPalette {
        match self {
            Self::Yellow => StickyPalette {
                background: 0xFE_F3_C7,
                header: 0xFD_E6_8A,
                border: 0xE5_BD_52,
                text: 0x42_20_06,
                muted_text: 0x78_53_19,
                swatch: 0xFA_CC_15,
            },
            Self::Mint => StickyPalette {
                background: 0xD1_FA_E5,
                header: 0xA7_F3_D0,
                border: 0x6E_D7_B1,
                text: 0x02_2C_22,
                muted_text: 0x11_61_49,
                swatch: 0x34_D3_99,
            },
            Self::Sky => StickyPalette {
                background: 0xE0_F2_FE,
                header: 0xBA_E6_FD,
                border: 0x7D_D3_FC,
                text: 0x08_2F_49,
                muted_text: 0x07_59_85,
                swatch: 0x38_BD_F8,
            },
            Self::Lavender => StickyPalette {
                background: 0xED_E9_FE,
                header: 0xDD_D6_FE,
                border: 0xC4_B5_FD,
                text: 0x2E_10_65,
                muted_text: 0x5B_43_8A,
                swatch: 0xA7_8B_FA,
            },
            Self::Rose => StickyPalette {
                background: 0xFF_E4_E6,
                header: 0xFE_CD_D3,
                border: 0xFD_A4_AF,
                text: 0x4C_05_19,
                muted_text: 0x92_33_49,
                swatch: 0xFB_71_85,
            },
            Self::Graphite => StickyPalette {
                background: 0x27_27_2A,
                header: 0x3F_3F_46,
                border: 0x52_52_5B,
                text: 0xFA_FA_FA,
                muted_text: 0xD4_D4_D8,
                swatch: 0x52_52_5B,
            },
        }
    }
}

impl FromStr for StickyColor {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|color| color.as_str() == value)
            .ok_or_else(|| DomainError::InvalidColor(value.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_round_trip_and_have_distinct_text_and_background() {
        assert_eq!(StickyColor::default(), StickyColor::Yellow);
        for color in StickyColor::ALL {
            assert_eq!(color.as_str().parse(), Ok(color));
            let palette = color.palette();
            assert_ne!(palette.text, palette.background);
        }
    }

    #[test]
    fn unknown_color_preserves_input() {
        assert_eq!(
            "보라".parse::<StickyColor>(),
            Err(DomainError::InvalidColor("보라".into()))
        );
    }
}
