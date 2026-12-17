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

이미지를 첨부하면 위 규칙으로 결정한 데이터 디렉터리 아래에 `attachments/<메모 ID>/` 폴더를 만들고 이미지 파일을 저장합니다. 포터블 모드에서는 실행 파일 옆의 `data/attachments/<메모 ID>/`에 저장합니다.

## 2. 포터블 `.zip` 배포 및 GitHub Release

공개 저장소의 [릴리스 워크플로](../.github/workflows/release.yml)는 `v*` 태그를 푸시하면 다음 두 작업을 거쳐 GitHub Release에 게시합니다. [워크플로 쓰기 권한](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions)은 게시 작업에만 부여합니다.

1. `build-windows`(`contents: read`)는 태그가 `v`로 시작하는 SemVer 형식인지, `v`를 뺀 버전이 루트 `Cargo.toml`의 `workspace.package.version`과 완전히 일치하는지 확인합니다. 태그가 가리키는 커밋이 `origin/main`과 같거나 그 조상인지 확인한 뒤 Windows x64 릴리스 빌드를 실행합니다.
2. `publish-release`는 ZIP의 SHA-256 체크섬을 다시 검증하고 같은 태그의 릴리스가 이미 있으면 게시를 중단합니다. [GitHub Artifact Attestations](https://docs.github.com/en/actions/concepts/security/artifact-attestations)를 사용해 [`actions/attest-build-provenance`](https://github.com/actions/attest-build-provenance)로 포터블 ZIP의 빌드 출처 증명을 생성합니다. 검증을 통과하면 `sticky-memo-<tag>-windows-x64-portable.zip`과 `SHA256SUMS.txt`를 첨부하고, [git-cliff](https://git-cliff.org/docs/configuration/)가 [`cliff.toml`](../cliff.toml)에 따라 자동 생성한 한국어 릴리스 노트를 본문에 게시합니다. 태그에 `-`가 있으면 프리릴리스로 자동 지정합니다.

패키징 단계에서는 ZIP 내부에 다음 여섯 파일이 모두 있는지 검증합니다.

- `sticky-memo.exe` (Windows 네이티브 릴리스 바이너리)
- `.portable` (포터블 모드 활성화 마커 파일)
- `README.md`
- `LICENSE-MIT`
- `LICENSE-APACHE`
- `THIRD-PARTY-NOTICES.md`

수동 실행(`workflow_dispatch`)은 GitHub Actions 아티팩트를 검증하는 드라이런으로, GitHub Release를 만들지 않습니다.

## 3. 설치형 인스톨러 (`.msi` / NSIS `.exe`, 후속 단계 확장 지점)

프로토타입 이후 정식 배포 단계에서 아래 둘 중 하나를 선택해 `packaging/` 아래 스크립트를 추가합니다.

| 방식 | 도구 | 장점 | 비고 |
| --- | --- | --- | --- |
| **MSI (권장)** | [WiX Toolset v4+](https://wixtoolset.org/) / `cargo-wix` | Windows 표준 설치·제거·업그레이드(GUID), 기업/Winget 배포 호환 | `packaging/wix/main.wxs` 추가 |
| **EXE Setup** | [NSIS](https://nsis.sourceforge.io/) 또는 Inno Setup | 가볍고 커스텀 UI(설치 후 바로 실행·자동 실행 체크박스) 구성 용이 | `packaging/nsis/installer.nsi` 추가 |

## 4. Windows 릴리스 전 필수 체크리스트

### 빌드 설정과 자동 검증

- [x] [`crates/app/build.rs`](../crates/app/build.rs)에서 `packaging/icons/app.ico`를 [`WindowsResource::set_icon`](https://docs.rs/winresource/latest/winresource/struct.WindowsResource.html#method.set_icon)에 연결하고 아이콘 변경 시 리소스를 다시 컴파일하도록 설정합니다.
- [x] 릴리스 빌드에서 콘솔 창이 뜨지 않도록 `crates/app/src/main.rs`에 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`을 적용합니다.
- [x] [GPUI 헤드리스 UI 통합 테스트 15건](../crates/app/src/ui_tests/)으로 편집·자동 저장, 이미지 첨부, 삭제·복원과 설정 변경을 검증합니다.
- [x] Windows CI에서 [Win32 창 테스트 2건](../crates/platform/src/window.rs)과 [모니터 테스트 1건](../crates/platform/src/window/monitors.rs)으로 상단 고정 전환 후 `WS_EX_TOPMOST`, 폐기된 창 핸들의 오류 처리, 실제 모니터 작업 영역을 검증합니다.
- [x] [Windows App Smoke](../.github/workflows/windows-smoke.yml)에서 포터블 앱 기동과 표시 창, SQLite WAL·활성 환영 메모·필수 테이블을 확인하고 Light와 Dark 모드에서 각각 PNG를 1개 이상 저장합니다.

Windows App Smoke는 `Protect main`의 필수 검사와 분리한 비차단 워크플로입니다. 대상 PR에서 실행하거나 GitHub Actions에서 수동으로 실행합니다. `windows-smoke-artifacts`에 14일간 보관하는 `smoke-summary.json`, `stdout.log`, `stderr.log`와 PNG를 확인합니다. 메모 목록은 OS 외관에 따라 바뀌고 스티키 창은 메모의 종이 색상을 유지합니다. `clipboardPaste.status`가 `skipped_non_interactive`이면 진단 사유를 읽고 실기에서 이미지 붙여넣기를 확인합니다.

### Windows 10/11 실기 및 배포 확인

- [ ] Microsoft 한글 IME로 스티키 창에서 입력하고 TSF 후보창의 위치와 조합 중 입력·확정·취소 동작을 확인합니다.
- [ ] DPI 배율이 125%와 150%인 두 모니터 사이로 메모 목록과 스티키 창을 이동한 뒤 크기·위치와 상단 고정 동작을 확인합니다.
- [ ] 창을 모두 닫은 뒤 트레이 아이콘과 메뉴를 조작해 메모 목록 열기와 앱 종료를 확인합니다.
- [ ] 미서명 프리릴리스는 5절의 절차에 따라 체크섬으로 ZIP의 무결성을, 빌드 출처 증명으로 출처를 확인합니다. Windows SmartScreen 평판 경고가 표시되는지도 확인합니다.
- [ ] 정식 공개 배포를 확대할 때는 실행 파일에 코드 서명을 적용하고 서명의 유효성과 SmartScreen 동작을 확인합니다.

## 5. 릴리스 절차 및 정책

[SemVer](https://semver.org/lang/ko/)를 따릅니다. 프리릴리스 태그는 `vX.Y.Z-rc.N`, 안정판 태그는 `vX.Y.Z` 형식을 사용합니다.

### 릴리스 체크리스트

1. 루트 `Cargo.toml`의 `[workspace.package]` 버전을 수정하고 Cargo로 `Cargo.lock`을 갱신한 뒤 두 파일을 함께 PR로 병합합니다.
2. 최신 `main`에서 주석 태그를 생성하고 해당 태그만 푸시합니다. 다음 PowerShell 예시에서 `X.Y.Z`와 `N`을 실제 버전과 후보 번호로 바꿉니다. 안정판은 `-rc.N`을 생략합니다.

   ```powershell
   git switch main
   git pull --ff-only origin main
   $tag = 'vX.Y.Z-rc.N'
   git tag -a $tag -m "Sticky Memo $tag"
   git push origin $tag
   ```

3. 게시가 끝나면 같은 PowerShell 세션에서 [GitHub CLI](https://cli.github.com/manual/gh_release_download)로 두 파일을 내려받고 [Get-FileHash](https://learn.microsoft.com/powershell/module/microsoft.powershell.utility/get-filehash)로 ZIP의 SHA-256을 `SHA256SUMS.txt`와 대조합니다. 이어서 [빌드 출처 증명](https://cli.github.com/manual/gh_attestation_verify)을 검증합니다. 두 검증이 모두 성공한 경우에만 압축을 풀고 앱을 실행합니다.

   ```powershell
   $zip = "sticky-memo-$tag-windows-x64-portable.zip"
   gh release download $tag --repo imhonglu/sticky-memo --pattern $zip --pattern SHA256SUMS.txt
   if ($LASTEXITCODE -ne 0) { throw '릴리스 다운로드에 실패했습니다.' }
   $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip -ErrorAction Stop).Hash
   $pattern = "^$hash\s+\*?" + [regex]::Escape($zip) + '$'
   if (-not (Select-String -LiteralPath SHA256SUMS.txt -Pattern $pattern -Quiet)) {
       throw 'ZIP의 SHA-256을 확인할 수 없습니다.'
   }
   gh attestation verify $zip --repo imhonglu/sticky-memo
   if ($LASTEXITCODE -ne 0) { throw 'ZIP의 빌드 출처를 확인할 수 없습니다.' }
   ```

### 태그와 릴리스 보호

공개 저장소에서는 GitHub 서버의 [Rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)로 브랜치와 태그를 보호합니다.

- `main` 브랜치는 PR을 거쳐 Windows와 macOS 필수 CI 검사를 모두 통과해야 병합할 수 있습니다. 강제 푸시와 삭제를 금지합니다.
- `v*` 태그는 생성 후 갱신과 삭제를 금지합니다.

로컬과 릴리스 단계에서도 서버 규칙을 보완합니다. [`lefthook.yml`](../lefthook.yml)의 로컬 훅은 `v*` 태그 삭제와 덮어쓰기를 차단합니다. [`release.yml`](../.github/workflows/release.yml)은 태그 형식과 버전 일치 여부, 커밋 이력을 검증하고 기존 릴리스의 재게시를 차단합니다. 수정본은 새 버전으로 게시합니다.

### Windows 코드 서명 및 SmartScreen 정책

- **초기 공개 프리릴리스**에서는 미서명 실행 파일을 배포하므로 SmartScreen 경고가 표시될 수 있습니다. 실행 전에 `SHA256SUMS.txt`로 ZIP의 무결성을 확인하고 GitHub Artifact Attestations로 빌드 출처를 검증합니다.
- **정식 공개 배포 확대** 단계에서는 [SignPath.io](https://signpath.io/) 또는 Certum Open Source로 실행 파일에 코드 서명을 적용하고 [WinGet](https://learn.microsoft.com/windows/package-manager/package/)으로 배포 채널을 확대합니다.
- **유료·사업자 배포** 단계에서는 Certum SimplySign 또는 SSL.com eSigner를 사용하고, 사업자는 [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/)도 검토합니다. 인증서 만료 후에도 서명 시점을 검증할 수 있도록 [RFC 3161](https://www.rfc-editor.org/rfc/rfc3161) 타임스탬프를 추가합니다.
