# 허브 창과 스티키 창 디자인 시스템

이 문서는 허브 창과 스티키 창의 시각 원칙·색상·타이포그래피·여백·컴포넌트 상태·접근성 기준을 정의하는 디자인 시스템 정본입니다. 에이전트 작업 의무와 GPUI·Windows 구현 불변식은 [AGENTS.md](../AGENTS.md#ui디자인-규칙)를 따릅니다.

## 1. 시각 테마와 디자인 원칙

- 스티키 창은 종이 메모처럼 본문에 시선이 머물도록 장식을 줄입니다. 편집기·미리보기·상태바의 왼쪽 정렬선을 맞춥니다.
- 허브 창은 Windows 11의 Fluent 2 원칙에 따라 표면의 명도 차이와 얇은 1px 경계선으로 레이어를 구분합니다.
- 한글 받침과 커서가 잘리지 않도록 본문 행간을 22px로 유지합니다. 글자 크기는 12px 이상으로 정하고 굵기는 400·600·700 세 단계로 구분합니다.
- WCAG 2.2 AA를 기준으로 실제 배경에 합성한 색상의 대비를 상태별로 확인합니다. 배지 등에는 8절의 강화된 기준을 적용합니다.

## 2. 색상 토큰 체계

[theme.rs](../crates/app/src/theme.rs)는 간격·치수·곡률·타이포그래피를 정의하고 OS 외관을 동기화합니다. [theme/palette.rs](../crates/app/src/theme/palette.rs)는 색상 팔레트, [theme/contrast.rs](../crates/app/src/theme/contrast.rs)는 WCAG 대비 계산과 열림 표시 색상 선택, [theme/buttons.rs](../crates/app/src/theme/buttons.rs)는 버튼 상태별 색상, [theme/editor.rs](../crates/app/src/theme/editor.rs)는 편집기·마크다운 미리보기 스타일을 담당합니다. 색상 뒤의 백분율은 불투명도를 나타냅니다.

### 2.1 허브 창 표면

허브 창은 OS 외관 모드에 따라 Light 또는 Dark 팔레트를 적용합니다.

| 토큰 | 역할 | Light | Dark | 설계 기준 |
| --- | --- | --- | --- | --- |
| `canvas` | 허브 창 배경·타이틀바 | `#F5F5F4` | `#1C1C1E` | Fluent 2 Layer 0 |
| `card` | 메모 카드·검색 입력 배경 | `#FFFFFF` | `#262629` | Fluent 2 Layer 1 부양 표면 |
| `card_hover` | 카드 호버 표면 | `#FAFAF9` | `#2E2E32` | 미세한 명도 변화 |
| `card_border` | 카드·타이틀바 경계선, 구분선 | `#E2E2E6` | `#38383D` | 1px |
| `card_hover_border` | 카드 호버 경계선 | `#C8C8D0` | `#4E4E55` | 윤곽 강조 |
| `badge_bg` | 체크리스트 칩·설정 단축키 키캡 배경 | `#E7E7EC` | `#323238` | 보조 표면 |
| `badge_text` | 체크리스트 칩·설정 단축키 키캡 전경 | `#3F3F46` | `#E4E4E7` | 대비 ≥ 7.0:1 |
| `text` | 허브 창·카드·빈 상태 제목 | `#18181B` | `#F4F4F5` | 1차 텍스트 |
| `secondary_text` | 카드 본문 요약·설정 단축키 라벨 | `#4B4B53` | `#C8C8D0` | 2차 텍스트 |
| `muted_text` | 상대 시각·개수·보조 아이콘·새 메모 안내 | `#666670` | `#9898A2` | 캔버스·카드·호버 대비 ≥ 4.5:1 |
| `danger` | 오류 문구·삭제 호버 및 활성 전경 | `#7F1D1D` | `#FCA5A5` | 위험 동작 강조 |
| `danger_bg` | 오류 배너·삭제 호버 배경 | `#B91C1C` 8% | `#F87171` 14% | 문구 대비 ≥ 4.5:1 |
| `danger_active_bg` | 삭제 활성 배경 | `#B91C1C` 14% | `#F87171` 18% | 아이콘 대비 ≥ 4.5:1 |
| `danger_border` | 오류 배너 경계선 | `#B91C1C` 24% | `#F87171` 30% | 1px |

### 2.2 스티키 창 종이 팔레트

내장 종이는 채도를 낮춘 뮤트 톤 6색으로, 모두 라이트입니다. 스티키 창은 OS 외관이 바뀌어도 메모마다 선택한 종이 색상을 유지합니다. 코드·인용문·표 헤더에는 본문과 구별되는 `surface_subtle`을 사용합니다.

| `StickyColor` | 한국어 라벨 | `background` | `header` | `surface_subtle` | `border` | `text` | `muted_text` | `swatch` | 명도 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Yellow` | 크림 | `#F3EEDC` | `#EAE3CB` | `#ECE6D1` | `#D5CCB2` | `#2B2518` | `#5C533D` | `#C9B47C` | 라이트 |
| `Mint` | 세이지 | `#DFE5D8` | `#D4DCCB` | `#D7DFCE` | `#BDC7B3` | `#1D291C` | `#455644` | `#8CA584` | 라이트 |
| `Sky` | 미스트 | `#E2E8EB` | `#D6DFE4` | `#D9E1E6` | `#BDC9D0` | `#1A262E` | `#43545F` | `#82A0B2` | 라이트 |
| `Lavender` | 라벤더 | `#E5DFE7` | `#DAD2DD` | `#DDD6E0` | `#C4B9C8` | `#261E2B` | `#52465B` | `#9C89A8` | 라이트 |
| `Rose` | 로즈 | `#EADDE0` | `#E0D0D4` | `#E3D4D8` | `#CAB5BB` | `#2E1D22` | `#5E454D` | `#B88996` | 라이트 |
| `Graphite` | 스톤 | `#E5E2DD` | `#DAD6D0` | `#DDD9D3` | `#C5BFB7` | `#272420` | `#555049` | `#9E958A` | 라이트 |

`StickyColor` 식별자와 DB 저장 키는 그대로 유지합니다. 기존 DB에서 `graphite`로 저장한 메모는 변환 없이 `Graphite`로 읽어 화면에 라이트 종이 `스톤`으로 표시합니다.

### 2.3 스티키 창 상호작용 색상

| 토큰 | 라이트(내장 6색) | 다크(향후 커스텀 종이용) |
| --- | --- | --- |
| `hover` / `active` / `accent_tint` | 해당 종이의 `text` 6% / 12% / 18% | `#FFFFFF` 8% / 15% / 22% |
| `link` / `link_hover` | `#1D4ED8` / `#1E40AF` | `#76B5FF` / `#93C5FD` |
| `selection` | `link` 20% | `link` 30% |
| `danger` | `#7F1D1D` | `#FCA5A5` |
| `danger_bg` | `#B91C1C` 8% | `#F87171` 14% |
| `danger_active_bg` | `#B91C1C` 14% | `#F87171` 18% |
| `danger_border` | `#B91C1C` 24% | `#F87171` 30% |
| `quote_border` | `muted_text` 55% | `muted_text` 65% |
| 비선택 스와치 호버 링 | `muted_text` 60% | `muted_text` 60% |

두 창은 명도에 따라 같은 `danger_colors`를 사용합니다. 허브 창은 OS 외관을, 스티키 창은 종이 명도를 기준으로 선택합니다.

편집기의 구문 강조는 메모별 종이 명도에 맞춥니다. 내장 6색에는 모두 밝은 배경용 팔레트를 적용합니다.

## 3. 타이포그래피 위계와 한글 가독성

일반 텍스트에는 OS 기본 UI 글꼴을 사용합니다. Windows에서는 Segoe UI와 한글 대체 글꼴인 맑은 고딕을 사용합니다. 코드에는 시스템 고정폭 글꼴을 사용합니다.

모든 UI 텍스트는 **12px 이상**으로 표시합니다. 굵기는 Normal(400), SemiBold(600), Bold(700)만 사용합니다. `theme::typography::TypeScale`은 크기·행간·굵기를 묶어 정의합니다. 전경색은 각 위치의 팔레트에서 선택하며 `hub.`는 허브 창 색상을 가리킵니다.

| 역할 | 크기 | 행간 | 굵기 | 전경색 | 사용 위치 |
| --- | --- | --- | --- | --- | --- |
| `MD_H1` | 18px | 24px | Bold | `text` | 미리보기 H1 |
| `MD_H2` | 16px | 22px | SemiBold | `text` | 미리보기 H2 |
| `MD_H3` | 15px | 21px | SemiBold | `text` | 미리보기 H3 |
| `MD_H4` | 14px | 20px | SemiBold | `text` | 미리보기 H4 |
| `MD_H5` | 13px | 19px | SemiBold | `text` | 미리보기 H5 |
| `MD_H6` | 13px | 18px | SemiBold | `muted_text` | 미리보기 H6 |
| `BODY` | 14px | 22px | Normal | `text` | 편집·미리보기 본문 |
| `CODE` | 13px | 20px | Normal | `text` | 코드 블록, 인라인 코드는 13px에 본문 행간 상속 |
| `TITLE` | 14px | 20px | SemiBold | `hub.text` | 허브 창 타이틀바·카드·빈 상태 제목 |
| `LABEL` | 13px | 19px | SemiBold | `hub.text` / `text` | 설정 옵션 라벨·삭제 확인 질문 |
| `BODY_SM` | 13px | 19px | Normal | `hub.secondary_text` | 카드 본문 요약·설정 단축키 설명 |
| `CAPTION` | 12px | 16px | Normal | `muted_text` / `hub.muted_text` / `hub.badge_text` / `hub.text`(실행 취소) / `danger`(오류) | 상태바·상대 시각·메모 개수·체크리스트 칩·단축키 키캡·배너·빈 상태 보조 안내 |
| `CAPTION_STRONG` | 12px | 16px | SemiBold | `hub.muted_text` | 설정 팝오버의 `단축키` 섹션 헤더 |

GPUI 컨트롤도 12px 하한을 충족합니다. `Button::small()`은 높이 24px에 글자 14px(`text_sm`), `Button::xsmall()`은 높이 20px에 글자 12px(`text_xs`)를 사용합니다. `Input::small()`의 글자 크기는 14px입니다.

## 4. 간격 척도, 정렬선과 창 치수

### 4.1 원시 간격 척도 (`theme::space`)

4px 격자와 2px 반 단위를 조합합니다. 선 두께는 예외로 경계선·구분선에 1px, 카드 색상 띠·인용문 왼쪽 선에 3px를 사용합니다.

| 토큰 | 간격 | 대표 용도 |
| --- | --- | --- |
| `XXS` | 2px | 배지 상하·스와치 링 간격 |
| `XS` | 4px | 버튼 사이·인라인 코드 좌우 |
| `SM` | 6px | 상태바 상하·배지 좌우 |
| `MD` | 8px | 카드 사이·컴팩트 팝오버 |
| `MD_PLUS` | 10px | 허브 창 섹션 사이·카드 상하 |
| `LG` | 12px | 카드 좌우·표준 팝오버 |
| `XL` | 16px | 스티키 창 본문·상태바 좌우 |

### 4.2 시맨틱 레이아웃과 창 치수 (`theme::layout`, `domain::window`)

[창 배치](../crates/app/src/app_state/placement.rs)와 [스티키 창 좌표 규칙](../crates/domain/src/window.rs)은 논리 픽셀을 사용합니다.

| 창 | 기본 크기 | 최소 크기 | 배치 |
| --- | --- | --- | --- |
| 허브 창 | 380×580px | 320×400px | 화면 중앙에 엽니다. |
| 스티키 창 | 320×360px | 240×220px | 새 메모는 두 축 모두 100px에서 시작해 24px씩 이동하고 10슬롯마다 반복합니다. 복원 시 작업 영역에 가로 64px 이상과 창 상단 48px가 보여야 합니다. |

| 영역 | 치수와 정렬 기준 |
| --- | --- |
| 스티키 창 타이틀바 | 높이 34px, 왼쪽 8px(macOS 제외), 오른쪽 8px, 버튼 24×24px, 아이콘 14px, 간격 4px, 구분선 1×14px와 좌우 여백 2px |
| 편집기·미리보기·상태바 | **왼쪽 콘텐츠 정렬선 16px**에 일반 상태바의 아이콘 왼쪽을 맞춥니다. 좌우 16px, 본문 상하 12px, 상태바 상하 6px, 상태바 내부 간격 4px를 적용합니다. |
| 허브 창 타이틀바 | 높이 34px, 오른쪽 12px, 버튼 간격 4px |
| 허브 창 본문·목록 | 좌우·위 12px, 아래 8px, 섹션 간격 10px입니다. 목록 컨테이너의 `gap`으로 카드 사이에만 8px를 두어 마지막 카드 아래에 여백이 중복되지 않게 합니다. |
| 카드 | 좌우 12px, 상하 10px입니다. 삭제 버튼도 오른쪽 12px, 위 10px에 맞춥니다. 상단 색상 띠는 3px, 제목 행 높이는 24px, 행 내부 간격은 6px입니다. 요약 위에 4px, 체크리스트 칩 위에 6px를 둡니다. |
| 배너 | 좌우 `BANNER_X` 10px, 상하 `BANNER_Y` 6px, 내부 간격 4px |
| 배지·키캡 | 좌우 `BADGE_X` 6px, 상하 `BADGE_Y` 2px |
| 컴팩트 팝오버 | 색상 선택에 `POPOVER_COMPACT_PADDING` 8px를 적용합니다. |
| 표준 팝오버 | 삭제 확인과 허브 창 설정에 `POPOVER_PADDING` 12px를 적용합니다. 삭제 확인 최소 폭은 200px, 설정 폭은 264px입니다. 설정 섹션 간격은 12px, 단축키 행 간격은 6px입니다. |
| 스와치·열림 표시 점 | 스와치 지름은 허브 창 14px, 색상 선택 팝오버 22px입니다. 링 간격과 두께는 각각 2px입니다. 열림 표시 점은 지름 8px에 주변 여백 4px를 둡니다. |

## 5. 곡률 위계와 동심원 원칙

| `theme::radius` 토큰 또는 형태 | 반경 | 적용 대상 |
| --- | --- | --- |
| `CONTROL` | 4px | 버튼·필터 탭·체크리스트 칩·단축키 키캡·인라인 코드·인용문 오른쪽 모서리 |
| `SURFACE` | 6px | 검색 입력·오류 배너·실행 취소 배너·코드 블록·마크다운 표 |
| `CARD` | 8px | 허브 창 메모 카드·색상 선택 팝오버·삭제 확인 팝오버·허브 창 설정 팝오버 |
| `full` | 원형 | 색상 스와치·스와치 외곽 링·열림 표시 점 |

중첩할 때는 항상 **외부 반경 > 내부 반경**을 유지합니다. 카드와 팝오버는 `CARD` 8px → `CONTROL` 4px, 배너와 검색 입력은 `SURFACE` 6px → `CONTROL` 4px로 구성합니다.

원형 요소는 별도 상수 없이 `.rounded_full()`을 적용합니다. 스와치와 외곽 링의 중심을 맞추고 $R_{\text{outer}} = R_{\text{inner}} + \text{gap}(2) + \text{ring}(2)$로 계산합니다. 외부 반경은 허브 창에서 11px, 색상 선택 팝오버에서 15px입니다.

## 6. 깊이, 경계선과 상호작용 상태

| 계층 | 표면 | 깊이 표현 |
| --- | --- | --- |
| Layer 0 | 허브 창 `canvas`·스티키 창 `background` | 창의 바탕색을 유지합니다. |
| Layer 1 | `card`·배너·검색 입력 | 그림자 없이 1px 경계선과 명도 차이로 구분합니다. |
| Layer 2 | `Popover` | `.border_1()`으로 1px 테두리를 명시하고 `gpui-component` 기본 `popover_shadow`로 부양 효과를 냅니다. |

버튼 표는 전경 / 배경 순서입니다. 바탕은 버튼이 놓인 표면을 뜻합니다. 선택한 `sticky_icon_button`은 일반 호버를 건너뛰고 선택 배경을 유지합니다.

| 버튼·컨트롤 | 기본 | 호버 | 활성·선택 |
| --- | --- | --- | --- |
| `sticky_icon_button` | `muted_text` / 바탕 | `text` / `hover` | 누름 배경 `active`, 선택 시 `text` / `accent_tint` |
| `sticky_danger_button`(삭제 트리거) | `muted_text` / `header` | `danger` / `danger_bg` | `danger` / `danger_active_bg` |
| `sticky_error_action_button`(재시도·삭제 확인) | `danger` / 바탕 | `danger` / `danger_bg` | `danger` / `danger_active_bg` |
| `hub_danger_button`(카드 삭제) | `hub.muted_text` / 바탕 | `hub.danger` / `hub.danger_bg` | `hub.danger` / `hub.danger_active_bg` |
| 스와치 외곽 링 | 투명 | 비선택 시 해당 창의 `muted_text` 60% | 해당 창의 `text` |

삭제 확인 팝오버의 `삭제` 확인 버튼 테두리는 `danger_border`로 강조합니다. 스와치 호버 링은 `layout::SWATCH_HOVER_RING_OPACITY`를 따릅니다.

### 6.1 스티키 창 타이틀바 배치와 동작

| 위치 | 왼쪽부터 표시하는 순서 |
| --- | --- |
| 왼쪽 | `+ 새 메모` |
| 오른쪽 | `색상` · `상단 고정` · `메모 목록` · `삭제` |
| 오른쪽 끝(macOS 제외) | `구분선` · `닫기` |

타이틀바에는 `미리보기` 버튼을 두지 않습니다. 편집과 마크다운 미리보기는 기존 단축키 `Ctrl+E`(macOS에서는 `⌘E`)로 전환합니다.

내용이 있는 메모에서 `삭제`를 누르면 삭제 확인 팝오버를 엽니다. 빈 메모는 `삭제`를 누르면 확인 팝오버 없이 즉시 삭제합니다. 빈 메모의 창을 닫을 때도 메모를 자동으로 삭제해 메모 목록에 남기지 않습니다.

## 7. 컴포넌트 규격

### 7.1 스티키 창

| 구성 요소·상태 | 표시와 동작 |
| --- | --- |
| 타이틀바 | `TitleBar::window_controls(false)`를 유지하고 `header` 배경과 하단 1px `border`를 적용합니다. 버튼 배치와 삭제·닫기 동작은 6.1절을 따릅니다. |
| 상단 고정 버튼 | 다음 동작에 따라 툴팁에 `상단 고정` 또는 `상단 고정 해제`를 표시합니다. |
| 닫기 버튼(macOS 제외) | `창 닫기` 툴팁과 일반 호버 스타일을 적용해 삭제 버튼과 구분합니다. |
| 삭제 확인 팝오버 | `background` 위에 `이 메모를 삭제할까요?`를 `LABEL`로 표시합니다. 오른쪽에 `취소`와 `삭제`를 배치합니다. 취소하면 팝오버만 닫고 삭제하면 팝오버를 닫은 뒤 메모를 휴지통으로 보냅니다. |
| OS 창 제목·편집기 | 메모별로 `base::Textarea`·`TextareaState`·`InputEditorStyle`을 유지합니다. 메모 제목에 맞춰 OS 창 제목을 `<메모 제목> - Sticky Memo`로 갱신합니다. 편집기 플레이스홀더는 `메모를 입력하세요`입니다. |
| 색상 선택 팝오버 | 6색 스와치를 지름 22px, 테두리 1px로 표시하고 각각의 툴팁에 2.2절의 색상명을 표시합니다. 선택한 색에는 2px 간격을 두고 2px 외곽 링을 그리며 중앙에 체크 아이콘을 표시합니다. |
| 상태바·일반 | 오류가 없고 체크리스트 항목이 1개 이상일 때만 상단 1px `border` 아래에 진행률(예시 `2/3 완료`)을 `muted_text`로 표시합니다. 자동 저장 상태는 표시하지 않습니다. |
| 상태바·오류 | 진행률을 숨기고 작업 오류에는 `다시 시도`와 닫기 버튼(툴팁 `알림 닫기`)을 제공합니다. 저장 실패 시 `메모를 저장하지 못했습니다.`, 닫기 실패 시 `창을 닫지 못했습니다.`와 함께 `다시 시도`만 제공합니다. 작업 오류가 함께 발생하면 작업 오류를 위에 표시합니다. |

오류 상태바에는 1px 상단선(`danger_border`)을 두고 문구와 재시도 버튼에 `danger`를 적용합니다. 문구 대비를 4.5:1 이상으로 유지하기 위해 내장 6색은 본문(`background`) 위에, 다크 종이는 더 어두운 헤더(`header`) 위에 오류 틴트(`danger_bg`)를 합성합니다.

#### 마크다운 미리보기

| 요소 | 표현 기준 |
| --- | --- |
| 제목 | 3절의 `MD_H1`부터 `MD_H6`까지 단계별 서식을 적용합니다. 위쪽 패딩은 H1·H2에 8px, H3에 6px, H4~H6에 4px를 둡니다. 아래쪽 패딩은 H1에 4px, 나머지에 2px를 둡니다. |
| 문단 | `TextViewStyle::with_paragraph_gap`은 `Rems`를 받으므로 `MARKDOWN_PARAGRAPH_GAP_REMS`를 `space::MD_PLUS / 16.0`으로 계산합니다. 기본 16px 기준 **`0.625rem` = 10px**로 2px 격자에 맞춥니다. |
| 인용문 | `surface_subtle` 위에 `muted_text`로 표시합니다. 왼쪽에 3px `quote_border`를 두고 오른쪽 모서리는 반경 4px로 처리합니다. 안쪽 여백은 왼쪽 12px, 오른쪽 10px, 상하 6px로 설정합니다. |
| 코드 블록 | `surface_subtle` 배경, 1px `border`, 반경 6px와 좌우 12px·상하 8px 여백을 적용합니다. 글자 크기는 13px, 행간은 20px로 설정합니다. |
| 인라인 코드 | `surface_subtle` 배경, 반경 4px와 좌우 4px 여백을 적용합니다. 글자 크기는 13px로 설정하고 본문 행간을 유지합니다. |
| 표 | `background` 배경에 1px `border`와 반경 6px를 적용합니다. 헤더는 `surface_subtle`과 SemiBold로 강조하고 호버한 행에는 `hover`를 적용합니다. |
| 링크 | 기본 상태에는 `link`, 호버 상태에는 `link_hover`를 적용합니다. |

### 7.2 허브 창

화면에서는 허브 창(`NoteHubView`)을 `메모 목록`으로 표시합니다.

| 구성 요소·상태 | 표시와 동작 |
| --- | --- |
| 타이틀바 | `hub.canvas` 배경과 하단 1px `hub.card_border`를 적용합니다. 제목은 `Sticky Memo`(`TITLE`)로 표시하고 오른쪽에는 `설정`(⚙)과 `새 메모`(+) 버튼만 배치합니다. |
| 설정 팝오버 | `시작 시 자동 실행` 스위치(`Switch`)와 로컬·전역 단축키 목록을 구분선으로 나눕니다. `단축키`에는 `CAPTION_STRONG`, 설명에는 `BODY_SM`, 키캡에는 `CAPTION`을 적용합니다. |
| 검색 | 검색 입력에 `hub.card` 배경과 반경 6px를 적용하고 플레이스홀더로 `메모 검색`을 표시합니다. 검색 입력에서 `Esc`를 누르면 검색어를 지웁니다. |
| 필터 | 검색 입력 아래에 `전체`·`고정` 버튼과 지름 14px의 6색 스와치를 배치합니다. `전체`에는 전체 메모를 보여 준다는 안내를, `고정`에는 `상단 고정 메모만 보기`를 툴팁으로 표시합니다. 선택한 색에는 2px 외곽 링을, 오른쪽에는 메모 개수를 12px `hub.muted_text`로 표시합니다. |
| 카드·기본 | `hub.card` 배경에 1px `hub.card_border`, 반경 8px와 메모 색상(`swatch`)의 상단 띠 3px를 적용합니다. 내용을 클릭하면 스티키 창을 열고 오른쪽 삭제 버튼을 클릭하면 메모를 휴지통으로 보냅니다. |
| 카드·호버 | 배경을 `hub.card_hover`, 경계선을 `hub.card_hover_border`로 바꿉니다. 삭제 버튼에 호버하면 `hub.danger_bg` 위에 `hub.danger`로 아이콘을 표시합니다. |
| 카드 1행 | 본문 첫 유효 줄에서 제목을 추출하고 제목이 비면 `제목 없는 메모`를 표시합니다. 메모 상태에 따라 핀 아이콘(툴팁 `상단 고정됨`)과 열림 표시 점(8px, 툴팁 `화면에 열려 있음`)을 추가하고 오른쪽에 상대 시각(12px)을 표시합니다. |
| 카드 2행 | 첫 유효 줄 다음에 내용이 있을 때만 본문 요약을 `BODY_SM`과 `hub.secondary_text`로 표시합니다. 빈 요약은 생략합니다. |
| 카드 하단 | 체크리스트 항목이 있을 때만 진행률 칩을 12px로 표시하고 툴팁으로 체크리스트 진행 상황을 안내합니다. |
| 실행 취소 배너 | 삭제 직후 `hub.card` 배경에 1px `hub.card_border`를 두고 `hub.text`로 `메모를 삭제했습니다.` 문구를 표시합니다. `실행 취소`·`닫기` 버튼을 제공합니다. 복원에 실패하면 오류 배너에 `메모를 복원하지 못했습니다.`를 표시합니다. |
| 오류 배너 | `hub.danger_bg` 배경에 1px `hub.danger_border`와 반경 6px를 적용합니다. `hub.danger` 문구와 `닫기` 버튼을 표시합니다. 목록을 불러오지 못했고 기존 메모가 화면에 남아 있을 때만 `다시 불러오기` 버튼을 추가합니다. |

빈 상태에서는 마침표 없는 제목 아래에 보조 안내와 버튼 하나를 표시합니다. 세 상태의 버튼은 모두 `.small()`로 통일합니다. 목록을 불러오지 못해 표시할 메모가 없으면 목록 오류 배너를 생략합니다.

| 빈 상태 | 제목 | 보조 안내 내용 | 버튼 |
| --- | --- | --- | --- |
| 목록 로드 실패 | 메모 목록을 불러오지 못했습니다 | 잠시 후 다시 시도해 주세요. | `다시 불러오기` |
| 메모 없음 | 아직 메모가 없습니다 | 새 메모를 만들어 화면에 붙여 두세요. | `새 메모`(주요 버튼) |
| 필터·검색 결과 없음 | 일치하는 메모가 없습니다 | 검색어나 필터를 바꾸거나 초기화해 보세요. | `필터 초기화`(보조 버튼) |

## 8. 접근성과 시각 품질

### 8.1 WCAG 2.2 AA 대비 기준

스티키 창은 내장 라이트 6색과 테스트용 다크 종이로, 허브 창은 Light와 Dark 두 모드로 최소 대비를 검증합니다. 링크의 다크 기준과 마크다운 체크 아이콘의 6.0:1, 배지의 7.0:1은 앱에서 강화한 기준입니다.

반투명 색상은 실제 배경에 합성한 뒤 대비를 계산합니다. 위험 동작의 기본 상태는 바탕 그대로, 호버는 바탕에 `danger_bg`, 활성은 바탕에 `danger_active_bg`를 각각 합성합니다. 재시도의 바탕은 이미 오류 틴트를 합성한 `error_surface()`입니다. 모든 종이에서 재시도·삭제·삭제 확인의 각 상태는 4.5:1 이상을 유지합니다.

| 대상 | 전경·요소 | 배경·상태 | 최소 대비 |
| --- | --- | --- | --- |
| 스티키 창 | `text`·`muted_text` | `background`·`header`·`surface_subtle` | 4.5:1 |
| 스티키 창 | `link`·`link_hover` | `background` | 내장 라이트 6색 4.5:1, 다크 종이 6.0:1 |
| 스티키 창 | 마크다운 체크 아이콘(라이트 흰색, 다크 검정) | `link` | 6.0:1 |
| 스티키 창 | `danger` | `background`·`header`·오류 상태바 합성 배경 | 4.5:1 |
| 스티키 창 | 오류 재시도(`danger`) | `error_surface()` 위 기본·호버·활성 | 4.5:1 |
| 스티키 창 | 삭제 트리거(기본 `muted_text`, 호버·활성 `danger`) | `header` 위 기본·호버·활성 | 4.5:1 |
| 스티키 창 | 삭제 확인 버튼(`danger`) | `background` 위 기본·호버·활성 | 4.5:1 |
| 스티키 창 | 커서·입력 안내 | 편집기 배경 | 4.5:1 |
| 스티키 창 | 선택 영역 텍스트 | `background` 위에 `selection`을 합성한 표면 | 4.5:1 |
| 스티키 창 | 스와치 선택 체크(`text`) | `swatch` | 3.0:1 |
| 스티키 창 | 선택 스와치 외곽 링(`text`) | `background`·`header` | 3.0:1 |
| 허브 창 | `text`·`secondary_text`·`muted_text` | `canvas`·`card`·`card_hover` | 4.5:1 |
| 허브 창 | 선택 스와치 외곽 링(`text`) | `canvas` | 3.0:1 |
| 허브 창 | `badge_text` | `badge_bg` | 7.0:1 |
| 허브 창 | `danger` | `canvas`·`card`·`canvas` 위에 `danger_bg`를 합성한 오류 배너 | 4.5:1 |
| 허브 창 | 삭제 아이콘(`danger`) | `card_hover` 위 호버·활성 | 4.5:1 |
| 허브 창 | 6색 열림 표시 점 | `card`·`card_hover` | 3.0:1 |

열림 표시 점은 카드 기본·호버 표면 모두에서 대비가 3.0:1 이상일 때만 메모의 `swatch` 색상을 사용합니다. 한쪽이라도 기준에 미달하면 Light에서는 `#282830`, Dark에서는 `#FFFFFF`로 대체합니다.

### 8.2 시각 품질·반응형 판정 기준

- DPI 배율 100%·125%·150%에서 최소 크기(스티키 창 240×220px, 허브 창 320×400px)까지 창을 줄여도 정렬선과 경계선이 맞고 글자와 아이콘이 잘리지 않습니다.
- Light/Dark 전환 시 허브 창은 즉시 바뀌고 스티키 창은 메모별 종이 색상을 유지합니다.
- 한글 IME 조합 중에도 본문 행간은 22px를 유지하고 받침과 커서가 잘리지 않습니다.
- 종이 6색 모두에서 편집과 미리보기의 본문 정렬선이 일치하고 표 헤더와 행 호버가 구별됩니다.
- `TitleBar`의 모든 버튼 그룹에 `.occlude()`를 적용합니다. Windows에서 타이틀바의 `상단 고정`·`창 닫기` 버튼을 클릭하면 창이 끌리지 않고 해당 동작이 실행됩니다.

## 9. 권장·금지 규칙(Do's & Don'ts) 및 참고 자료

| 권장(Do) | 금지(Don't) |
| --- | --- |
| `theme::{space, layout, radius, typography}`와 `palette`에서 재노출한 `theme::hub_surface`·`theme::sticky_theme`을 사용합니다. | 뷰에 치수나 RGB/RGBA 값을 직접 쓰지 않습니다. |
| 역할에 맞는 `TypeScale`을 선택합니다. | 개별 뷰에서 굵기를 임의로 덮어쓰지 않습니다. |
| 모든 팝오버에 `.border_1()`을 명시합니다. | 테두리 색만 지정하고 두께를 생략하지 않습니다. |
| 위험 동작은 상태별 버튼 함수와 공통 위험색을 사용합니다. | `danger`에 불투명도를 임의로 추가하지 않습니다. |
| 표 셀 배경을 비워 `table_head`와 `table_row_hover`를 유지합니다. | `TextViewStyle::with_table_cell`에 불투명한 `bg`를 지정하지 않습니다. |
| `TitleBar` 안의 모든 버튼 그룹에 `.occlude()`를 적용합니다. | 드래그 영역이 클릭을 가로채게 두지 않습니다. |
| 메모별 편집기 스타일을 유지합니다. | 종이 색상에 맞춰 전역 테마를 바꾸지 않습니다. |
| `window.observe_window_appearance`에서 `theme::sync_system_appearance_if_changed`를 사용합니다. | OS 외관이 그대로일 때 `Theme::sync_system_appearance`를 호출하지 않습니다. |

### 참고 자료

- Microsoft Fluent 2 Design System의 [Typography](https://fluent2.microsoft.design/typography), [Elevation](https://fluent2.microsoft.design/elevation), [Color](https://fluent2.microsoft.design/color)를 참고합니다.
- WCAG 2.2 AA의 [1.4.3 Contrast (Minimum)](https://www.w3.org/TR/WCAG22/#contrast-minimum)과 [1.4.11 Non-text Contrast](https://www.w3.org/TR/WCAG22/#non-text-contrast)를 따릅니다.
- 구현 책임과 용어는 [아키텍처 설계](architecture.md)와 [Rust · GPUI 개발 컨벤션](conventions.md)을 따릅니다.
