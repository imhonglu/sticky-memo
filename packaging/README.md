# Windows 패키징 및 배포 안내

`sticky-memo`는 Windows 10/11(x64) 사용자를 대상으로 **설치형 인스톨러**와 **포터블 `.zip`** 두 가지 배포 방식을 모두 지원하도록 설계했습니다.

## 1. 데이터 저장 경로 규칙 (설치형 vs 포터블)

앱은 시작 시 아래 우선순위로 데이터 디렉터리를 결정합니다(`crates/storage/src/paths.rs`).

1. **CLI 플래그 `--portable` 또는 실행 파일과 같은 폴더의 `.portable` 마커 파일 존재**
   - 실행 파일 디렉터리 아래 `data/sticky-memo.sqlite`에 저장합니다.
   - USB나 동기화 폴더에 통째로 옮겨 쓸 수 있습니다.
   - `.portable` 마커 없이 `--portable` 플래그로 실행한 경우에도 자동 실행 등록 명령에 `--portable` 인자를 보존합니다(`crates/app/src/main.rs`).
2. **환경 변수 `STICKY_MEMO_DATA_DIR` 지정**
   - 테스트·개발 격리용으로 지정 경로 아래 `sticky-memo.sqlite`를 사용합니다.
3. **기본 설치형 모드** (`directories` 크레이트의 `ProjectDirs::data_local_dir`)
   - Windows: `%LOCALAPPDATA%\sticky-memo\sticky-memo\data\sticky-memo.sqlite`
   - macOS(개발 환경): `~/Library/Application Support/com.sticky-memo.sticky-memo/sticky-memo.sqlite`

## 2. 포터블 `.zip` 배포 (현재 CI 연결 완료)

[`.github/workflows/release.yml`](../.github/workflows/release.yml)은 `v*` 태그 푸시 또는 수동 실행(`workflow_dispatch`) 시 `windows-latest` 러너에서 `sticky-memo-windows-x64-portable.zip`을 생성합니다. ZIP에는 아래 3개 파일이 포함되며, 하나라도 누락되면 패키징 단계가 실패하도록 자동 검증합니다.

- `sticky-memo.exe` (Windows 네이티브 릴리스 바이너리)
- `.portable` (포터블 모드 활성화 마커 파일)
- `README.md`

생성된 ZIP은 GitHub Actions 아티팩트(`sticky-memo-windows-x64-portable`)로 업로드합니다. GitHub Release 자동 게시는 아직 연결하지 않았습니다.

## 3. 설치형 인스톨러 (`.msi` / NSIS `.exe`, 후속 단계 확장 지점)

프로토타입 이후 정식 배포 단계에서 아래 둘 중 하나를 선택해 `packaging/` 아래 스크립트를 추가합니다.

| 방식 | 도구 | 장점 | 비고 |
| --- | --- | --- | --- |
| **MSI (권장)** | [WiX Toolset v4+](https://wixtoolset.org/) / `cargo-wix` | Windows 표준 설치·제거·업그레이드(GUID), 기업/Winget 배포 호환 | `packaging/wix/main.wxs` 추가 |
| **EXE Setup** | [NSIS](https://nsis.sourceforge.io/) 또는 Inno Setup | 가볍고 커스텀 UI(설치 후 바로 실행·자동 실행 체크박스) 구성 용이 | `packaging/nsis/installer.nsi` 추가 |

## 4. Windows 릴리스 전 필수 체크리스트

- [ ] 앱 아이콘(`packaging/icons/app.ico`)을 추가하고 `crates/app/build.rs`의 `winresource::WindowsResource::set_icon` 연결
- [x] Release 빌드에서 콘솔 창이 뜨지 않도록 `crates/app/src/main.rs`에 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` 적용
- [ ] Windows 10/11 실기 검증
  - Microsoft 한글 IME 조합
  - 다중 모니터 DPI 배율(125%/150%)
  - 트레이 아이콘 복원
  - `HWND_TOPMOST` 기반 항상 위에 표시
- [ ] 공개 배포 시 Windows SmartScreen 경고 완화를 위한 코드 서명 전략 검토
