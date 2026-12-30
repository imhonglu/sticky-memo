# 브라우저 테스트

## 실행 환경과 API

- 입력·렌더링은 실제 브라우저에 마운트한 컴포넌트에서, 쿠키·CORS·서비스 워커·인증·라우팅은 정책을 적용한 실제 앱에서 E2E로 검증합니다.
- `@vitest/browser-playwright`·`@vitest/browser-webdriverio`는 Vitest와 버전을 맞춥니다.
- Playwright는 `browser.provider`에 `playwright()`를, `browser.instances`에 대상 브라우저를 지정합니다.
- 브라우저 파일은 브라우저 프로젝트의 수집·타입 진단에 포함하고 Node.js 프로젝트에서 제외합니다.
- **Vitest** — `vitest/browser`의 `page`·`userEvent`와 Vitest의 `expect.element`를 씁니다.
- **Playwright Test** — `@playwright/test`의 `test`가 제공하는 `page`와 같은 패키지의 `expect`를 씁니다.
- **Vitest Browser Mode** — 불변 ESM 네임스페이스 import에는 `vi.spyOn`을 적용할 수 없으므로 [`vi.mock("./mod", { spy: true })`](https://vitest.dev/guide/mocking/modules)를 씁니다.

[Vitest 브라우저 모드](https://vitest.dev/guide/browser/) · [Playwright 프로바이더](https://vitest.dev/guide/browser/playwright)

## 조작과 상태 전이

- Vitest 5는 기본적으로 텍스트를 정확히 대조합니다(`browser.locators.exact: true`).
- 단일 조작은 여러 요소가 일치하면 실패합니다. 역할·이름이 겹치면 `first()`로 숨기지 말고 행·대화상자로 범위를 좁힙니다.
- 강제 클릭·합성 이벤트·고정 대기 없이 로케이터 조작을 `await`하고 결과를 단언합니다.
- 키보드로 대화상자를 열어 초기 포커스·Tab 이동과 Escape 후 닫힘·호출 버튼 포커스 복귀를 확인합니다.
- 응답을 보류해 대기 표시·중복 제출 차단을 확인하고 성공·실패 상태와 실패 후 재시도를 검증합니다.
- 브레이크포인트 전후와 좁은 화면에서 메뉴 조작 중 컨트롤이 가리거나 잘리는지 확인합니다.
- 같은 `document` 변경은 직렬로 실행하고 렌더러 DOM 제거 후 캐시·응답 모킹을 복원합니다.

## 접근성 검증

Playwright Test의 `toMatchAriaSnapshot()`은 안정적인 하위 트리에만 쓰고 역할·이름·순서 변경을 요구사항과 대조한 뒤 갱신합니다.
`axe-core` 검사와 별도로 상호작용·읽기 순서·키보드 탐색을 확인합니다.

[ARIA 스냅샷](https://playwright.dev/docs/aria-snapshots) · [접근성 테스트](https://playwright.dev/docs/accessibility-testing)

## 실패 추적

- 실패만 기록하려면 Vitest Playwright의 `browser.trace` 또는 Playwright Test의 `use.trace`를 `"retain-on-failure"`로 설정합니다.
- `npx playwright show-trace trace.zip`으로 [Trace Viewer](https://playwright.dev/docs/trace-viewer)를 열어 실패 전후의 DOM·응답·콘솔을 대조합니다.
- 공유 전 추적 파일의 인증 정보·입력값 등 민감 정보를 마스킹합니다.
