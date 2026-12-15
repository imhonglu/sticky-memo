# 허브 창과 스티키 창 디자인 시스템

이 문서는 허브 창과 스티키 창의 시각 원칙·색상·타이포그래피·여백·컴포넌트 상태·접근성 기준을 정의하는 디자인 시스템 정본입니다. 에이전트 작업 의무와 GPUI·Windows 구현 불변식은 [AGENTS.md](../AGENTS.md#ui디자인-규칙)를 따릅니다.

## 1. 디자인 원칙

- 스티키 창은 장식을 줄여 메모 본문을 강조합니다. 편집기·마크다운 미리보기·상태바의 왼쪽 정렬선을 맞춥니다.
- 허브 창은 Windows 11의 Fluent 2 원칙에 따라 캔버스와 카드의 명도 차이와 얇은 경계선으로 깊이를 표현합니다.
- 한글 받침과 커서가 잘리지 않도록 본문에 충분한 행간을 둡니다. 글자 크기와 세 단계의 굵기로 정보의 위계를 구분합니다.
- 본문과 보조 문구, 상호작용 표면에 종이 색조를 반영하고 WCAG 2.2 AA 대비 기준을 적용합니다.

## 2. 색상 토큰 체계

디자인 토큰은 [theme.rs](../crates/app/src/theme.rs)에 정의합니다. [theme/palette.rs](../crates/app/src/theme/palette.rs)는 색상 팔레트, [theme/contrast.rs](../crates/app/src/theme/contrast.rs)는 WCAG 대비 계산, [theme/buttons.rs](../crates/app/src/theme/buttons.rs)는 버튼 상태별 색상, [theme/editor.rs](../crates/app/src/theme/editor.rs)는 편집기·마크다운 미리보기 스타일을 담당합니다. 색상 뒤의 백분율은 불투명도를 나타냅니다.

### 2.1 허브 창 표면

허브 창은 OS 외관 모드에 따라 Light 또는 Dark 팔레트를 적용합니다.

| 토큰 | 역할 | Light | Dark | 설계 기준 |
| --- | --- | --- | --- | --- |
| `canvas` | 허브 창 배경·타이틀바 | `#F5F5F4` | `#1C1C1E` | Fluent 2 Layer 0 |
| `card` | 메모 카드·검색 입력 배경 | `#FFFFFF` | `#262629` | Fluent 2 Layer 1 부양 표면 |
| `card_hover` | 카드 호버 표면 | `#FAFAF9` | `#2E2E32` | 미세한 명도 변화 |
| `card_border` | 카드·타이틀바 경계선, 구분선 | `#E2E2E6` | `#38383D` | 1px |
| `card_hover_border` | 카드 호버 경계선 | `#C8C8D0` | `#4E4E55` | 윤곽 강조 |
| `badge_bg` | 포터블 배지·체크리스트 칩 배경 | `#E7E7EC` | `#323238` | 보조 표면 |
| `badge_text` | 포터블 배지·체크리스트 칩 전경 | `#3F3F46` | `#E4E4E7` | 배지 대비 목표 ≥ 7:1 |
| `text` | 허브 창·카드·빈 상태 제목 | `#18181B` | `#F4F4F5` | 1차 텍스트 |
| `secondary_text` | 카드 본문 요약·검색 결과 없음 안내 | `#4B4B53` | `#C8C8D0` | 2차 텍스트 |
| `muted_text` | 상대 시각·개수·보조 아이콘·새 메모 안내 | `#666670` | `#9898A2` | 캔버스·카드·호버 대비 ≥ 4.5:1 |
| `danger` | 오류 문구·삭제 호버 전경 | `#B91C1C` | `#FCA5A5` | 위험 동작 강조 |
| `danger_bg` | 오류 배너·삭제 호버 배경 | `#B91C1C` 8% | `#F87171` 14% | 문구 대비 ≥ 4.5:1 |
| `danger_border` | 오류 배너 경계선 | `#B91C1C` 24% | `#F87171` 30% | 1px |

### 2.2 스티키 창 종이 팔레트

스티키 창은 메모마다 선택한 종이 색상을 유지합니다. 코드·인용문·표 헤더에는 본문과 구별되는 `surface_subtle`을 사용합니다.

| `StickyColor` | 한국어 라벨 | `background` | `header` | `surface_subtle` | `border` | `text` | `muted_text` | `swatch` | 다크 여부 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Yellow` | 노랑 | `#FFF8D6` | `#FDECA8` | `#F7E8B0` | `#E4CE7B` | `#2B2208` | `#6E5D2B` | `#EAB938` | 아니요 |
| `Mint` | 민트 | `#E8F8EA` | `#CBEFD1` | `#D3EED8` | `#A7D8B0` | `#0F2917` | `#366343` | `#4EC06A` | 아니요 |
| `Sky` | 하늘 | `#E8F4FF` | `#C8E3FD` | `#D1E7FC` | `#A3CCF2` | `#0E2538` | `#365E7F` | `#4AA3F0` | 아니요 |
| `Lavender` | 라벤더 | `#F3ECFF` | `#E0D0FD` | `#E5D8FC` | `#C5AEEB` | `#241540` | `#57447D` | `#9A78EE` | 아니요 |
| `Rose` | 로즈 | `#FDEBF1` | `#F8CCD9` | `#F9D6E2` | `#E5A9BE` | `#381120` | `#7A3E54` | `#E86B98` | 아니요 |
| `Graphite` | 그래파이트 | `#2B2B2E` | `#222225` | `#343439` | `#424248` | `#F4F4F6` | `#A6A6B0` | `#5E5E68` | 예 |

### 2.3 스티키 창 상호작용 색상

| 토큰 | 라이트 5색 | 다크(`Graphite`) |
| --- | --- | --- |
| `hover` / `active` / `accent_tint` | 해당 종이의 `text` 6% / 12% / 18% | `#FFFFFF` 8% / 15% / 22% |
| `link` / `link_hover` | `#1D4ED8` / `#1E40AF` | `#76B5FF` / `#93C5FD` |
| `selection` | `link` 20% | `link` 30% |
| `danger` / `danger_bg` / `danger_border` | `#B91C1C` 100% / 8% / 24% | `#F87171` 100% / 14% / 30% |
| `quote_border` | `muted_text` 55% | `muted_text` 65% |

편집기의 구문 강조 팔레트는 앱의 Light/Dark 모드와 무관하게 메모별 종이 명도에 맞춥니다. 라이트 5색에는 밝은 배경용 팔레트를, `Graphite`에는 어두운 배경용 팔레트를 적용합니다.

## 3. 타이포그래피 위계와 한글 가독성

일반 텍스트에는 OS 기본 UI 글꼴을 사용합니다. Windows에서는 Segoe UI와 한글 대체 글꼴인 맑은 고딕을 사용합니다. 코드에는 시스템 고정폭 글꼴을 사용합니다.

의미 있는 텍스트는 **12px 이상**으로 표시합니다. 굵기는 Normal(400), SemiBold(600), Bold(700)만 사용합니다.

| 토큰 | 크기 | 행간(배율) | 굵기 | 색상 역할 | 사용 위치 |
| --- | --- | --- | --- | --- | --- |
| `MD_H1` | 18px | 24px (1.33×) | Bold | `text` | 미리보기 H1 |
| `MD_H2` | 16px | 22px (1.38×) | SemiBold | `text` | 미리보기 H2 |
| `MD_H3` | 14px | 20px (1.43×) | SemiBold | `text` | 미리보기 H3 |
| `MD_H4`·`MD_H5` | 14px | 20px (1.43×) | SemiBold | `text` | 미리보기 H4·H5 |
| `MD_H6` | 13px | 18px (1.38×) | SemiBold | `muted_text` | 미리보기 H6 |
| `BODY` | 14px | 22px (1.57×) | Normal | `text` | 스티키 창 편집·미리보기 본문 |
| `TITLE_HUB` | 14px | 20px (1.43×) | SemiBold | `hub.text` | 허브 창 타이틀바 제목 |
| `CARD_TITLE` | 14px | 20px (1.43×) | SemiBold | `hub.text` | 카드 제목 |
| `CARD_PREVIEW` | 13px | 19px (1.46×) | Normal | `hub.secondary_text` | 카드 본문 요약 |
| `CODE` | 13px | 20px (1.54×) | Normal | `text` | 코드 블록 |
| `CODE` | 13px | 본문 행간 | Normal | `text` | 인라인 코드 |
| `CAPTION` | 12px | 16px (1.33×) | Normal / 배지 SemiBold | `muted_text` / `hub.badge_text` / 오류 시 `danger` | 상태바·상대 시각·메모 개수·체크리스트 칩·배지·오류 배너 |

## 4. 여백, 정렬선 및 모서리 반경

여백은 기본 4px 격자에 맞추고 반 단위인 2px를 더해 2px·6px·10px 간격도 사용합니다. 경계선은 기본 1px로 표시합니다. 스와치와 열림 표시 점은 원형으로, 포터블 배지는 캡슐형으로 끝까지 둥글게 처리합니다(`full`). 이 형태에는 별도 반경 토큰을 두지 않습니다.

| 반경 토큰 | 값 | 적용 대상 |
| --- | --- | --- |
| `CONTROL` | 4px | 버튼·인라인 코드·필터 탭·체크리스트 칩 |
| `SURFACE` | 6px | 검색 입력·코드 블록·마크다운 표·오류 배너 |
| `CARD` | 8px | 허브 창 메모 카드·색상 선택 팝오버 |

| 창 | 정렬 기준 | 치수 |
| --- | --- | --- |
| 스티키 창 | 타이틀바 | 높이 34px, 오른쪽 8px, 왼쪽 8px(macOS 제외), 버튼 24×24px, 아이콘 14px, 버튼 간격 4px |
| 스티키 창 | 편집기·미리보기·상태바 | 좌우 16px, 본문 상하 12px, 상태바 상하 6px |
| 허브 창 | 타이틀바·본문 | 타이틀바 높이 34px, 본문 좌우·위 12px, 아래 8px |
| 허브 창 | 섹션·메모 목록 | 섹션 간격 10px, 카드 간격 8px |
| 허브 창 | 카드 | 상단 색상 띠 3px, 내용 영역 좌우 12px·상하 10px |

## 5. 컴포넌트와 상태

### 5.1 스티키 창

| 구성 요소·상태 | 표시와 동작 |
| --- | --- |
| 타이틀바 | `header` 배경과 하단 1px `border`를 적용합니다. 왼쪽에는 새 메모를, 오른쪽에는 색상 선택 · 항상 위에 표시 · 미리보기 · 삭제 순으로 버튼을 배치합니다. macOS를 제외한 환경에서는 구분선과 닫기 버튼을 덧붙입니다. |
| 색상 선택 팝오버 | 6색 스와치를 지름 22px, 테두리 1px로 표시합니다. 선택한 색에는 2px 간격을 두고 2px 외곽 링을 그리며 중앙에 체크 아이콘을 표시합니다. |
| 상태바·일반 | 오류가 없고 체크리스트 항목이 1개 이상일 때만 상단 1px `border` 아래에 진행률(예시 `2/3 완료`)을 `muted_text`로 표시합니다. 자동 저장 상태는 표시하지 않습니다. |
| 상태바·오류 | 진행률을 숨기고 작업 오류에는 `다시 시도`와 `오류 닫기`를, 저장 오류(닫기 실패 포함)에는 `다시 시도`만 제공합니다. 두 오류는 독립적으로 표시하며 동시에 발생하면 작업 오류 아래에 저장 오류를 표시합니다. |

오류 상태바에는 1px 상단선(`danger_border`)을 두고 문구와 재시도 버튼에 `danger`를 적용합니다. 문구 대비를 4.5:1 이상으로 유지하기 위해 라이트 5색은 본문(`background`) 위에, `Graphite`는 더 어두운 헤더(`header`) 위에 오류 틴트(`danger_bg`)를 합성합니다.

#### 마크다운 미리보기

| 요소 | 표현 기준 |
| --- | --- |
| 제목 | 3절의 `MD_H1`부터 `MD_H6`까지 단계별 서식을 적용합니다. 위 여백은 H1·H2에 8px, H3에 6px, H4~H6에 4px를 둡니다. 아래 여백은 H1에 4px, 나머지에 2px를 둡니다. |
| 문단 | 문단 사이에 0.65rem 간격을 둡니다. |
| 인용문 | `surface_subtle` 위에 `muted_text`로 표시합니다. 왼쪽에 3px `quote_border`를 두고 오른쪽 모서리는 반경 4px로 처리합니다. 안쪽 여백은 왼쪽 12px, 오른쪽 10px, 상하 6px로 설정합니다. |
| 코드 블록 | `surface_subtle` 배경, 1px `border`, 반경 6px와 좌우 12px·상하 8px 여백을 적용합니다. 글자 크기는 13px, 행간은 20px로 설정합니다. |
| 인라인 코드 | `surface_subtle` 배경, 반경 4px와 좌우 4px 여백을 적용합니다. 글자 크기는 13px로 설정하고 본문 행간을 유지합니다. |
| 표 | `background` 배경에 1px `border`와 반경 6px를 적용합니다. 헤더는 `surface_subtle`과 SemiBold로 강조하고 호버한 행에는 `hover`를 적용합니다. |
| 링크 | 기본 상태에는 `link`, 호버 상태에는 `link_hover`를 적용합니다. |

### 5.2 허브 창

`hub.`로 시작하는 색상은 현재 허브 창 팔레트를 가리킵니다.

| 구성 요소·상태 | 표시와 동작 |
| --- | --- |
| 타이틀바 | `hub.canvas` 배경과 하단 1px `hub.card_border`를 적용합니다. 앱 제목(`TITLE_HUB`), 포터블 배지, 자동 실행·새 메모 버튼을 배치합니다. |
| 포터블 배지 | 포터블 모드에서만 `hub.badge_bg` 위에 `hub.badge_text`로 12px SemiBold 문구를 표시합니다. 좌우 8px·상하 2px 여백을 둡니다. |
| 검색·필터 | 검색 입력에 `hub.card` 배경과 반경 6px를 적용합니다. 아래에 전체·항상 위에 표시(버튼 라벨 `고정`) 필터와 지름 14px의 6색 스와치를 배치합니다. 선택한 색에는 2px 외곽 링을, 오른쪽에는 메모 개수를 12px `hub.muted_text`로 표시합니다. |
| 카드·기본 | `hub.card` 배경에 1px `hub.card_border`, 반경 8px와 메모 색상(`swatch`)의 상단 띠 3px를 적용합니다. 오른쪽에 삭제 버튼을 둡니다. |
| 카드·호버 | 배경을 `hub.card_hover`, 경계선을 `hub.card_hover_border`로 바꿉니다. 삭제 버튼에 호버하면 `hub.danger_bg` 위에 `hub.danger`로 아이콘을 표시합니다. |
| 카드 1행 | 본문 첫 유효 줄에서 제목을 추출하고 제목이 비면 `제목 없는 메모`를 표시합니다. 메모 상태에 따라 항상 위에 표시 아이콘과 열림 표시 점(8px)을 추가하고 오른쪽에 상대 시각(12px)을 표시합니다. |
| 카드 2행 | 첫 유효 줄 다음에 내용이 있을 때만 본문 요약을 `CARD_PREVIEW`와 `hub.secondary_text`로 표시합니다. 빈 요약은 생략합니다. |
| 카드 하단 | 체크리스트 항목이 있을 때만 진행률 칩을 12px로 표시합니다. |
| 오류 배너 | `hub.danger_bg` 배경에 1px `hub.danger_border`와 반경 6px를 적용합니다. `hub.danger` 문구와 `닫기` 버튼을 표시합니다. 목록을 불러오지 못했고 기존 메모가 화면에 남아 있을 때만 `다시 불러오기` 버튼을 추가합니다. |

| 빈 상태 | 안내 | 동작 |
| --- | --- | --- |
| 목록 로드 실패·표시할 메모 없음 | 목록 오류 배너를 생략하고 빈 화면에 복구 안내를 한 번만 표시합니다. | `다시 불러오기` 버튼 1개만 제공합니다. |
| 메모 없음 | 검색·필터 조건이 없으면 제목과 보조 안내를 표시합니다. | `새 메모`를 주요 버튼으로 제공합니다. |
| 필터·검색 결과 없음 | 조건에 맞는 메모가 없다고 안내합니다. | `필터 초기화`를 보조 버튼으로 제공합니다. |

## 6. 접근성과 시각 품질

### 6.1 WCAG 2.2 AA 대비 기준

스티키 창은 종이 6색별로, 허브 창은 Light와 Dark 각각에 대해 아래 최소 대비를 적용합니다. 각 행의 전경과 배경을 모두 조합하고 반투명 색상은 실제 배경에 합성한 뒤 대비를 계산합니다.

| 대상 | 전경·요소 | 배경·상태 | 최소 대비 |
| --- | --- | --- | --- |
| 스티키 창 | `text`·`muted_text` | `background`·`header`·`surface_subtle` | 4.5:1 |
| 스티키 창 | `link`·`link_hover` | `background` | 라이트 5색 4.5:1, `Graphite` 6.0:1 |
| 스티키 창 | 마크다운 체크 아이콘(라이트 흰색, 다크 검정) | `link` | 6.0:1 |
| 스티키 창 | `danger` | `background`·`header`·오류 상태바 합성 배경 | 4.5:1 |
| 스티키 창 | 삭제 아이콘(`danger`) | `header` 위에 `danger_bg`를 합성한 호버 표면 | 3.5:1 |
| 스티키 창 | 커서·입력 안내 | 편집기 배경 | 4.5:1 |
| 스티키 창 | 선택 영역 텍스트 | `background` 위에 `selection`을 합성한 표면 | 4.5:1 |
| 스티키 창 | 스와치 선택 체크(`text`) | `swatch` | 3.0:1 |
| 스티키 창 | 스와치 외곽 링(`text`) | `background`·`header` | 3.0:1 |
| 허브 창 | `text`·`secondary_text`·`muted_text` | `canvas`·`card`·`card_hover` | 4.5:1 |
| 허브 창 | 스와치 외곽 링(`text`) | `canvas` | 3.0:1 |
| 허브 창 | `badge_text` | `badge_bg` | 4.5:1 |
| 허브 창 | `danger` | `canvas`·`card`·`canvas` 위에 `danger_bg`를 합성한 오류 배너 | 4.5:1 |
| 허브 창 | 삭제 아이콘(`danger`) | `card_hover` 위에 `danger_bg`를 합성한 호버 표면 | 4.5:1 |
| 허브 창 | 6색 열림 표시 점 | `card`·`card_hover` | 3.0:1 |

열림 표시 점은 카드 기본·호버 표면 모두에서 대비가 3.0:1 이상일 때만 메모의 `swatch` 색상을 사용합니다. 한쪽이라도 기준에 미달하면 Light에서는 `#282830`, Dark에서는 `#FFFFFF`로 대체합니다.

### 6.2 시각 품질 판정 기준

- DPI 배율 100%·125%·150%에서 두 창의 정렬선과 경계선이 맞고 글자와 아이콘이 잘리지 않습니다.
- Light/Dark 전환 시 허브 창은 즉시 바뀌고 스티키 창은 메모별 종이 색상을 유지합니다.
- 한글 IME 조합 중에도 본문 행간은 22px를 유지하고 받침과 커서가 잘리지 않습니다.
- 종이 6색 모두에서 편집과 미리보기의 본문 정렬선이 일치하고 표 헤더와 행 호버가 구별됩니다.
- 타이틀바의 항상 위에 표시·닫기 버튼을 클릭하면 창이 끌리지 않고 해당 동작이 실행됩니다.

## 7. 참고 자료

- Microsoft Fluent 2 Design System의 [Typography](https://fluent2.microsoft.design/typography), [Elevation](https://fluent2.microsoft.design/elevation), [Color](https://fluent2.microsoft.design/color)를 참고합니다.
- WCAG 2.2 AA의 [1.4.3 Contrast (Minimum)](https://www.w3.org/TR/WCAG22/#contrast-minimum)과 [1.4.11 Non-text Contrast](https://www.w3.org/TR/WCAG22/#non-text-contrast)를 따릅니다.
- 구현 책임과 용어는 [아키텍처 설계](architecture.md)와 [Rust · GPUI 개발 컨벤션](conventions.md)을 따릅니다.
