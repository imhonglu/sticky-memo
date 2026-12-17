//! 시스템 글꼴을 본문에 사용할 추천 글꼴과 기타 글꼴로 분류합니다.

use std::collections::BTreeMap;

pub(crate) const SYSTEM_DEFAULT_FONT_LABEL: &str = "시스템 기본";
pub(crate) const FONT_PREVIEW_SAMPLE: &str = "Abc 123 가나다 — 메모 미리보기";

const CURATED_FONTS: &[&str] = &[
    "Malgun Gothic",
    "맑은 고딕",
    "Pretendard",
    "Pretendard Variable",
    "Noto Sans KR",
    "NanumGothic",
    "나눔고딕",
    "NanumSquare",
    "IBM Plex Sans KR",
    "Apple SD Gothic Neo",
    "SUIT",
    "Wanted Sans",
    "Spoqa Han Sans Neo",
    "Gowun Batang",
    "NanumMyeongjo",
    "나눔명조",
    "D2Coding",
    "JetBrains Mono",
    "Cascadia Code",
    "Consolas",
    "SF Mono",
    "Inter",
    "Segoe UI",
];

/// 세로쓰기용·시스템 내부용 글꼴과 기호·이모지 전용 글꼴을 제외합니다.
pub(crate) fn is_excluded_font_name(name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || name.starts_with(['@', '.']) {
        return true;
    }
    let name = name.to_ascii_lowercase();
    name.starts_with("wingdings")
        || name.starts_with("webdings")
        || name.starts_with("bookshelf symbol")
        || matches!(
            name.as_str(),
            "symbol"
                | "marlett"
                | "segoe mdl2 assets"
                | "segoe fluent icons"
                | "segoe ui symbol"
                | "zapf dingbats"
                | "apple symbols"
                | "noto color emoji"
                | "apple color emoji"
                | "segoe ui emoji"
                | "lastresort"
                | "mt extra"
                | "hololens mdl2 assets"
                | "ms outlook"
                | "ms reference specialty"
        )
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FontCatalog {
    recommended: Vec<String>,
    others: Vec<String>,
}

impl FontCatalog {
    /// 같은 이름은 처음 발견한 표기를 유지하고 추천 순서와 사전순으로 나눕니다.
    pub(crate) fn from_system_fonts(fonts: impl IntoIterator<Item = String>) -> Self {
        let mut families = BTreeMap::new();
        for font in fonts {
            let name = font.trim();
            if !is_excluded_font_name(name) {
                families
                    .entry(name.to_lowercase())
                    .or_insert_with(|| name.to_owned());
            }
        }
        let recommended = CURATED_FONTS
            .iter()
            .filter_map(|name| families.remove(&name.to_lowercase()))
            .collect();
        Self {
            recommended,
            others: families.into_values().collect(),
        }
    }

    /// 각 목록의 순서를 유지하면서 검색어를 포함한 글꼴 이름을 반환합니다.
    pub(crate) fn filter(&self, query: &str) -> (Vec<&str>, Vec<&str>) {
        let query = query.trim().to_lowercase();
        let matches = |name: &&String| query.is_empty() || name.to_lowercase().contains(&query);
        (
            self.recommended
                .iter()
                .filter(matches)
                .map(String::as_str)
                .collect(),
            self.others
                .iter()
                .filter(matches)
                .map(String::as_str)
                .collect(),
        )
    }

    /// 선택한 글꼴 이름이 없으면 시스템 기본 글꼴을 안내합니다.
    pub(crate) fn display_label(family: Option<&str>) -> &str {
        family
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(SYSTEM_DEFAULT_FONT_LABEL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_vertical_internal_and_symbol_families() {
        let excluded = [
            "  ",
            " @맑은 고딕",
            ".AppleSystemUIFont",
            "Wingdings",
            "WINGDINGS 2",
            "Webdings",
            "webDINGS Extra",
            "Symbol",
            "Marlett",
            "Segoe MDL2 Assets",
            "Segoe Fluent Icons",
            "Segoe UI Symbol",
            "Zapf Dingbats",
            "Apple Symbols",
            "Noto Color Emoji",
            "Apple Color Emoji",
            "Segoe UI Emoji",
            "LastResort",
            "MT Extra",
            "Bookshelf Symbol",
            "BOOKSHELF Symbol 7",
            "HoloLens MDL2 Assets",
            "MS Outlook",
            "MS Reference Specialty",
        ];
        for name in excluded {
            assert!(is_excluded_font_name(name), "{name}");
        }
        assert_eq!(
            FontCatalog::from_system_fonts(excluded.map(str::to_owned)),
            FontCatalog::default()
        );
        assert!(!is_excluded_font_name("Symbolic Sans"));
    }

    #[test]
    fn keeps_first_spelling_and_sorts_other_families_case_insensitively() {
        let catalog = FontCatalog::from_system_fonts(
            [
                " Zebra ", "zebra", "alpha", "ALPHA", "École", "école", " inter ", "Inter",
            ]
            .map(str::to_owned),
        );
        assert_eq!(
            catalog.filter("  "),
            (vec!["inter"], vec!["alpha", "Zebra", "École"])
        );
    }

    #[test]
    fn recommends_only_installed_families_in_curated_order() {
        let catalog = FontCatalog::from_system_fonts(
            [
                "Segoe UI",
                "D2Coding",
                "pretendard",
                "맑은 고딕",
                "Malgun Gothic",
            ]
            .map(str::to_owned),
        );
        assert_eq!(
            catalog.recommended,
            [
                "Malgun Gothic",
                "맑은 고딕",
                "pretendard",
                "D2Coding",
                "Segoe UI"
            ]
        );
        assert_eq!(catalog.others, Vec::<String>::new());
    }

    #[test]
    fn searches_both_groups_by_korean_and_english_substrings() {
        let catalog = FontCatalog::from_system_fonts(
            ["나눔고딕", "서울고딕", "Noto Sans KR", "Open Sans", "Inter"].map(str::to_owned),
        );
        assert_eq!(
            catalog.filter(" 고딕 "),
            (vec!["나눔고딕"], vec!["서울고딕"])
        );
        assert_eq!(
            catalog.filter("sAnS"),
            (vec!["Noto Sans KR"], vec!["Open Sans"])
        );
        assert_eq!(catalog.filter("없는 글꼴"), (vec![], vec![]));
    }

    #[test]
    fn displays_trimmed_family_or_system_default() {
        for family in [None, Some(""), Some("  ")] {
            assert_eq!(FontCatalog::display_label(family), "시스템 기본");
        }
        assert_eq!(FontCatalog::display_label(Some(" 맑은 고딕 ")), "맑은 고딕");
    }

    #[test]
    fn preview_includes_latin_digits_and_korean() {
        assert!(FONT_PREVIEW_SAMPLE.contains(|c: char| c.is_ascii_alphabetic()));
        assert!(FONT_PREVIEW_SAMPLE.contains(|c: char| c.is_ascii_digit()));
        assert!(FONT_PREVIEW_SAMPLE.contains(|c| ('가'..='힣').contains(&c)));
    }
}
