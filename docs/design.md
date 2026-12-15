# 허브 창과 스티키 창 디자인 시스템

> 상태: **디자인 시스템 정본 (v1)**

이 문서는 허브 창과 스티키 창의 화면 구현·검증 정본입니다. 의존성 버전은 [Cargo.toml](../Cargo.toml), 도구 버전은 [mise.toml](../mise.toml)을 따릅니다.

## 1. 디자인 원칙

1. **종이 질감 우선(Paper-First Content)**. 스티키 창은 마크다운 편집·미리보기 본문이 먼저 읽히도록 창 장식을 최소화합니다. 단일 색조의 34px 타이틀바 아래에서 본문·미리보기·상태바의 왼쪽 시작점을 16px에 맞춥니다.
2. **Windows 11 Fluent 2 레이어드 크롬**. 허브 창은 OS 외관(Light/Dark)에 자동으로 맞춥니다. 캔버스(`canvas`)와 부양 카드(`card`)의 명도 차이와 역할별 1px 경계선으로 깊이를 표현하고 과한 그림자를 피합니다.
3. **한글 데스크톱 가독성**. 한글 자모가 세로로 조합되는 공간을 고려해 본문·카드 요약·메타데이터 순으로 행간 배율을 넓게 설정합니다. 글꼴 굵기는 세 단계로 제한합니다.
4. **색조가 스민 중립색과 WCAG 2.2 AA 자동 검증**. 파스텔 종이에는 순수 회색이나 반투명 검정을 피하고 종이 색조를 반영한 본문·보조·표면·상호작용 토큰을 사용합니다. [theme.rs](../crates/app/src/theme.rs) 단위 테스트에서 일반 텍스트는 4.5:1 이상, UI 요소·아이콘·열림 표시는 3.0:1 이상을 기준으로 검증합니다.

## 2. 색상 토큰 체계

### 2.1 허브 창 시맨틱 표면(`HubSurface`)

`window.observe_window_appearance`로 OS 외관 변화를 추적합니다. 모드가 달라질 때만 `Theme::sync_system_appearance`로 동기화하고 `cx.theme().is_dark()`에 따라 아래 표의 Light 또는 Dark 열을 선택합니다.

| 토큰 | 역할 | Light | Dark | 설계 기준 |
| --- | --- | --- | --- | --- |
| `canvas` | 허브 창 배경·타이틀바 | `#F5F5F4` | `#1C1C1E` | Fluent 2 Layer 0 |
| `card` | 메모 카드·검색 입력 배경 | `#FFFFFF` | `#262629` | Fluent 2 Layer 1 부양 표면 |
| `card_hover` | 카드 호버 표면 | `#FAFAF9` | `#2E2E32` | 미세한 명도 변화 |
| `card_border` | 카드·타이틀바 경계선, 구분선 | `#E2E2E6` | `#38383D` | 1px |
| `card_hover_border` | 카드 호버 경계선 | `#C8C8D0` | `#4E4E55` | 윤곽 강조 |
| `badge_bg` | 포터블 배지·체크리스트 칩 배경 | `#E7E7EC` | `#323238` | 보조 표면 |
| `badge_text` | 포터블 배지 전경 | `#3F3F46` | `#E4E4E7` | 배지 대비 목표 ≥ 7:1 |
| `text` | 허브 창·카드·빈 상태 제목 | `#18181B` | `#F4F4F5` | 1차 텍스트 |
| `secondary_text` | 카드 본문 미리보기·빈 상태 안내 | `#4B4B53` | `#C8C8D0` | 2차 텍스트 |
| `muted_text` | 상대 시각·개수·보조 아이콘 | `#666670` | `#9898A2` | 캔버스·카드·호버 대비 ≥ 4.5:1 |
| `danger` | 오류 문구·삭제 호버 전경 | `#B91C1C` | `#FCA5A5` | 위험 동작 강조 |
| `danger_bg` | 오류 배너·삭제 호버 배경 | `#B91C1C` 8% | `#F87171` 14% | 문구 대비 ≥ 4.5:1 |
| `danger_border` | 오류 배너 경계선 | `#B91C1C` 24% | `#F87171` 30% | 1px |

### 2.2 스티키 창 6색 종이 팔레트(`StickyPalette` / `StickyThemeColors`)

