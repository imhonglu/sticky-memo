# 브라우저 테스트

## 실행 환경과 API

- 입력·렌더링은 실제 브라우저에 컴포넌트를 마운트해 검증합니다.
- 쿠키·CORS·서비스 워커·인증·라우팅은 해당 정책을 적용한 실제 앱에서 E2E로 검증합니다.
- `@vitest/browser-playwright` 또는 `@vitest/browser-webdriverio`의 버전을 설치된 Vitest와 맞춥니다.
- Playwright 프로바이더는 `browser.provider`에 `playwright()`를 설정하고 `browser.instances`에 실행할 브라우저를 지정합니다.
- 브라우저 테스트 파일을 브라우저 프로젝트의 수집 범위와 타입 진단에 포함하고 Node.js 프로젝트에서 제외합니다.
- Vitest에서는 `vitest/browser`의 `page`·`userEvent`와 Vitest의 `expect.element`를 사용합니다.
- Playwright Test에서는 `@playwright/test`의 `test`가 제공하는 `page`와 같은 패키지의 `expect`를 사용합니다.

[Vitest 브라우저 모드](https://vitest.dev/guide/browser/) · [Playwright 프로바이더](https://vitest.dev/guide/browser/playwright)

## 조작과 상태 전이

- Vitest 5는 기본적으로 텍스트를 정확히 대조합니다(`browser.locators.exact: true`). 단일 요소 조작은 여러 요소가 일치하면 실패합니다.
- 역할과 접근성 이름이 같으면 행이나 대화상자로 검색 범위를 좁힙니다. `first()`로 중복을 숨기지 않습니다.
- 로케이터 조작을 `await`하고 화면에 나타날 결과를 단언합니다. 강제 클릭·합성 이벤트·고정 대기를 사용하지 않습니다.
- 키보드로 대화상자를 열어 초기 포커스와 Tab 이동을 확인합니다. Escape 후 닫힘과 호출 버튼으로의 포커스 복귀를 각각 단언합니다.
- 응답을 보류해 대기 표시와 중복 제출 차단을 확인합니다. 성공·실패 응답을 각각 보내 최종 상태와 실패 후 재시도를 검증합니다.
- 브레이크포인트 직전·직후와 좁은 화면에서 메뉴를 열고 주요 동작을 완료해 가리거나 잘린 컨트롤을 찾습니다.
- 같은 `document`를 바꾸는 사례는 직렬로 실행합니다. 렌더러가 만든 DOM을 먼저 제거한 뒤 캐시와 응답 모킹을 복원합니다.

## 접근성 검증

Playwright Test의 `toMatchAriaSnapshot()`은 안정적인 하위 트리에만 적용합니다.
역할·이름·순서의 변경을 요구사항과 대조한 뒤 스냅샷을 갱신합니다.
`axe-core`로 자동 검사를 보완하고 실제 상호작용·읽기 순서·키보드 탐색은 따로 확인합니다.

[ARIA 스냅샷](https://playwright.dev/docs/aria-snapshots) · [접근성 테스트](https://playwright.dev/docs/accessibility-testing)

## 실패 추적

- 실패 기록만 남기려면 Vitest의 Playwright 프로바이더는 `browser.trace`를, Playwright Test는 `use.trace`를 `"retain-on-failure"`로 설정합니다.
- `npx playwright show-trace trace.zip`으로 [Trace Viewer](https://playwright.dev/docs/trace-viewer)를 열어 실패 전후의 DOM·응답·콘솔을 대조합니다.
- 공유 전 추적 파일의 인증 정보·입력값 등 민감 정보를 마스킹합니다.
