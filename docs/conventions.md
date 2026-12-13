# Rust · GPUI 개발 컨벤션 가이드

Rust를 처음 접하는 개발자(특히 TypeScript/JavaScript 경험자)가 `sticky-memo` 저장소의 규칙과 idioms를 빠르게 이해하고 일관되게 코드를 작성하기 위한 가이드입니다.

## 1. TypeScript에서 Rust로 넘어올 때 핵심 대응표

| 개념 | TypeScript | Rust (`sticky-memo` 규칙) |
| --- | --- | --- |
| null / undefined | `T \| null \| undefined` | `Option<T>` (`Some(v)` / `None`) |
| 예외 처리 | `try { ... } catch (e)` | `Result<T, E>` + `?` 연산자 전파 |
| 라이브러리 오류 타입 | 커스텀 `Error` 서브클래스 | `thiserror::Error` 열거형 (`domain`·`storage`·`platform`) |
| 앱 최상위 오류 | 최상위 `catch` | `anyhow::Result` (`app` 바이너리 경계) |
| 인터페이스 / 다형성 | `interface NoteRepo` | `trait NoteRepository` |
| 불변 기본값 | `const` / `readonly` | 기본 불변 `let x`, 가변만 `let mut x` |
| 런타임 예외 유발 금지 | 비안전 단언 `!` 지양 | 프로덕션 코드 `unwrap()`·`expect()`·`panic!()` 금지(Clippy `deny`) |
| 패키지 / 모노레포 | `pnpm` workspace | Cargo workspace (`crates/*`, `resolver = "3"`) |

## 2. 크레이트 경계와 의존 방향

이 저장소는 **단방향 4-Crate 워크스페이스**를 강제합니다.

```text
sticky-memo-app (GPUI UI · 바이너리)
  ├── sticky-memo-storage (SQLite WAL + FTS5)
  │     └── sticky-memo-domain (순수 모델 · 마크다운 · 창 좌표 규칙)
  └── sticky-memo-platform (Win32 FFI · 트레이 · 핫키 · macOS 개발 어댑터)
        └── sticky-memo-domain
```

- **`domain`**: OS·파일시스템·DB·GPUI 의존성이 전혀 없는 순수 Rust 크레이트입니다. 새 업무 규칙이나 데이터 불변식은 항상 여기부터 정의합니다.
- **`storage`**: `NoteRepository` 트레이트와 SQLite 구현을 소유합니다. UI나 Win32 코드를 알지 못합니다.
- **`platform`**: OS별 API를 트레이트와 `#[cfg(target_os = "windows")]` 뒤로 숨깁니다. macOS에서도 `cargo run`과 UI 개발이 가능하도록 비-Windows 구현(개발 어댑터)을 함께 유지합니다.
- **`app`**: `gpui-kit` 기반 멀티 윈도우 UI와 상태 조율(`AppStore`)만 담당합니다. SQL 문자열이나 Win32 FFI를 직접 작성하지 않습니다.

> **왜 크레이트를 나누는가?**
> `gpui-kit`은 그래픽·UI 의존성이 커서 첫 컴파일과 재링크 비용이 큽니다. `domain`·`storage`·`platform`을 분리하면 업무 로직과 SQLite 검색 테스트(`cargo nextest run -p sticky-memo-domain -p sticky-memo-storage`)가 GPUI를 다시 빌드하지 않고 수 초 안에 끝납니다.

## 3. 오류 처리와 `unsafe` 규칙

### 오류 처리

- **라이브러리 크레이트(`domain`, `storage`, `platform`)**: 호출자가 분기할 수 있는 도메인별 `Error` 열거형을 `thiserror`로 정의합니다.
- **앱 크레이트(`app`)**: 부팅·조립 경계에서 `anyhow::Result`로 문맥(`.context(...)`)을 붙여 수집하고 `tracing::error!`로 기록합니다.
- **금지 항목**: 프로덕션 코드에서 `.unwrap()`, `.expect()`, `panic!()`, `dbg!()`는 워크스페이스 Clippy 규칙(`deny`)으로 차단합니다.
  - 예외: 테스트 코드(`#[cfg(test)]`, `tests/`)는 `clippy.toml`에서 `expect`/`unwrap`/`panic`을 허용합니다.

### `unsafe` 경계

- `domain`, `storage`, `app`은 크레이트 루트에 `#![forbid(unsafe_code)]`를 선언해 어떤 `unsafe`도 원천 차단합니다.
- `platform`만 워크스페이스 `unsafe_code = "deny"` 아래에서 Win32 FFI 호출 지점에 한해 `#[expect(unsafe_code, reason = "...")]`와 `// SAFETY: ...` 주석을 필수 기재해 제한적으로 허용합니다.

## 4. Lint·예외 표기 규칙 (Rust 2024)