[도메인의 color.rs](../crates/domain/src/color.rs)는 색상 식별자 `StickyColor`를 소유합니다. 화면 표현용 RGB 토큰은 [앱의 theme.rs](../crates/app/src/theme.rs)에서만 관리합니다. 코드·인용문·표 헤더에는 `surface_subtle`을 사용합니다.

| `StickyColor` | 한국어 라벨 | `background` | `header` | `surface_subtle` | `border` | `text` | `muted_text` | `swatch` | 다크 여부 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Yellow` | 노랑 | `#FFF8D6` | `#FDECA8` | `#F7E8B0` | `#E4CE7B` | `#2B2208` | `#6E5D2B` | `#EAB938` | 아니요 |
| `Mint` | 민트 | `#E8F8EA` | `#CBEFD1` | `#D3EED8` | `#A7D8B0` | `#0F2917` | `#366343` | `#4EC06A` | 아니요 |
| `Sky` | 하늘 | `#E8F4FF` | `#C8E3FD` | `#D1E7FC` | `#A3CCF2` | `#0E2538` | `#365E7F` | `#4AA3F0` | 아니요 |
| `Lavender` | 라벤더 | `#F3ECFF` | `#E0D0FD` | `#E5D8FC` | `#C5AEEB` | `#241540` | `#57447D` | `#9A78EE` | 아니요 |
| `Rose` | 로즈 | `#FDEBF1` | `#F8CCD9` | `#F9D6E2` | `#E5A9BE` | `#381120` | `#7A3E54` | `#E86B98` | 아니요 |
| `Graphite` | 그래파이트 | `#2B2B2E` | `#222225` | `#343439` | `#424248` | `#F4F4F6` | `#A6A6B0` | `#5E5E68` | 예 |

### 2.3 스티키 창 파생·상호작용 토큰(`StickyThemeColors`)

색상 뒤의 백분율은 알파 값입니다. 한 행의 값은 토큰 순서에 맞춰 적용합니다.

| 토큰 | 라이트 5색 | 다크(`Graphite`) |
| --- | --- | --- |
| `hover` / `active` / `accent_tint` | 해당 종이의 `text` 6% / 12% / 18% | `#FFFFFF` 8% / 15% / 22% |
| `link` / `link_hover` | `#1D4ED8` / `#1E40AF` | `#76B5FF` / `#93C5FD` |
| `selection` | `link` 20% | `link` 30% |
| `danger` / `danger_bg` / `danger_border` | `#B91C1C` 100% / 8% / 24% | `#F87171` 100% / 14% / 30% |
| `quote_border` | `muted_text` 55% | `muted_text` 65% |

- **오류 상태바 표면(`error_surface()`)**. 라이트 5색은 `background` 위에 `danger_bg`를 합성하고, `Graphite`는 본문 합성 시 대비가 4.14:1로 낮아지므로 더 어두운 `header` 위에 `danger_bg`를 합성해 4.5:1 이상을 유지합니다.
- **메모별 구문 강조**. `sticky_editor_style`은 전역 앱 테마와 독립적으로 `is_dark(color)`가 참이면 `HighlightTheme::default_dark()`, 거짓이면 `HighlightTheme::default_light()`를 선택합니다.
- **열림 표시 점**. `open_indicator`는 `hub.card`와 `hub.card_hover`에서 모두 대비가 3.0:1 이상이면 `swatch`를 사용합니다. 부족하면 두 표면에서 기준을 충족하는 `#282830` 또는 `#FFFFFF`로 대체합니다.

## 3. 타이포그래피 위계와 한글 가독성

OS 기본 UI 글꼴(`.SystemUIFont`, Windows DirectWrite의 Segoe UI와 맑은 고딕 폴백)을 유지하고 코드에는 시스템 모노스페이스 글꼴을 사용합니다. 대용량 CJK 웹폰트를 번들하지 않아 포터블 바이너리 크기 증가를 피하고 Windows ClearType과 macOS 글꼴 스무딩을 유지합니다.

의미 있는 텍스트는 **12px 이상**으로 표시합니다. 굵기는 Normal(400), SemiBold(600), Bold(700)만 사용합니다.

