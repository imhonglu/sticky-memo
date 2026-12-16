//! 메모에 저장하는 색상 식별자와 사용자 지정 색상 프리셋의 검증 규칙을 정의합니다.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::color::StickyColor;
use crate::error::DomainError;

const CUSTOM_PREFIX: &str = "custom:";
const RGB_MASK: u32 = 0x00FF_FFFF;

/// 사용자 지정 색상 프리셋의 이름을 앞뒤 공백을 제외하고 최대 32자로 제한합니다.
pub const MAX_COLOR_PRESET_NAME_CHARS: usize = 32;

/// 이름이나 배경색이 바뀌어도 같은 색상 프리셋을 식별합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ColorPresetId(Uuid);

impl ColorPresetId {
    /// UUID v7으로 새 색상 프리셋 식별자를 생성합니다.
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }

    /// 저장된 UUID로 색상 프리셋 식별자를 복원합니다.
    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// 색상 프리셋을 식별하는 UUID를 반환합니다.
    pub const fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl Default for ColorPresetId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for ColorPresetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for ColorPresetId {
    type Err = DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(value)
            .map(Self)
            .map_err(|_| DomainError::InvalidColor(value.to_owned()))
    }
}

/// 메모의 내장 색상 또는 사용자 지정 색상 프리셋을 식별합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoteColor {
    /// 기존 소문자 색상 이름을 그대로 저장합니다.
    BuiltIn(StickyColor),
    /// 프리셋 식별자를 `custom:<uuid>` 형식으로 저장합니다.
    Custom(ColorPresetId),
}

impl NoteColor {
    /// 내장 색상이면 해당 색상을, 사용자 지정 색상이면 `None`을 반환합니다.
    pub const fn as_builtin(self) -> Option<StickyColor> {
        match self {
            Self::BuiltIn(color) => Some(color),
            Self::Custom(_) => None,
        }
    }

    /// 사용자 지정 색상이면 프리셋 식별자를, 내장 색상이면 `None`을 반환합니다.
    pub const fn as_custom(self) -> Option<ColorPresetId> {
        match self {
            Self::BuiltIn(_) => None,
            Self::Custom(id) => Some(id),
        }
    }

    /// 저장과 직렬화에 공통으로 사용하는 색상 문자열을 반환합니다.
    pub fn to_storage_string(self) -> String {
        match self {
            Self::BuiltIn(color) => color.as_str().to_owned(),
            Self::Custom(id) => format!("{CUSTOM_PREFIX}{id}"),
        }
    }
}

impl Default for NoteColor {
    fn default() -> Self {
        Self::BuiltIn(StickyColor::Yellow)
    }
}

impl From<StickyColor> for NoteColor {
    fn from(color: StickyColor) -> Self {
        Self::BuiltIn(color)
    }
}

impl From<ColorPresetId> for NoteColor {
    fn from(id: ColorPresetId) -> Self {
        Self::Custom(id)
    }
}

impl PartialEq<StickyColor> for NoteColor {
    fn eq(&self, other: &StickyColor) -> bool {
        self.as_builtin() == Some(*other)
    }
}

impl PartialEq<NoteColor> for StickyColor {
    fn eq(&self, other: &NoteColor) -> bool {
        other == self
    }
}

impl fmt::Display for NoteColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BuiltIn(color) => f.write_str(color.as_str()),
            Self::Custom(id) => write!(f, "{CUSTOM_PREFIX}{id}"),
        }
    }
}

impl FromStr for NoteColor {
    type Err = DomainError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        if let Some(value) = raw.strip_prefix(CUSTOM_PREFIX) {
            Uuid::parse_str(value)
                .map(|uuid| Self::Custom(ColorPresetId::from_uuid(uuid)))
                .map_err(|_| DomainError::InvalidColor(raw.to_owned()))
        } else {
            raw.parse().map(Self::BuiltIn)
        }
    }
}

impl Serialize for NoteColor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for NoteColor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(de::Error::custom)
    }
}

/// 사용자 지정 색상 프리셋의 이름을 검증할 때 발생하는 오류를 구분합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ColorPresetError {
    /// 앞뒤 공백을 제거한 뒤 이름이 비어 있습니다.
    #[error("색상 프리셋 이름을 입력해 주세요.")]
    EmptyName,
    /// 이름의 문자 수가 [`MAX_COLOR_PRESET_NAME_CHARS`]를 초과합니다.
    #[error("색상 프리셋 이름은 {MAX_COLOR_PRESET_NAME_CHARS}자까지 입력할 수 있습니다.")]
    NameTooLong,
    /// 이름에 줄바꿈 등 제어 문자가 남아 있습니다.
    #[error("색상 프리셋 이름에 제어 문자를 사용할 수 없습니다.")]
    InvalidNameControlChars,
}

