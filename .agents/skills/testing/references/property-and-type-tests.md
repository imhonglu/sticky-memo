# 속성 기반 테스트와 타입 테스트

## 공허한 속성 피하기

슬러그의 멱등성·허용 문자만 검사하면 항상 `""`를 반환해도 통과할 수 있습니다. 영숫자 보존 계약은 매 실행에서 확인합니다.

- 대부분의 입력을 버리는 필터 대신 제약에 맞는 생성기를 씁니다.
- 두 임의 문자열 사이에 `fc.stringMatching(/^[A-Za-z0-9]+$/u)`로 만든 비어 있지 않은 토큰을 넣습니다.
- 결과에 영숫자가 남는지 단언해 빈 문자열과 구분자뿐인 결과를 거부합니다.
- 빈 입력과 공백뿐인 입력은 명세에 따라 별도 사례로 고정합니다.

## fast-check 비동기 경합

1. `fc.asyncProperty(fc.scheduler(), ...)` 콜백에서 실행·반례 축소마다 인스턴스와 상태를 새로 만듭니다.
2. 응답 함수를 `scheduler.scheduleFunction`으로 감쌉니다. 반환된 Promise의 완료 순서만 제어하며 호출 순서·외부 I/O는 제어하지 않습니다.
3. 서로 다른 두 요청을 차례로 시작합니다. 스케줄러 구동 전 하나라도 직접 `await`하면 교착될 수 있습니다.
4. 콜백에서 `await scheduler.waitFor(Promise.all([first, last]))`로 두 작업을 완료합니다.
5. 마지막 요청 우선 계약이면 첫 요청이 늦게 끝나도 화면에 마지막 요청값이 남는지 단언합니다.

테스트 본문은 `await fc.assert(property)`로 비동기 검증과 실패 시 반례 축소까지 기다립니다.

## 플러그인 격리와 반례 재현

- 설치 버전의 지원 여부를 확인하고 격리가 필요한 실행에만 옵션을 적용합니다.
- `noDefaultPlugins: true`는 기본 플러그인을, `noGlobalPlugins: true`는 전역 등록 플러그인을 제외합니다.
- 실패한 `seed`·`path`로 `fc.assert(property, { seed, path })`를 재실행합니다. 경합은 요청·완료 순서도 기록합니다.
- 축소된 최소 반례를 독립 회귀 사례로 남긴 뒤 임시 시드 고정을 제거합니다.

[fast-check 실행 옵션](https://fast-check.dev/docs/configuration/) · [경합 조건 테스트](https://fast-check.dev/docs/advanced/race-conditions/)

## TypeScript 공개 타입 계약

`expectTypeOf`의 기대 타입은 호출자 계약에서 구합니다. 구현의 `ReturnType`을 쓰면 잘못된 변경도 따라갑니다.

- `.toEqualTypeOf<T>()`는 정확한 일치로 유니온 멤버 추가·누락을 잡습니다.
- `.toExtend<T>()`는 실제 타입을 `T`에 할당할 수 있는지 검사합니다. 폐기된 `.toMatchTypeOf()`를 대체합니다.
- `.toMatchObjectType<T>()`는 선택한 속성의 타입만 대조하고 추가 필드를 허용합니다.

공개 제네릭은 구체적 입력으로 값과 추론 타입을 함께 확인합니다. 빈 입력에서 반환할 수 있는 `undefined`도 포함합니다.
Vitest 런타임은 타입 오류를 검사하지 않으므로 사례 수집과 파일의 타입 진단 포함 여부를 따로 확인합니다.

[Vitest 타입 테스트](https://vitest.dev/guide/testing-types) · [expectTypeOf](https://vitest.dev/api/expect-typeof)
