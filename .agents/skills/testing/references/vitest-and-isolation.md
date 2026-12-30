# Vitest 픽스처와 자원 격리

## 정리 시점과 Builder 실패 경로

- `beforeEach` 안의 `using`·`await using`은 훅 종료 시 해제되어 테스트 본문까지 유지되지 않습니다.
- 본문까지 쓸 자원은 획득 즉시 사례 컨텍스트의 `onTestFinished`에 정리를 등록합니다. `afterEach` 뒤에 등록 역순으로 실행됩니다.
- Vitest 5 Builder의 `test.extend` 픽스처 함수는 두 번째 인자 `onCleanup`을 픽스처당 한 번만 호출할 수 있습니다.
- 여러 자원은 [AsyncDisposableStack](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/AsyncDisposableStack)에 모아 `onCleanup`에 스택 해제만 등록합니다. 빈 스택은 다시 해제해도 안전합니다.
- **Vitest 5.1 준비 실패** — 값 반환 전 실패하면 `onCleanup`이 누락될 수 있습니다. `catch`에서 `await stack.disposeAsync()` 후 준비 오류를 다시 던집니다.
- **해제도 실패** — `new SuppressedError(cleanupError, setupError)`를 던지고 준비 오류가 `.suppressed`에 남는지 검증합니다.

[테스트 컨텍스트와 픽스처](https://vitest.dev/guide/test-context) · [정리 훅](https://vitest.dev/api/hooks.html#ontestfinished)

## 공유 범위

- 고비용 템플릿은 `scope: "file"`로 한 번 준비하고 사례별 사본만 수정합니다.
- `scope: "worker"`의 파일 간 재사용 여부는 실행 풀·파일 격리 설정별로 확인합니다.
- DB는 사례별 스키마·트랜잭션으로 격리합니다. 롤백되지 않는 다른 연결의 쓰기와 파일 변경은 따로 정리합니다.

## 동시 실행과 모킹

- 전역 모킹·환경 변수·가짜 시계 변경은 직렬로 실행합니다. 상위 동시성은 `{ concurrent: false }`로 해제합니다. Vitest 5.1.2에는 `describe.sequential`이 없습니다.
- Vitest 5 기본값 [`clearMocks: true`](https://vitest.dev/config/clearmocks)에서는 다른 사례 시작 시 대기 중인 사례의 로컬 `vi.fn().mock.calls`까지 초기화될 수 있습니다.
- 동시 실행은 컨텍스트의 `{ expect }`로 단언합니다. 호출 인자는 클로저로 사례별 배열에 기록하거나 직렬로 검증합니다.
- `vi.mock`은 import 앞으로 호이스팅되므로 팩토리 참조값은 `vi.hoisted`에서 준비합니다.
- `vi.mocked`는 타입만 바꿉니다. 외부 모킹은 같은 모듈 내부의 직접 호출을 대체하지 못합니다.
- `mockClear()`는 호출 기록만, `mockReset()`은 구현까지 초기화합니다. `mockRestore()`는 `vi.spyOn`으로 바꾼 메서드를 복원합니다.
- 모듈 캐시를 초기화해도 모킹 등록은 남습니다.
- 환경·전역·시계 변경 즉시 `onTestFinished`에 각각 `vi.unstubAllEnvs()`·`vi.unstubAllGlobals()`·`vi.useRealTimers()` 복구 콜백을 등록합니다.

[병렬 실행](https://vitest.dev/guide/parallelism) · [모듈 모킹](https://vitest.dev/guide/mocking/modules) · [복구 API](https://vitest.dev/api/vi)

## 시계와 자식 프로세스

- `vi.setSystemTime`은 타이머 콜백을 실행하지 않습니다. 콜백까지 진행하려면 `await vi.advanceTimersByTimeAsync(ms)`를 씁니다.
- 부모의 가짜 시계는 자식에 전달되지 않습니다. 자식 준비 신호 후 신호 처리·유휴 타임아웃을 실시간으로 검증합니다.
- 기동과 작업 기한을 구분합니다. 종료 코드가 `0`이어도 취소·신호 종료 시 출력을 성공으로 쓰지 않는지, 스트림이 닫히는지 확인합니다.

## 타임아웃과 실패 뒤 정리

테스트 타임아웃만으로 진행 중인 작업이 취소되지는 않습니다.

1. 취소를 요청하고 단언이 실패해도 `finally`에서 `Promise.withResolvers()`로 만든 게이트를 엽니다.
2. `await Promise.allSettled(tasks)`로 모든 작업의 종료를 기다려 뒤늦은 쓰기를 막습니다.
3. 스트림과 서버의 종료를 기다린 뒤 임시 자원을 회수합니다.
4. 거부 결과를 각각 검사해 의도한 취소와 이미 단언한 실패 외의 오류를 전파합니다.

실행 풀·격리 설정은 [성능 측정](https://vitest.dev/guide/improving-performance)에서 이득을 확인하고 파일 순서를 섞어도 상태가 누출되지 않을 때만 변경합니다.
