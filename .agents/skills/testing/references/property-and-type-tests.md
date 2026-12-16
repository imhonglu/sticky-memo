# 속성 기반 테스트와 타입 테스트

## 공허한 속성 피하기

슬러그의 멱등성과 허용 문자만 검사하면 항상 `""`를 반환해도 통과할 수 있습니다.
영숫자를 보존해야 한다면 매 실행에서 이 조건을 실제로 검증합니다.

- 입력을 대부분 버리는 필터 대신 제약을 만족하는 생성기를 씁니다.
- `fc.stringMatching(/^[A-Za-z0-9]+$/u)`로 비어 있지 않은 토큰을 생성해 두 임의 문자열 사이에 넣습니다.
- 정규화 결과에 영숫자가 남는지 단언합니다. 빈 문자열과 구분자만 남은 결과를 모두 거부합니다.
- 빈 입력과 공백만 있는 입력의 기대값은 제품 명세에 따라 각각 별도 사례로 고정합니다.

## fast-check 비동기 경합

1. `fc.asyncProperty(fc.scheduler(), ...)` 콜백 안에서 매 실행과 반례 축소(shrink)마다 대상 인스턴스와 상태를 새로 만듭니다.
2. `scheduler.scheduleFunction`으로 응답 함수를 감쌉니다. 반환된 Promise의 완료 순서만 제어하며 호출 순서와 외부 I/O는 제어하지 않습니다.
3. 서로 다른 요청을 차례로 시작해 두 Promise를 확보합니다. 스케줄러를 구동하기 전에 하나라도 직접 `await`하면 교착될 수 있습니다.
4. 콜백 안에서 `await scheduler.waitFor(Promise.all([first, last]))`로 두 작업을 끝까지 진행합니다.
5. 마지막 요청 우선(last-request-wins) 계약이라면 첫 요청이 늦게 끝나도 화면에 마지막으로 요청한 값이 표시되는지 단언합니다.

테스트 본문에서도 `await fc.assert(property)`로 비동기 검증과 실패 시 반례 축소가 끝날 때까지 기다립니다.

## 플러그인 격리와 반례 재현

- 설치 버전에서 지원하는 옵션을 확인하고 영향을 분리할 실행에만 적용합니다.
- `noDefaultPlugins: true`는 기본 플러그인을, `noGlobalPlugins: true`는 전역 등록 플러그인을 제외합니다.
- 실패 출력의 `seed`와 `path`를 `fc.assert(property, { seed, path })`에 전달합니다. 동시성 실패는 요청과 완료 순서도 기록합니다.
- 축소된 최소 반례를 독립 회귀 사례로 남긴 뒤 임시 시드 고정을 제거합니다.

[fast-check 실행 옵션](https://fast-check.dev/docs/configuration/) · [경합 조건 테스트](https://fast-check.dev/docs/advanced/race-conditions/)

## TypeScript 공개 타입 계약

`expectTypeOf`의 기대 타입은 호출자 계약에서 독립적으로 작성합니다.
구현의 `ReturnType`을 기대 타입으로 쓰면 잘못된 반환 타입 변경도 따라갑니다.

- `.toEqualTypeOf<T>()`는 정확한 일치를 검사해 유니온 멤버의 추가와 누락을 모두 잡습니다.
- `.toExtend<T>()`는 실제 타입을 `T`에 할당할 수 있는지 검사합니다. 폐기된 `.toMatchTypeOf()`를 대체합니다.
- `.toMatchObjectType<T>()`는 선택한 속성의 타입을 대조하고 나머지 필드는 허용합니다.

공개 제네릭은 구체적인 입력으로 호출해 값과 추론 타입을 함께 확인합니다. 빈 입력에서 반환할 수 있는 `undefined`도 포함합니다.
Vitest 런타임 실행은 타입 오류를 검사하지 않습니다. 런타임 사례 수집과 해당 파일의 타입 진단 포함 여부를 별도로 확인합니다.

[Vitest 타입 테스트](https://vitest.dev/guide/testing-types) · [expectTypeOf](https://vitest.dev/api/expect-typeof)