| 토큰(`theme::typography`) | 크기 | 행간(배율) | 굵기 | 색상 역할 | 사용 위치 |
| --- | --- | --- | --- | --- | --- |
| `MD_H1` | 18px | 24px (1.33×) | Bold | `text` | 미리보기 H1 |
| `MD_H2` | 16px | 22px (1.38×) | SemiBold | `text` | 미리보기 H2 |
| `MD_H3` | 14px | 20px (1.43×) | SemiBold | `text` | 미리보기 H3 |
| `MD_H4`·`MD_H5` | 14px | 20px (1.43×) | SemiBold | `text` | 미리보기 H4·H5 |
| `MD_H6` | 13px | 18px (1.38×) | SemiBold | `muted_text` | 미리보기 H6 |
| `BODY` | 14px | 22px (1.57×) | Normal | `text` | 스티키 창 편집·미리보기 본문 |
| `TITLE_HUB` | 14px | 20px (1.43×) | SemiBold | `hub.text` | 허브 창 타이틀바 제목 |
| `CARD_TITLE` | 14px | 20px (1.43×) | SemiBold | `hub.text` | 카드 제목(첫 줄) |
| `CARD_PREVIEW` | 13px | 19px (1.46×) | Normal | `hub.secondary_text` | 카드 본문 요약 |
| `CODE` | 13px | 20px (1.54×) | Normal | `text` | 코드 블록·인라인 코드(모노스페이스) |
| `CAPTION` | 12px | 16px (1.33×) | Normal / 배지 SemiBold | `muted_text` / `hub.badge_text` / 오류 시 `danger` | 상태바·상대 시각·메모 개수·체크리스트 칩·배지·오류 배너 |

## 4. 여백, 정렬선 및 모서리 반경

`theme::spacing`은 4px 기본 격자를 사용합니다. 미세 조정은 1px 경계선과 2px 스와치 링 패딩에만 허용합니다. 구성 요소별 고정 치수는 아래 정렬선 표와 5절을 따릅니다.

| Fluent 2 반경(`theme::radius`) | 값 | 적용 대상 |
| --- | --- | --- |
| `CONTROL` | 4px | 버튼·인라인 코드·필터 탭·체크리스트 칩 |
| `SURFACE` | 6px | 검색 입력·코드 블록·마크다운 표·오류 배너 |
| `CARD` | 8px | 허브 창 메모 카드·색상 선택 팝오버 |
| `FULL` | 원형 또는 캡슐형 | 색상 스와치·열림 표시 점·포터블 배지 |

| 창 | 정렬 기준 | 치수와 적용 방법 |
| --- | --- | --- |
| 스티키 창 | 타이틀바 | 높이 34px, 좌우 8px, 버튼 24×24px, 아이콘 14px, 버튼 간격 4px |
| 스티키 창 | 편집기(`base::Textarea`)·미리보기(`TextView::markdown`)·상태바 | 좌우 16px(`px_4`) 공통, 편집·미리보기 본문 상하 12px(`py_3`) |
| 허브 창 | 타이틀바·외곽 | 타이틀바 높이 34px, 좌우 12px(`px_3`) |
| 허브 창 | 섹션·메모 목록 | 섹션 간격 10px(`gap_2p5`), 카드 간격 8px(`mb_2`) |
| 허브 창 | 카드 | 상단 색상 띠 3px, 내부 좌우 12px·상하 10px(`px_3 py_2p5`) |

## 5. 컴포넌트 및 상태 명세

`S`는 해당 메모의 `StickyThemeColors`, `P`는 각 스와치의 `StickyPalette`, `hub`는 현재 외관의 `HubSurface`를 가리킵니다.

### 5.1 스티키 창

| 구성 요소·상태 | 표시와 동작 |
| --- | --- |
| 타이틀바 | `S.header` 배경과 하단 1px `S.border`를 사용합니다. 왼쪽에는 새 메모, 오른쪽에는 색상 선택·미리보기·항상 위에 표시·삭제 순으로 배치합니다. macOS 이외에서는 구분선과 닫기 버튼을 덧붙입니다. |
| 색상 선택 팝오버 | 6색을 지름 22px 원과 1px `P.border`로 표시합니다. 선택한 색에는 2px 고대비 외곽 링과 중앙 체크 아이콘을 함께 표시합니다. |
| [상태바](../crates/app/src/sticky_view/status.rs)·일반 | 상단 1px `S.border` 아래에 자동 저장 상태를 `S.muted_text`로 표시합니다. |
| 상태바·오류 | `S.error_surface()` 배경과 `S.danger_border` 상단선을 적용합니다. `S.danger` 문구와 위험 색상으로 강조한 재시도 버튼(`sticky_error_action_button`)을 표시합니다. |