/// 사용자 지정 색상 프리셋의 이름과 배경색, 표시 순서, 생성 정보를 보관합니다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomColorPreset {
    /// 메모가 이 프리셋을 참조할 때 사용하는 식별자입니다.
    pub id: ColorPresetId,
    /// 앞뒤 공백을 제거한 프리셋 이름입니다.
    pub name: String,
    /// 배경색을 24비트 sRGB 값(`0xRRGGBB`)으로 보관합니다.
    pub background_rgb: u32,
    /// 프리셋 목록에서의 정렬 순서를 지정합니다.
    pub sort_order: i32,
    /// 프리셋을 처음 생성한 시각을 기록합니다.
    pub created_at: OffsetDateTime,
}

impl CustomColorPreset {
    /// 이름의 앞뒤 공백을 제거하고 유니코드 문자 단위로 길이를 검사합니다.
    ///
    /// # Errors
    ///
    /// 빈 이름은 [`ColorPresetError::EmptyName`], 제어 문자가 남은 이름은
    /// [`ColorPresetError::InvalidNameControlChars`], 길이 제한을 초과한 이름은
    /// [`ColorPresetError::NameTooLong`]을 반환합니다.
    pub fn normalize_name(raw: &str) -> Result<String, ColorPresetError> {
        let name = raw.trim();
        if name.is_empty() {
            return Err(ColorPresetError::EmptyName);
        }
        if name.chars().any(char::is_control) {
            return Err(ColorPresetError::InvalidNameControlChars);
        }
        if name.chars().count() > MAX_COLOR_PRESET_NAME_CHARS {
            return Err(ColorPresetError::NameTooLong);
        }
        Ok(name.to_owned())
    }

    /// 새 식별자를 발급하고 배경색의 하위 24비트로 프리셋을 생성합니다.
    ///
    /// # Examples
    ///
    /// ```
    /// # use sticky_memo_domain::{CustomColorPreset, Note};
    /// # let now = time::OffsetDateTime::UNIX_EPOCH;
    /// let preset = CustomColorPreset::new("바다", 0x12_34_AB, 0, now)?;
    /// let note = Note::new("여행 일정", preset.id, now);
    /// assert_eq!(note.color.as_custom(), Some(preset.id));
    /// assert_eq!(preset.hex(), "#1234AB");
    /// # Ok::<(), sticky_memo_domain::ColorPresetError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// 이름이 유효하지 않으면 [`Self::normalize_name`]의 오류를 반환합니다.
    pub fn new(
        name: &str,
        background_rgb: u32,
        sort_order: i32,
        now: OffsetDateTime,
    ) -> Result<Self, ColorPresetError> {
        Self::with_id(ColorPresetId::new(), name, background_rgb, sort_order, now)
    }

    /// 지정한 식별자와 생성 시각을 유지하고 배경색의 하위 24비트로 프리셋을 복원합니다.
    ///
    /// # Errors
    ///
    /// 이름이 유효하지 않으면 [`Self::normalize_name`]의 오류를 반환합니다.
    pub fn with_id(
        id: ColorPresetId,
        name: &str,
        background_rgb: u32,
        sort_order: i32,
        created_at: OffsetDateTime,
    ) -> Result<Self, ColorPresetError> {
        Ok(Self {
            id,
            name: Self::normalize_name(name)?,
            background_rgb: background_rgb & RGB_MASK,
            sort_order,
            created_at,
        })
    }

    /// 하위 24비트를 대문자 16진수 `#RRGGBB` 형식으로 반환합니다.
    pub fn format_rgb_hex(rgb: u32) -> String {
        format!("#{:06X}", rgb & RGB_MASK)
    }

    /// 앞뒤 공백과 선택적 `#`을 제외한 값이 ASCII 16진수 여섯 자리이면 배경색으로 변환합니다.
    pub fn parse_rgb_hex(raw: &str) -> Option<u32> {
        let trimmed = raw.trim();
        let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(digits, 16).ok()
    }

    /// 프리셋 배경색을 `#RRGGBB` 형식으로 반환합니다.
    pub fn hex(&self) -> String {
        Self::format_rgb_hex(self.background_rgb)
    }
}

#[cfg(test)]
mod tests {
    use serde::de::value::{Error, StrDeserializer};

    use super::*;

    fn assert_color_round_trip(color: NoteColor, expected: &str) {
        assert_eq!(color.to_storage_string(), expected);
        assert_eq!(color.to_string(), expected);
        assert_eq!(expected.parse(), Ok(color));
        let serialized = fmt::from_fn(|f| color.serialize(f)).to_string();
        assert_eq!(serialized, expected);
        let deserializer = StrDeserializer::<Error>::new(&serialized);
        assert_eq!(NoteColor::deserialize(deserializer).unwrap(), color);
    }