- 루트 `Cargo.toml`의 `[workspace.lints]`를 모든 멤버 크레이트가 `[lints] workspace = true`로 상속합니다.
- 경고를 숨겨야 하는 정당한 사유가 있을 때는 `#[allow(...)]` 대신 **`#[expect(..., reason = "구체적 이유")]`**를 사용합니다. 원인이 사라져 더 이상 경고가 발생하지 않으면 컴파일러가 불필요한 `#[expect]`를 알려 주어 죽은 예외가 쌓이지 않습니다.

## 5. 파일·모듈·네이밍 규칙

- **크레이트 디렉터리**: `crates/domain` (패키지명 `sticky-memo-domain`, Rust import `sticky_memo_domain`)
- **Rust 파일·모듈명**: 언어 표준에 따라 `snake_case`를 사용합니다 (`app_state.rs`, `hub_view.rs`).
- **문서·설정 디렉터리**: 저장소 일반 관례에 따라 `kebab-case`를 사용합니다 (`README.md`, `AGENTS.md` 제외).
- **모듈 선언 방식**: Rust 2018/2024 현대 스타일인 `<name>.rs` + `<name>/...` 구조를 우선하며 불필요한 `mod.rs` 중첩을 피합니다.
- **타입·함수 공개 범위**: 외부 크레이트에 노출할 계약만 `pub`으로 두고, 크레이트 내부 공유는 `pub(crate)`, 파일 내부 도우미는 비공개(기본)로 유지합니다.

## 6. GPUI(`gpui-kit`) 상태 관리 멘탈 모델

React/TypeScript 경험자 기준으로 GPUI 핵심 개념을 대응하면 다음과 같습니다.

| GPUI 개념 | 역할 | 주의할 점 |
| --- | --- | --- |
| `Entity<T>` | GPUI가 소유하는 상태 핸들 (React Context + Store 참조와 유사) | `entity.read(cx)`로 읽고 `entity.update(cx, \|state, cx\| { ... cx.notify(); })`로 갱신 |
| `cx.notify()` | 해당 엔티티와 이를 구독(`cx.observe`)하는 뷰의 재렌더 예약 | 상태 변경 후 호출하지 않으면 화면이 갱신되지 않음 |
| `cx.observe(&store, ...)` | 다른 엔티티 변경 구독 (멀티 스티키 창 간 실시간 동기화의 핵심) | `Vec<Subscription>` 필드에 보관해야 드롭되지 않음 |
| `InputState` + `Input` | `gpui-kit`의 텍스트 입력 상태(엔티티)와 렌더 요소 | `InputState`는 뷰 필드에 `Entity<InputState>`로 유지해 커서·IME 조합 상태를 보존 |
| `Root` | 팝오버·모달·알림 오버레이를 담당하는 최상위 창 래퍼 | `gpui_kit::open_window`가 자동으로 감싸 줌 |

### Windows IME(한글 입력) 주의사항

- `InputState`는 `EntityInputHandler`를 통해 OS IME 조합(`marked_range`)과 UTF-16 오프셋 변환을 처리합니다.
- 전역 단축키나 창 키바인딩을 추가할 때 일반 문자 입력 키가 텍스트 에디터 포커스 중에 가로채이지 않도록 항상 `Ctrl`/`Alt`/`Super` 조합 키를 사용합니다.

## 7. 테스트 전략

| 계층 | 위치 | 검증 도구 | 목적 |
| --- | --- | --- | --- |
| 단위 테스트 | 각 `.rs` 파일 하단 `#[cfg(test)] mod tests` | `cargo nextest run` | 도메인 모델, 체크리스트 파싱/토글, 멀티모니터 좌표 클램핑 |
| 통합 테스트 | `crates/storage/tests/*.rs` 또는 `sqlite.rs` 테스트 | `cargo nextest run` | 인메모리/임시 파일 SQLite 마이그레이션, WAL, FTS5 trigram 한글 부분검색, `.md` 내보내기 |
| 플랫폼 계약 테스트 | `crates/platform` 테스트 | `cargo nextest run` | 단일 인스턴스 락, 설정 직렬화, 모니터 영역 폴백 |
| 앱 빌드·스모크 | 로컬 macOS `mise run dev` + CI `windows-latest` | `mise run check` | GPUI 컴파일·린트·라이선스·Windows 타깃 회귀 검증 |

## 8. 일상 개발 명령

모든 명령은 저장소 루트에서 실행합니다. 도구 버전과 태스크 정의 정본은 [mise.toml](../mise.toml)입니다.

```sh
mise run fix    # TOML·Rust 포맷 + Clippy 자동 수정
mise run check  # 포맷 → 철자 → Clippy(-D warnings) → cargo-deny → cargo-nextest
mise run test   # 전체 테스트만 빠르게 실행
mise run dev    # GPUI 데스크톱 앱 실행
```
