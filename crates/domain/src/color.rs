use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::DomainError;

/// 메모에 적용할 수 있는 색상을 정의합니다.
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

/// 메모의 각 요소에 사용할 색상을 알파 채널이 없는 `0xRRGGBB` 값으로 정의합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StickyPalette {
    pub background: u32,
    pub header: u32,
    pub border: u32,
    pub text: u32,
    pub muted_text: u32,
    pub swatch: u32,
}

impl StickyColor {
    /// 선택 가능한 모든 색상을 표시 순서대로 제공합니다.
    pub const ALL: [Self; 6] = [
        Self::Yellow,
        Self::Mint,
        Self::Sky,
        Self::Lavender,
        Self::Rose,
        Self::Graphite,
    ];

    /// 저장에 사용하는 색상 이름을 반환합니다.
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

    /// 화면에 표시할 한국어 색상 이름을 반환합니다.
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

    /// 어두운 배경을 사용하는지 확인합니다.
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Graphite)
    }

    /// 이 색상에 대응하는 메모 팔레트를 반환합니다.
    pub const fn palette(self) -> StickyPalette {
        match self {
            Self::Yellow => StickyPalette {
                background: 0xFF_F7_D1,
                header: 0xFF_F0_B3,
                border: 0xEB_DA_8E,
                text: 0x2B_23_0A,
                // https://rust-lang.github.io/rust-clippy/master/index.html#mistyped_literal_suffixes
                #[expect(
                    clippy::mistyped_literal_suffixes,
                    reason = "_32는 RGB의 파란색 채널 값이므로 채널별 구분을 유지합니다."
                )]
                muted_text: 0x76_65_32,
                swatch: 0xF3_C9_4E,
            },
            Self::Mint => StickyPalette {
                background: 0xE6_F8_E8,
                header: 0xD2_F1_D6,
                border: 0xB3_DF_B9,
                text: 0x10_2A_18,
                muted_text: 0x3D_6B_4A,
                swatch: 0x5E_C5_76,
            },
            Self::Sky => StickyPalette {
                background: 0xE5_F3_FF,
                header: 0xCF_E8_FF,
                border: 0xAE_D4_F5,
                text: 0x0F_26_3A,
                muted_text: 0x3D_64_85,
                swatch: 0x5B_AE_F5,
            },
            Self::Lavender => StickyPalette {
                background: 0xF2_EA_FF,
                header: 0xE5_D6_FF,
                border: 0xCE_BA_F2,
                text: 0x25_16_42,
                muted_text: 0x5F_4B_85,
                swatch: 0xA6_85_F5,
            },
            Self::Rose => StickyPalette {
                background: 0xFD_E8_EF,
                header: 0xFA_D4_E1,
                border: 0xEB_B5_C8,
                text: 0x3A_12_21,
                muted_text: 0x80_45_5B,
                swatch: 0xF0_78_A3,
            },
            Self::Graphite => StickyPalette {
                background: 0x2C_2C_2E,
                header: 0x24_24_26,
                border: 0x3E_3E_42,
                text: 0xF4_F4_F5,
                muted_text: 0xA1_A1_AA,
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
    fn only_graphite_is_dark() {
        for color in StickyColor::ALL {
            assert_eq!(color.is_dark(), color == StickyColor::Graphite, "{color:?}");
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
