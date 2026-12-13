# sticky-memo

Rust와 [GPUI(`gpui-kit`)](https://github.com/longbridge/gpui-kit)로 만드는 Windows 네이티브 멀티 스티키 메모 앱입니다.
트레이 상주, 글로벌 단축키, 개별 색상 플로팅 스티키 창(항상 위), 마크다운·체크리스트, SQLite WAL + FTS5 한글 부분검색을 목표로 합니다.

## 핵심 특징

- **멀티 스티키 창 모델**: 전체 메모를 검색·관리하는 허브 창(`NoteHub`)과 메모마다 독립된 색상·크기·위치로 뜨는 플로팅 스티키 창(`StickyNote`)
- **마크다운 + 인터랙티브 체크리스트**: 마크다운 원문 편집과 체크박스 클릭 토글이 가능한 미리보기 전환
- **SQLite 단일 DB (`WAL` + `FTS5 trigram`)**: 타이핑·창 이동·색상 변경의 안전한 자동저장과 한글 부분 문자열 검색, `.md` 내보내기
- **Windows 네이티브 통합 + macOS 주 개발 지원**: 트레이·글로벌 단축키·`HWND_TOPMOST` 항상 위·단일 인스턴스·멀티모니터 화면 밖 창 복구·자동 실행을 `platform` 크레이트로 격리해 macOS에서도 일상 개발·UI 실행 가능
- **설치형 + 포터블 병행**: 기본 `%LOCALAPPDATA%` 저장과 `--portable`/`.portable` 마커 기반 포터블 모드 지원

## 시작

### 1. 사전 요구사항

- [mise](https://mise.jdx.dev/) (Rust 툴체인과 품질 도구를 단일 정본으로 설치)
- macOS 개발 환경: Xcode Command Line Tools (`runtime_shaders` 피처로 전체 Xcode 없이 빌드 가능)
- Windows 빌드 환경: Visual Studio Build Tools (MSVC C++ 도구)

### 2. 도구 설치 및 Git 훅 연결

저장소 루트에서 실행합니다.

```sh
mise trust
mise install
lefthook install
```

### 3. 전체 검사 및 앱 실행

```sh
mise run check   # 포맷 → 철자 → Clippy → cargo-deny → cargo-nextest
mise run dev     # GPUI 데스크톱 앱 실행
```

포터블 모드로 로컬 실행하려면:

```sh
cargo run -p sticky-memo-app -- --portable
```

## 워크스페이스 구조

| 경로 | 패키지명 | 역할 |
| --- | --- | --- |
| `crates/domain` | `sticky-memo-domain` | 순수 도메인 모델(`Note`, `StickyColor`, `WindowBounds`), 마크다운 체크리스트, 멀티모니터 클램핑 (`#![forbid(unsafe_code)]`) |
| `crates/storage` | `sticky-memo-storage` | SQLite(WAL + FTS5 trigram) 마이그레이션·리포지토리·경로 해석·`.md` 내보내기 (`#![forbid(unsafe_code)]`) |
| `crates/platform` | `sticky-memo-platform` | 트레이·글로벌 단축키·`HWND_TOPMOST`·단일 인스턴스·자동 실행·모니터 조회(Win32 + macOS 개발 어댑터) |
| `crates/app` | `sticky-memo-app` | `gpui-kit` 멀티 윈도우 UI(`hub_view`, `sticky_view`, `app_state`, `theme`), 바이너리 `sticky-memo` (`#![forbid(unsafe_code)]`) |

## 문서

- [아키텍처 설계 및 결정 기록](docs/architecture.md)
- [Rust · GPUI 개발 컨벤션 가이드 (입문자용)](docs/conventions.md)
- [Windows 패키징 및 배포 안내](packaging/README.md)
- [에이전트 작업 지침](AGENTS.md)