    #[test]
    fn preset_id_round_trips_as_uuid_v7() {
        let id = ColorPresetId::default();
        assert_eq!(id.as_uuid().get_version_num(), 7);
        assert_eq!(ColorPresetId::from_uuid(id.as_uuid()), id);
        assert_eq!(id.to_string().parse(), Ok(id));
        assert_eq!(
            "invalid".parse::<ColorPresetId>(),
            Err(DomainError::InvalidColor("invalid".into()))
        );
    }

    #[test]
    fn built_in_colors_keep_their_storage_names_and_equality() {
        assert_eq!(NoteColor::default(), StickyColor::Yellow);
        for builtin in StickyColor::ALL {
            let color = NoteColor::from(builtin);
            assert_eq!(color, builtin);
            assert_eq!(builtin, color);
            assert_eq!(color.as_builtin(), Some(builtin));
            assert_eq!(color.as_custom(), None);
            assert_color_round_trip(color, builtin.as_str());
        }
        assert_ne!(NoteColor::from(StickyColor::Mint), StickyColor::Sky);
    }

    #[test]
    fn custom_colors_round_trip_with_prefix() {
        let id = ColorPresetId::new();
        let color = NoteColor::from(id);
        assert_eq!(color.as_builtin(), None);
        assert_eq!(color.as_custom(), Some(id));
        assert_ne!(color, StickyColor::Mint);
        assert_ne!(StickyColor::Mint, color);
        assert_color_round_trip(color, &format!("custom:{id}"));
    }

    #[test]
    fn invalid_colors_preserve_the_entire_input() {
        for raw in [
            "",
            "Mint",
            " mint",
            "purple",
            "custom:",
            "custom:mint",
            "00000000-0000-0000-0000-000000000000",
            "Custom:00000000-0000-0000-0000-000000000000",
        ] {
            assert_eq!(
                raw.parse::<NoteColor>(),
                Err(DomainError::InvalidColor(raw.to_owned()))
            );
            assert!(NoteColor::deserialize(StrDeserializer::<Error>::new(raw)).is_err());
        }
    }

    #[test]
    fn names_are_validated_after_trimming() {
        for raw in ["", " \n\t　"] {
            assert_eq!(
                CustomColorPreset::normalize_name(raw),
                Err(ColorPresetError::EmptyName)
            );
        }
        for raw in ["연\n보라", "연\t보라", "보라\0"] {
            assert_eq!(
                CustomColorPreset::normalize_name(raw),
                Err(ColorPresetError::InvalidNameControlChars)
            );
        }
        let name = "가".repeat(32);
        assert_eq!(
            CustomColorPreset::normalize_name(&format!("\t{name} ")),
            Ok(name)
        );
        assert_eq!(
            CustomColorPreset::normalize_name(&"가".repeat(33)),
            Err(ColorPresetError::NameTooLong)
        );
    }

    #[test]
    fn constructors_normalize_names_and_mask_the_high_byte() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let preset = CustomColorPreset::new("  바다  ", 0xFF00_12AB, -1, now).unwrap();
        assert_eq!(preset.name, "바다");
        assert_eq!(preset.background_rgb, 0x00_12_AB);
        assert_eq!(preset.hex(), "#0012AB");
        assert_eq!(preset.sort_order, -1);
        assert_eq!(preset.created_at, now);
        assert_eq!(
            CustomColorPreset::with_id(preset.id, "바다", 0x00_12_AB, -1, now),
            Ok(preset)
        );
        assert_eq!(
            CustomColorPreset::new(" ", 0, 0, now),
            Err(ColorPresetError::EmptyName)
        );
    }

    #[test]
    fn rgb_hex_round_trips_as_six_uppercase_digits() {
        for raw in [" #00aBcD ", "00ABCD", "#00abcd", "00abcd\n"] {
            assert_eq!(CustomColorPreset::parse_rgb_hex(raw), Some(0x00_AB_CD));
        }
        for rgb in [0, 0x00_AB_CD, 0xFF_FF_FF] {
            let hex = CustomColorPreset::format_rgb_hex(rgb);
            assert_eq!(CustomColorPreset::parse_rgb_hex(&hex), Some(rgb));
        }
        assert_eq!(CustomColorPreset::format_rgb_hex(0xAB00_ABCD), "#00ABCD");
    }

    #[test]
    fn rgb_hex_rejects_wrong_length_and_non_hex_digits() {
        for raw in [
            "", "#abc", "12345", "#1234567", "ff123456", "##123456", "00zz00", "+12345", "12 456",
            "가123",
        ] {
            assert_eq!(CustomColorPreset::parse_rgb_hex(raw), None, "{raw}");
        }
    }
}
