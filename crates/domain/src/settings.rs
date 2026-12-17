//! 앱 전체에 적용할 본문 글꼴과 크기 설정을 정의합니다.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// 본문 글자 크기와 행간을 함께 선택하는 네 단계의 프리셋입니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum BodyFontSize {
    /// 글자 크기 13px와 행간 20px를 사용합니다.
    Small,
    /// 기본 글자 크기 14px와 행간 22px를 사용합니다.
    #[default]
    Medium,
    /// 글자 크기 16px와 행간 26px를 사용합니다.
    Large,
    /// 글자 크기 18px와 행간 28px를 사용합니다.
    ExtraLarge,
}

impl BodyFontSize {
    /// 선택 가능한 크기를 작은 순서대로 제공합니다.
    pub const ALL: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::ExtraLarge];

    /// 본문 글자 크기를 픽셀 단위로 반환합니다.
    pub const fn px(self) -> f32 {
        match self {
            Self::Small => 13.0,
            Self::Medium => 14.0,
            Self::Large => 16.0,
            Self::ExtraLarge => 18.0,
        }
    }

    /// 본문 행간을 픽셀 단위로 반환합니다.
    pub const fn line_height(self) -> f32 {
        match self {
            Self::Small => 20.0,
            Self::Medium => 22.0,
            Self::Large => 26.0,
            Self::ExtraLarge => 28.0,
        }
    }

    /// [`FromStr`]로 다시 읽을 수 있는 저장용 식별자를 반환합니다.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Small => "13",
            Self::Medium => "14",
            Self::Large => "16",
            Self::ExtraLarge => "18",
        }
    }

    /// 설정에서 표시할 크기 이름을 반환합니다.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Small => "작게",
            Self::Medium => "기본",
            Self::Large => "크게",
            Self::ExtraLarge => "아주 크게",
        }
    }

    /// 기본 크기인 [`Self::Medium`]에 대한 배율을 반환합니다.
    pub fn scale_ratio(self) -> f32 {
        self.px() / Self::Medium.px()
    }

    /// 한 단계 작은 크기를 반환하며 최솟값에서는 같은 크기를 유지합니다.
    #[must_use]
    pub const fn smaller(self) -> Self {
        match self {
            Self::Small | Self::Medium => Self::Small,
            Self::Large => Self::Medium,
            Self::ExtraLarge => Self::Large,
        }
    }

    /// 한 단계 큰 크기를 반환하며 최댓값에서는 같은 크기를 유지합니다.
    #[must_use]
    pub const fn larger(self) -> Self {
        match self {
            Self::Small => Self::Medium,
            Self::Medium => Self::Large,
            Self::Large | Self::ExtraLarge => Self::ExtraLarge,
        }
    }
}

impl fmt::Display for BodyFontSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 저장된 식별자가 지원하는 본문 글자 크기와 일치하지 않음을 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("지원하지 않는 본문 글자 크기입니다.")]
pub struct ParseBodyFontSizeError;

impl FromStr for BodyFontSize {
    type Err = ParseBodyFontSizeError;

    /// 저장용 식별자를 본문 글자 크기로 변환합니다.
    ///
    /// # Errors
    ///
    /// [`Self::as_str`]의 반환값과 일치하지 않으면 [`ParseBodyFontSizeError`]를 반환합니다.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|size| size.as_str() == value)
            .ok_or(ParseBodyFontSizeError)
    }
}

/// 모든 메모에 적용하는 본문 설정으로, 기본값은 시스템 글꼴과 [`BodyFontSize::Medium`]입니다.
///
/// # Examples
///
/// ```rust
/// use sticky_memo_domain::{AppSettings, BodyFontSize};
///
/// let settings = AppSettings::default()
///     .with_body_font_family(Some("  맑은 고딕  "))
///     .with_body_font_size(BodyFontSize::Large);
/// assert_eq!(settings.body_font_family.as_deref(), Some("맑은 고딕"));
/// assert_eq!(settings.body_font_size.as_str(), "16");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppSettings {
    /// 본문 글꼴 이름이며 `None`이면 시스템 기본 글꼴을 사용합니다.
    pub body_font_family: Option<String>,
    /// 본문에 적용할 글자 크기와 행간을 지정합니다.
    pub body_font_size: BodyFontSize,
}

