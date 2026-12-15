//! 메모 색상과 저장에 사용하는 소문자 식별자 사이의 변환을 정의합니다.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::error::DomainError;

/// 메모 색상을 식별하며 직렬화와 문자열 변환에 같은 소문자 이름을 사용합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StickyColor {
    /// 기본 색상인 노랑을 `yellow`로 저장합니다.
    #[default]
    Yellow,
    /// 민트를 `mint`로 저장합니다.
    Mint,
    /// 하늘색을 `sky`로 저장합니다.
    Sky,
    /// 라벤더를 `lavender`로 저장합니다.
    Lavender,
    /// 로즈를 `rose`로 저장합니다.
    Rose,
    /// 그래파이트를 `graphite`로 저장합니다.
    Graphite,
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

    /// [`FromStr`]로 다시 읽을 수 있는 소문자 식별자를 반환합니다.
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
}

impl fmt::Display for StickyColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for StickyColor {
    type Err = DomainError;

    /// 대소문자와 공백을 구분하여 저장된 색상 식별자를 해석합니다.
    ///
    /// # Errors
    ///
    /// [`Self::as_str`]이 반환하는 이름과 일치하지 않으면 [`DomainError::InvalidColor`]를 반환합니다.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|color| color.as_str() == value)
            .ok_or_else(|| DomainError::InvalidColor(value.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use serde::de::value::{Error, StrDeserializer};

    use super::*;

    #[test]
    fn color_identifiers_round_trip() {
        let identifiers = [
            (StickyColor::Yellow, "yellow"),
            (StickyColor::Mint, "mint"),
            (StickyColor::Sky, "sky"),
            (StickyColor::Lavender, "lavender"),
            (StickyColor::Rose, "rose"),
            (StickyColor::Graphite, "graphite"),
        ];
        assert_eq!(StickyColor::default(), StickyColor::Yellow);
        assert_eq!(StickyColor::ALL, identifiers.map(|(color, _)| color));
        for (color, name) in identifiers {
            assert_eq!(color.as_str(), name);
            assert_eq!(color.to_string(), name);
            assert_eq!(name.parse(), Ok(color));
        }
    }

    #[test]
    fn serde_round_trips_lowercase_identifiers() {
        for color in StickyColor::ALL {
            let name = fmt::from_fn(|f| color.serialize(f)).to_string();
            assert_eq!(name, color.as_str());
            let deserializer = StrDeserializer::<Error>::new(&name);
            assert_eq!(StickyColor::deserialize(deserializer).unwrap(), color);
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
