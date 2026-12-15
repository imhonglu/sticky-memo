# sticky-memo

Rust와 [GPUI(`gpui-kit`)](https://github.com/longbridge/gpui-kit)로 만드는 Windows 네이티브 멀티 스티키 메모 앱입니다.
트레이 상주, 전역 단축키, 개별 색상의 플로팅 스티키 창(항상 위에 표시), 마크다운 체크리스트, SQLite WAL + FTS5 한글 부분 검색을 목표로 합니다.

## 핵심 특징

- **멀티 창 모델**: 전체 메모를 검색·관리하는 허브 창(`NoteHubView`)과 메모마다 독립된 색상·크기·위치로 뜨는 스티키 창(`StickyNoteView`)
- **마크다운 + 인터랙티브 체크리스트**: 마크다운 원문 편집과 체크박스 클릭 토글이 가능한 미리보기 전환
- **SQLite 단일 DB(`WAL` + `FTS5 trigram`)**: 본문, 창 위치·크기, 색상의 자동 저장과 한글 부분 문자열 검색
- **미저장 변경 복구**: 앱이 강제 종료될 때 저장에 실패한 변경 사항을 `unsaved-recovery.json`에 백업하고 다음 시작 시 자동으로 복구합니다.
- **저장소 계층 전용 기능**: `.md` 내보내기와 휴지통 복구는 `sticky-memo-storage`에 구현되어 있으며, 앱 UI 진입점은 후속 과제
- **Windows 네이티브 통합 + macOS 개발 지원**: 아래 기능을 `platform` 크레이트로 격리해 macOS에서도 일상 개발과 UI 실행 가능
  - 트레이, 전역 단축키, `HWND_TOPMOST` 기반 항상 위에 표시
  - 단일 인스턴스, 모니터 작업 영역 조회, 자동 실행
- **화면 밖 스티키 창 복구** 시 앱은 GPUI의 작업 영역 목록을 사용하고, 목록이 비면 `platform`으로 작업 영역을 조회합니다. `domain`은 창 좌표를 화면 안으로 보정하고 GPUI 목록이 있을 때 대상 모니터를 선택합니다.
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
mise run check   # taplo → rustfmt → typos → clippy --locked → cargo doc --locked → cargo test --locked --doc → cargo-deny → cargo-nextest --locked
mise run dev     # GPUI 데스크톱 앱 실행
```

포터블 모드로 로컬 실행하려면 다음 명령을 사용합니다.

```sh
cargo run -p sticky-memo-app -- --portable
```

## 단축키 및 실행 옵션

| 구분 | 키·옵션 | 동작 |
| --- | --- | --- |
| 전역 단축키 | `Ctrl+Alt+N` | 새 메모 |
| 전역 단축키 | `Ctrl+Alt+M` | 허브 창 열기/닫기 토글 |
| 앱 단축키 | `Ctrl+N` / `⌘N` | 새 메모 |
| 앱 단축키 | `Ctrl+E` / `⌘E` | 미리보기 전환 |
| 앱 단축키 | `Ctrl+P` / `⌘P` | 항상 위에 표시 전환 |
| 앱 단축키 | `Ctrl+F` / `⌘F` | 허브 창 검색 |
| 앱 단축키(macOS) | `⌘Q` | 미저장 편집 내용을 저장한 후 앱 종료 |
| 실행 옵션 | `--portable` | 실행 파일 옆 `data/`에 저장하는 포터블 모드 |
| 환경 변수 | `STICKY_MEMO_DATA_DIR` | 설치형 모드의 데이터 디렉터리 지정(개발·테스트 격리용) |

저장 경로 우선순위는 [Windows 패키징 및 배포 안내](packaging/README.md#1-데이터-저장-경로-규칙-설치형-vs-포터블)를 따릅니다.

## 워크스페이스 구조

| 경로 | 패키지명 | 역할 |
| --- | --- | --- |
| `crates/domain` | `sticky-memo-domain` | 순수 도메인 모델(`Note`, `StickyColor`, `WindowBounds`), 마크다운 체크리스트, 창 좌표 클램핑·모니터 선택 (`#![forbid(unsafe_code)]`) |
| `crates/storage` | `sticky-memo-storage` | SQLite(WAL + FTS5 trigram) 마이그레이션, 리포지토리, 경로 해석, `.md` 내보내기, 미저장 변경 복구(`unsaved-recovery.json`) (`#![forbid(unsafe_code)]`) |
| `crates/platform` | `sticky-memo-platform` | 트레이, 전역 단축키, `HWND_TOPMOST`, 단일 인스턴스, 자동 실행, 모니터 조회(Win32 + macOS 개발 어댑터) |
| `crates/app` | `sticky-memo-app` | `gpui-kit` 멀티 창 UI(`hub_view`, `sticky_view`, `app_state`, `theme`), 바이너리 `sticky-memo` (`#![forbid(unsafe_code)]`) |

## 문서

- [아키텍처 설계 및 결정 기록](docs/architecture.md)
- [디자인 시스템](docs/design.md)
- [Rust · GPUI 개발 컨벤션 가이드 (입문자용)](docs/conventions.md)
- [Windows 패키징 및 배포 안내](packaging/README.md)
- [에이전트 작업 지침](AGENTS.md)