impl AppSettings {
    /// 글꼴 이름의 앞뒤 공백을 제거하고, 비어 있거나 제어 문자가 있거나 128자를 넘으면 `None`을 반환합니다.
    pub fn normalize_font_family(family: Option<&str>) -> Option<String> {
        let family = family?.trim();
        if family.is_empty() || family.chars().count() > 128 || family.contains(char::is_control) {
            return None;
        }
        Some(family.to_owned())
    }

    /// [`Self::normalize_font_family`]로 정규화한 글꼴 이름을 적용합니다.
    #[must_use]
    pub fn with_body_font_family(mut self, family: Option<&str>) -> Self {
        self.body_font_family = Self::normalize_font_family(family);
        self
    }

    /// 본문 글자 크기와 행간을 함께 변경합니다.
    #[must_use]
    pub fn with_body_font_size(mut self, size: BodyFontSize) -> Self {
        self.body_font_size = size;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_use_expected_sizes_and_even_line_heights() {
        assert_eq!(BodyFontSize::default(), BodyFontSize::Medium);
        assert_eq!(BodyFontSize::Medium.scale_ratio(), 1.0);
        assert!(BodyFontSize::Small.scale_ratio() < 1.0);
        assert!(BodyFontSize::Large.scale_ratio() > 1.0);

        for [smaller, larger] in BodyFontSize::ALL.array_windows() {
            assert!(smaller.px() < larger.px());
            assert!(smaller.line_height() < larger.line_height());
            assert!(smaller.scale_ratio() < larger.scale_ratio());
        }

        let mut labels = std::collections::HashSet::new();
        for size in BodyFontSize::ALL {
            assert!(size.px() >= 12.0);
            assert!(size.line_height() > size.px());
            assert_eq!(size.line_height() % 2.0, 0.0);
            let label = size.label().trim();
            assert_ne!(label, "");
            assert!(labels.insert(label));
        }
    }

    #[test]
    fn size_steps_saturate_at_both_ends() {
        for [smaller, larger] in BodyFontSize::ALL.array_windows() {
            assert_eq!(smaller.larger(), *larger);
            assert_eq!(larger.smaller(), *smaller);
        }
        assert_eq!(BodyFontSize::Small.smaller(), BodyFontSize::Small);
        assert_eq!(BodyFontSize::ExtraLarge.larger(), BodyFontSize::ExtraLarge);
    }

    #[test]
    fn size_identifiers_round_trip_and_reject_unknown_values() {
        for (size, key) in BodyFontSize::ALL.into_iter().zip(["13", "14", "16", "18"]) {
            assert_eq!(size.as_str(), key);
            assert_eq!(size.to_string(), key);
            assert_eq!(key.parse(), Ok(size));
        }
        for invalid in ["", "15", "14px", " 14", "기본"] {
            assert_eq!(invalid.parse::<BodyFontSize>(), Err(ParseBodyFontSizeError));
        }
    }

    #[test]
    fn font_family_trims_whitespace_and_rejects_control_characters() {
        assert_eq!(AppSettings::normalize_font_family(None), None);
        for invalid in ["", "  \t ", "가\n나", "가\0나", "가\u{7f}나"] {
            assert_eq!(AppSettings::normalize_font_family(Some(invalid)), None);
        }
        assert_eq!(
            AppSettings::normalize_font_family(Some("\t 맑은 고딕 \n")).as_deref(),
            Some("맑은 고딕")
        );
    }

    #[test]
    fn font_family_limit_counts_characters_after_trimming() {
        let limit = "가".repeat(128);
        assert_eq!(
            AppSettings::normalize_font_family(Some(&format!(" {limit} "))),
            Some(limit)
        );
        assert_eq!(
            AppSettings::normalize_font_family(Some(&"가".repeat(129))),
            None
        );
    }
}