#### 마크다운 미리보기(`TextViewStyle`)

| API | 스타일 계약 |
| --- | --- |
| `with_heading` | 3절의 `MD_H1`부터 `MD_H6`까지 단계별 크기·행간·굵기·색상을 적용합니다. 제목 위아래에 여백(`pt_2 pb_1` 등)을 둡니다. |
| `with_paragraph_gap` | 문단 간격을 `rems(0.65)`로 지정합니다. |
| `with_blockquote_style` | `surface_subtle` 배경에 왼쪽 3px `quote_border`와 오른쪽 4px 모서리 반경을 적용합니다. 상하·좌우에 패딩을 두고 `muted_text`로 표시합니다. |
| `with_code_block` | `surface_subtle` 배경, 1px `border`, 6px 모서리 반경, `px_3 py_2` 패딩과 `CODE`(13px/20px)를 적용합니다. |
| `with_inline_code` / `with_inline_code_style` | `surface_subtle` 배경, 4px 모서리 반경과 `px_1` 패딩을 적용합니다. GPUI 인라인 렌더링 제약에 따라 `line_height`를 따로 지정하지 않습니다. |
| `with_table` / `with_table_head` / `with_table_row_hover` | 표에는 `background`, 헤더에는 `surface_subtle`과 SemiBold, 행 호버에는 `hover`를 적용합니다. `with_table_cell`의 배경은 투명하게 유지합니다. |
| `with_link` / `with_link_hover` | 기본 상태에는 `link`, 호버 상태에는 `link_hover`를 적용합니다. |

### 5.2 허브 창

| 구성 요소·상태 | 표시와 동작 |
| --- | --- |
| 타이틀바 | `hub.canvas` 배경과 하단 1px `hub.card_border`를 적용합니다. 앱 제목(`TITLE_HUB`), 포터블 배지, 자동 실행·새 메모 버튼을 배치합니다. |
| 포터블 배지 | `hub.badge_bg` 위에 `hub.badge_text`를 12px SemiBold로 표시하고 `px_2 py_0p5` 패딩을 둡니다. |
| 검색·필터 바 | 검색 입력에 `hub.card` 배경과 6px 모서리 반경을 적용합니다. 전체/고정 탭과 6색 스와치(지름 14px)를 배치합니다. 선택 시 스티키 창과 같은 2px 외곽 링을 사용하고 오른쪽에 개수를 12px `hub.muted_text`로 표시합니다. |
| 카드·기본 | `hub.card` 배경에 1px `hub.card_border`, 8px 모서리 반경과 상단 3px `S.swatch` 띠를 적용합니다. 오른쪽에 삭제 버튼(`hub_danger_button`)을 둡니다. |
| 카드·호버 | 배경은 `hub.card_hover`, 경계선은 `hub.card_hover_border`로 변경합니다. |
| 카드 1행 | 제목(`CARD_TITLE`), 항상 위에 표시 아이콘, 열림 표시 점(8px), 상대 시각(12px)을 배치합니다. |
| 카드 2행 | 본문 요약에 `CARD_PREVIEW`와 `hub.secondary_text`를 적용합니다. |
| 카드 3행 | 체크리스트가 있을 때만 진행률 칩을 12px로 표시합니다. |
| 오류 배너 | `hub.danger_bg` 배경에 1px `hub.danger_border`와 6px 모서리 반경을 적용합니다. `hub.danger` 문구와 닫기·재시도 버튼을 제공합니다. |

| 빈 상태 | 안내 | 동작 |
| --- | --- | --- |
| 초기 로드 실패 | 오류 배너를 중복 표시하지 않고 복구 안내를 한 번만 표시합니다. | 재시도 버튼 1개만 제공합니다. |
| 메모 없음 | 제목과 보조 안내를 표시합니다. | `+ 새 메모`를 주요 버튼으로 제공합니다. |
| 필터·검색 결과 없음 | 조건에 맞는 메모가 없다고 안내합니다. | `필터 초기화`를 보조 버튼으로 제공합니다. |

## 6. Windows · GPUI 구현 불변식

