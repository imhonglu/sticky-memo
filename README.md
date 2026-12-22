# sticky-memo

sticky-memo는 Rust와 [GPUI(`gpui-kit`)](https://github.com/longbridge/gpui-kit)로 개발한 Windows 네이티브 메모 앱입니다.
앱은 트레이에 상주하며, 전역 단축키로 새 메모를 만들거나 메모 목록을 열고 닫을 수 있습니다.
스티키 창마다 색상과 상단 고정 여부를 설정하고 마크다운 체크리스트를 작성할 수 있습니다.
SQLite의 WAL 모드로 메모를 자동 저장하고 FTS5로 한글 부분 검색을 지원합니다.

## 핵심 특징

- **메모 목록**에서 모든 메모를 검색하고 관리합니다. 메모마다 별도의 스티키 창을 열고 색상, 크기, 위치와 상단 고정 여부를 설정할 수 있습니다.
- 스티키 창에서 **사용자 지정 색상 프리셋**을 추가, 수정, 삭제할 수 있습니다. 모든 메모가 프리셋을 공유합니다.
- 내용이 있는 메모는 삭제 직후 메모 목록에서 **실행 취소**로 복원할 수 있습니다. 비어 있거나 공백만 있는 메모는 스티키 창을 닫거나 메모를 삭제하면 확인 없이 영구 삭제됩니다. 이때도 이전 메모의 삭제를 취소할 수 있습니다.
- Windows에서 **트레이 아이콘**을 왼쪽 버튼으로 클릭하면 메모 목록이 열립니다. 오른쪽 버튼으로 클릭하면 `새 메모`, `메모 목록 열기`, `종료` 중 하나를 선택할 수 있습니다.
- 메모 목록의 **설정**에서 모든 메모에 적용할 본문 글꼴과 글자 크기를 조절합니다. `시작 시 자동 실행`을 켜거나 끄고 앱 단축키와 전역 단축키도 확인할 수 있습니다.
- **마크다운 위지윅 블록 편집기**에서 제목과 목록을 작성하고 체크박스를 클릭해 완료 상태를 바꿉니다. 오류가 없으면 상태바에서 체크리스트 진행률을 확인할 수 있습니다. `원문`을 누르면 마크다운 원문 편집으로 전환합니다.
- **이미지를 붙여넣으면** 위지윅 모드에서는 인라인 카드로, 원문 모드에서는 마크다운 이미지 구문으로 삽입합니다. 클립보드에 공백이 아닌 문자가 하나라도 있으면 이미지 대신 텍스트를 붙여넣습니다. 위지윅 모드에서는 카드의 삭제 버튼으로 이미지를 지울 수 있습니다.
- 하단 **서식 바**에서 선택한 텍스트에 굵게, 기울임, 밑줄을 적용하거나 해제합니다. 모든 메모에 공통으로 적용할 본문 글꼴과 글자 크기도 조절할 수 있습니다.
- **SQLite 데이터베이스** 하나에 본문, 창 위치와 크기, 색상을 자동 저장합니다. 쓰기에는 `WAL` 모드를 사용하고 한글 부분 문자열 검색에는 `FTS5 trigram`을 사용합니다.
- 앱을 종료할 때 저장에 실패하면 **미저장 변경 사항**을 `unsaved-recovery.json`에 백업하고 다음 실행 시 자동으로 복구합니다.
- 전체 휴지통 목록과 영구 삭제 UI, `.md` 내보내기 UI는 후속 과제입니다.
- **Windows 네이티브 기능**은 `platform` 크레이트에서 처리합니다. Windows에서는 단일 인스턴스와 모니터 작업 영역 조회를 지원합니다. 상단 고정(`HWND_TOPMOST`)과 시작 시 자동 실행은 Windows에서만 운영체제에 적용됩니다. macOS에서는 두 기능을 개발용 어댑터로 처리합니다.
- **화면 밖으로 벗어난 스티키 창**을 복구할 때는 GPUI의 작업 영역 목록을 사용하고, 목록이 비면 `platform`으로 작업 영역을 조회합니다. `domain`은 창 좌표를 화면 안으로 보정하고 GPUI 목록이 있을 때 대상 모니터를 선택합니다.
- Windows **설치형**은 기본적으로 데이터를 `%LOCALAPPDATA%`에 저장합니다. `--portable` 옵션이나 `.portable` 마커로 포터블 모드를 사용할 수 있습니다.

## 다운로드

[GitHub Releases](https://github.com/imhonglu/sticky-memo/releases)에서 프리릴리스의 Windows 포터블 빌드 ZIP 파일을 내려받아 압축을 푼 뒤 `sticky-memo.exe`를 실행합니다.
패키징 방식과 데이터 저장 경로는 [packaging/README.md](packaging/README.md)에서 확인할 수 있습니다.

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
mise run check   # taplo -> rustfmt -> typos -> cargo-deny -> clippy --locked -> cargo doc --locked -> cargo test --locked --doc -> cargo-nextest --locked
mise run dev     # GPUI 데스크톱 앱 실행
```

`mise run dev`로 앱을 실행하면 메모 목록이 열립니다.

포터블 모드로 로컬 실행하려면 다음 명령을 사용합니다.

```sh
cargo run -p sticky-memo-app -- --portable
```

## 단축키 및 실행 옵션

| 구분 | 키 또는 옵션 | 동작 |
| --- | --- | --- |
| 전역 단축키 | `Ctrl+Alt+N` | 새 메모 |
| 전역 단축키 | `Ctrl+Alt+M` | 메모 목록 열기/닫기 |
| 앱 단축키 | `Ctrl+N` / `Cmd+N` | 새 메모 |
| 앱 단축키 | `Ctrl+M` / `Cmd+M` | 메모 목록 열기 |
| 메모 목록 전용 | `Ctrl+F` / `Cmd+F` | 검색창으로 포커스 이동 |
| 스티키 창 전용 | `Ctrl+E` / `Cmd+E` | 위지윅 <-> 마크다운 원문 편집 전환 |
| 스티키 창 전용 | `Ctrl+P` / `Cmd+P` | 상단 고정 전환 |
| 스티키 창 전용 | `Ctrl+B` / `Cmd+B` | 굵게 전환 |
| 스티키 창 전용 | `Ctrl+I` / `Cmd+I` | 기울임 전환 |
| 스티키 창 전용 | `Ctrl+U` / `Cmd+U` | 밑줄 전환 |
| 스티키 창 전용 | `Ctrl+V` / `Cmd+V` | 이미지 붙여넣기 |
| 앱 단축키(macOS) | `Cmd+Q` | 미저장 편집 내용을 저장한 후 앱 종료 |
| 실행 옵션 | `--portable` | 실행 파일 옆 `data/`에 저장하는 포터블 모드 |
| 환경 변수 | `STICKY_MEMO_DATA_DIR` | 설치형 모드의 데이터 디렉터리 지정(개발 및 테스트 격리용) |

저장 경로 우선순위는 [Windows 패키징 및 배포 안내](packaging/README.md#1-데이터-저장-경로-규칙-설치형-vs-포터블)를 따릅니다.

## 워크스페이스 구조

| 경로 | 패키지명 | 역할 |
| --- | --- | --- |
| `crates/domain` | `sticky-memo-domain` | 순수 도메인 모델(`Note`, `StickyColor`, `WindowBounds`), 사용자 지정 색상 프리셋, 본문 글꼴과 글자 크기 설정, 마크다운 블록, 체크리스트, 인라인 서식, 창 좌표 클램핑 및 모니터 선택 (`#![forbid(unsafe_code)]`) |
| `crates/storage` | `sticky-memo-storage` | SQLite(WAL + FTS5 trigram) 마이그레이션, 리포지토리, 사용자 지정 색상 프리셋과 앱 설정 저장, 이미지 첨부 파일 관리, 경로 해석, `.md` 내보내기, 미저장 변경 복구(`unsaved-recovery.json`) (`#![forbid(unsafe_code)]`) |
| `crates/platform` | `sticky-memo-platform` | 트레이, 전역 단축키, `HWND_TOPMOST`, 단일 인스턴스, 시작 시 자동 실행, 모니터 조회(Win32 + macOS 개발 어댑터) |
| `crates/app` | `sticky-memo-app` | `gpui-kit` 멀티 창 UI, 메모 목록(`NoteHubView`, `hub_view`), 스티키 창(`StickyNoteView`, `sticky_view`), 위지윅 및 원문 편집, 이미지 카드, 사용자 지정 색상 프리셋 편집, 공통 본문 글꼴과 글자 크기 조절 UI, `app_state`, `theme`, 바이너리 `sticky-memo` (`#![forbid(unsafe_code)]`) |

## 문서

- [아키텍처 설계 및 결정 기록](docs/architecture.md)
- [디자인 시스템](docs/design.md)
- [Rust 및 GPUI 개발 컨벤션 가이드 (입문자용)](docs/conventions.md)
- [Windows 패키징 및 배포 안내](packaging/README.md)
- [에이전트 작업 지침](AGENTS.md)
- [기여 안내](CONTRIBUTING.md)
- [보안 정책](SECURITY.md)
- [제3자 고지](THIRD-PARTY-NOTICES.md)

## 라이선스

sticky-memo는 `MIT OR Apache-2.0` 듀얼 라이선스로 배포합니다. [LICENSE-MIT](LICENSE-MIT)와 [LICENSE-APACHE](LICENSE-APACHE) 중 하나를 선택해 사용할 수 있습니다.
번들 아이콘과 내장 구성 요소의 저작권 및 라이선스는 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)에서 확인할 수 있습니다.