1. **타이틀바 입력 처리**. `TitleBar` 안의 모든 상호작용 버튼 그룹에 `.occlude()`를 유지합니다. Windows에서 `WindowControlArea::Drag`(`HTCAPTION`)가 버튼 클릭을 가로채는 현상을 방지합니다.
2. **스티키 창 닫기**. `TitleBar::window_controls(false)`를 유지합니다. `#[cfg(not(target_os = "macos"))]` 조건으로 구분선과 닫기 버튼을 함께 표시합니다.
3. **메모별 편집기**. 여러 색상의 스티키 창을 동시에 열 수 있도록 `base::Textarea`에 메모별 `TextareaState`와 `InputEditorStyle`을 유지합니다. 메모 색상을 바꿀 때 전역 테마를 변경하지 않습니다.
4. **표 셀 배경**. `table_head`와 `table_row_hover`가 가려지지 않도록 `TextViewStyle::with_table_cell`에 불투명한 `bg`를 지정하지 않습니다.
5. **시스템 외관 동기화**. `observe_window_appearance` 콜백은 `ThemeMode::from(window.appearance()) != cx.theme().mode`일 때만 `Theme::sync_system_appearance`를 호출합니다.

## 7. 접근성 및 검증 계약

### 7.1 자동화 대비 검증

[theme.rs](../crates/app/src/theme.rs) 단위 테스트에서 스티키 창은 6색 각각에 대해, 허브 창은 Light와 Dark 각각에 대해 검사합니다. 각 행의 전경과 배경을 모두 조합하고 반투명 색상은 실제 배경에 합성한 뒤 대비를 계산합니다.

| 대상 | 전경·검사 요소 | 배경·상태 | 최소 대비 |
| --- | --- | --- | --- |
| 스티키 창 | `text`·`muted_text` | `background`·`header`·`surface_subtle` | 4.5:1 |
| 스티키 창 | `link` | `background` | 라이트 4.5:1, 다크 6.0:1 |
| 스티키 창 | 체크마크 | `link` | 6.0:1 |
| 스티키 창 | `danger` | `background`·`header`·`error_surface()` | 4.5:1 |
| 스티키 창 | 삭제 아이콘 | 삭제 버튼 호버 표면 | 3.5:1 |
| 스티키 창 | 커서·플레이스홀더 | 편집기 배경 | 4.5:1 |
| 스티키 창 | 선택 영역 텍스트 | `selection` 합성 배경 | 4.5:1 |
| 스티키 창 | 스와치 선택 체크 / 외곽 링 | 스와치 / 링 주변 표면 | 3.0:1 |
| 허브 창 | `text`·`secondary_text`·`muted_text` | `canvas`·`card`·`card_hover` | 4.5:1 |
| 허브 창 | `badge_text` | `badge_bg` | 4.5:1 |
| 허브 창 | `danger` | `canvas`·`danger_bg`·`card` | 4.5:1 |
| 허브 창 | 6색 `open_indicator` | `card`·`card_hover` | 3.0:1 |

### 7.2 Windows 실기 시각 QA 체크리스트

- [ ] DPI 배율 100%·125%·150%에서 두 창의 정렬선, 경계선, 글자와 아이콘이 어긋나거나 잘리지 않는지 확인합니다.
- [ ] Windows Light와 Dark를 전환하면 허브 창이 즉시 바뀌고 각 스티키 창은 종이 색상을 유지하는지 확인합니다.
- [ ] 한글 IME 조합 중 받침과 커서가 잘리지 않고 본문 행간이 22px로 유지되는지 확인합니다.
- [ ] 6색 각각에서 H1~H3·코드·인용문·표·체크리스트를 편집하고 미리보기로 전환해 본문 정렬과 표 헤더·행 호버를 확인합니다.
- [ ] 스티키 창 상단의 항상 위에 표시·닫기 버튼을 클릭해 창이 끌리지 않고 각 동작이 실행되는지 확인합니다.

## 8. 참고 자료

- Microsoft Fluent 2 Design System의 [Typography](https://fluent2.microsoft.design/typography), [Elevation](https://fluent2.microsoft.design/elevation), [Color](https://fluent2.microsoft.design/color)를 참고합니다.
- WCAG 2.2 AA의 [1.4.3 Contrast (Minimum)](https://www.w3.org/TR/WCAG22/#contrast-minimum)과 [1.4.11 Non-text Contrast](https://www.w3.org/TR/WCAG22/#non-text-contrast)를 따릅니다.
- 구현 책임과 용어는 [아키텍처 설계](architecture.md)와 [Rust · GPUI 개발 컨벤션](conventions.md)을 따릅니다.
