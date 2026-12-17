#requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Binary,
    [Parameter(Mandatory)][string]$OutputDir,
    [ValidateRange(1, 2147483647)][int]$StartupTimeoutSec = 25
)

$ErrorActionPreference = "Stop"

# Windows Forms 클립보드는 STA가 필요하므로 MTA 호스트에서만 별도 pwsh를 시작합니다.
# https://learn.microsoft.com/dotnet/api/system.windows.forms.clipboard.setimage
if ($IsWindows -and [Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') {
    & "$PSHOME/pwsh.exe" -NoProfile -STA -File $PSCommandPath -Binary $Binary -OutputDir $OutputDir -StartupTimeoutSec $StartupTimeoutSec
    exit $LASTEXITCODE
}

function Initialize-WindowsSmoke {
    Add-Type -AssemblyName System.Drawing, System.Windows.Forms
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class SmokeDesktop
{
    private const string User32 = "user32.dll";
    private delegate bool WindowCallback(IntPtr window, IntPtr state);
    [StructLayout(LayoutKind.Sequential)]
    private struct Rect { public int Left, Top, Right, Bottom; }

    [DllImport(User32)] private static extern bool EnumWindows(WindowCallback callback, IntPtr state);
    [DllImport(User32)] private static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
    [DllImport(User32)] private static extern bool IsWindowVisible(IntPtr window);
    [DllImport(User32)] private static extern int GetWindowTextLengthW(IntPtr window);
    [DllImport(User32, CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern int GetWindowTextW(IntPtr window, StringBuilder text, int capacity);
    [DllImport(User32)] private static extern bool GetWindowRect(IntPtr window, out Rect bounds);
    [DllImport(User32)] private static extern IntPtr GetWindowLongPtrW(IntPtr window, int index);
    [DllImport(User32)] public static extern bool PrintWindow(IntPtr window, IntPtr destination, uint flags);
    [DllImport(User32, CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern IntPtr SendMessageTimeoutW(IntPtr window, uint message, UIntPtr parameter,
        string setting, uint flags, uint timeout, out UIntPtr result);
    [DllImport(User32)] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport(User32)] public static extern IntPtr GetForegroundWindow();
    [DllImport(User32)] public static extern bool IsClipboardFormatAvailable(uint format);

    public const uint PW_RENDERFULLCONTENT = 2;
    public const uint CF_DIB = 8;

    public static bool NotifyThemeChange()
    {
        // 응답하지 않는 창에서 무한 대기하지 않도록 SMTO_ABORTIFHUNG을 사용합니다.
        // https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-sendmessagetimeoutw
        const uint WM_SETTINGCHANGE = 0x001A, SMTO_ABORTIFHUNG = 2;
        return SendMessageTimeoutW(new IntPtr(0xffff), WM_SETTINGCHANGE, UIntPtr.Zero,
            "ImmersiveColorSet", SMTO_ABORTIFHUNG, 1000, out _) != IntPtr.Zero;
    }

    public sealed class WindowInfo
    {
        public long Handle;
        public string Title;
        public int Left, Top, Width, Height;
        public bool Topmost;
    }

    public static WindowInfo[] VisibleWindows(uint processId)
    {
        var windows = new List<WindowInfo>();
        EnumWindows((window, state) => {
            GetWindowThreadProcessId(window, out uint owner);
            if (owner != processId || !IsWindowVisible(window) || !GetWindowRect(window, out Rect rect))
                return true;
            if (rect.Right <= rect.Left || rect.Bottom <= rect.Top)
                return true;

            var text = new StringBuilder(GetWindowTextLengthW(window) + 1);
            GetWindowTextW(window, text, text.Capacity);
            const int GWL_EXSTYLE = -20, WS_EX_TOPMOST = 8;
            windows.Add(new WindowInfo {
                Handle = window.ToInt64(), Title = text.ToString(),
                Left = rect.Left, Top = rect.Top, Width = rect.Right - rect.Left, Height = rect.Bottom - rect.Top,
                Topmost = (GetWindowLongPtrW(window, GWL_EXSTYLE).ToInt64() & WS_EX_TOPMOST) != 0
            });
            return true;
        }, IntPtr.Zero);
        return windows.ToArray();
    }

    // 24비트 BGR 행의 패딩을 제외하고 전체 픽셀을 집계합니다.
    public static long[] MeasurePixels(IntPtr start, int stride, int width, int height)
    {
        var row = new byte[width * 3];
        long nonBlack = 0, luma = 0;
        for (int y = 0; y < height; y++) {
            Marshal.Copy(IntPtr.Add(start, stride * y), row, 0, row.Length);
            for (int i = 0; i < row.Length; i += 3) {
                int b = row[i], g = row[i + 1], r = row[i + 2];
                if ((r | g | b) != 0) nonBlack++;
                luma += 2126 * r + 7152 * g + 722 * b;
            }
        }
        return new long[] { nonBlack, luma };
    }
}
'@
}

function Assert-AppRunning {
    if ($app.HasExited) {
        throw "검증 중 앱이 종료되었습니다. 종료 코드 $($app.ExitCode)"
    }
}

function Wait-AppWindow {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($timer.Elapsed.TotalSeconds -lt $StartupTimeoutSec) {
        Assert-AppRunning
        if ([SmokeDesktop]::VisibleWindows($app.Id).Length -gt 0) {
            $summary.firstWindowMs = $timer.ElapsedMilliseconds
            # 첫 창이 열린 뒤 메모 목록과 환영 스티키 창이 모두 그려질 때까지 기다립니다.
            $ready = [Diagnostics.Stopwatch]::StartNew()
            do {
                Assert-AppRunning
                $windows = [SmokeDesktop]::VisibleWindows($app.Id)
                $summary.windows.startup = $windows
                if ($windows.Title -contains 'Sticky Memo' -and $windows.Title -like '* - Sticky Memo') {
                    Start-Sleep -Milliseconds 500
                    Assert-AppRunning
                    return
                }
                Start-Sleep -Milliseconds 100
            } while ($ready.Elapsed.TotalSeconds -lt 3)
            if (!$summary.windows.startup.Length) { throw '기동 직후 앱 창이 모두 사라졌습니다.' }
            throw '첫 창 표시 후 3초 안에 메모 목록과 환영 스티키 창을 모두 확인하지 못했습니다.'
        }
        Start-Sleep -Milliseconds 200
    }
    throw "${StartupTimeoutSec}초 안에 표시된 앱 창이 없습니다."
}

function Test-PortableDatabase {
    $database = Join-Path $stage 'data/sticky-memo.sqlite'
    if (!(Test-Path -LiteralPath $database -PathType Leaf) -or (Get-Item -LiteralPath $database).Length -eq 0) {
        throw '포터블 SQLite 파일이 없거나 비어 있습니다.'
    }
    # 실행 중인 앱의 WAL까지 읽되 DB 파일을 새로 만들거나 변경하지 않습니다.
    # https://www.sqlite.org/uri.html#recognized_query_parameters
    $query = @'
import json, sqlite3, sys
from pathlib import Path

db = sqlite3.connect(Path(sys.argv[1]).as_uri() + '?mode=ro', uri=True)
tables = [row[0] for row in db.execute(
    'SELECT name FROM sqlite_master WHERE type = ? ORDER BY name', ('table',))]
welcome = db.execute(
    'SELECT count(*) FROM notes WHERE deleted_at IS NULL AND body LIKE ?',
    ('# Sticky Memo%',)).fetchone()[0] if 'notes' in tables else 0
print(json.dumps(dict(journalMode=db.execute('PRAGMA journal_mode').fetchone()[0],
                      activeWelcomeNotes=welcome, tables=tables)))
db.close()
'@
    $result = python -c $query $database
    if ($LASTEXITCODE -ne 0) { throw 'SQLite 읽기 전용 조회에 실패했습니다.' }
    $summary.sqlite = $result | ConvertFrom-Json
    $summary.databaseBytes = (Get-Item -LiteralPath $database).Length
    if ($summary.sqlite.journalMode -ne 'wal') { throw 'SQLite WAL 모드가 아닙니다.' }
    if ($summary.sqlite.activeWelcomeNotes -lt 1) { throw '활성 환영 메모가 없습니다.' }
    foreach ($table in 'app_settings', 'color_presets', 'notes_fts') {
        if ($table -notin $summary.sqlite.tables) { throw "SQLite 테이블이 없습니다. $table" }
    }
}

function Save-WindowImage($Window, $FileName) {
    $handle = [IntPtr]$Window.Handle
    $format = [Drawing.Imaging.PixelFormat]::Format24bppRgb
    $bitmap = [Drawing.Bitmap]::new($Window.Width, $Window.Height, $format)
    try {
        $bounds = [Drawing.Rectangle]::new(0, 0, $bitmap.Width, $bitmap.Height)
        foreach ($method in 'PrintWindow', 'CopyFromScreen') {
            $graphics = [Drawing.Graphics]::FromImage($bitmap)
            try {
                if ($method -eq 'PrintWindow') {
                    $device = $graphics.GetHdc()
                    try {
                        $printed = [SmokeDesktop]::PrintWindow($handle, $device, [SmokeDesktop]::PW_RENDERFULLCONTENT)
                    } finally {
                        $graphics.ReleaseHdc($device)
                    }
                    if (!$printed) { continue }
                } else {
                    # 다른 창이 겹친 화면을 저장하지 않도록 대상 창을 먼저 활성화합니다.
                    [void][SmokeDesktop]::SetForegroundWindow($handle)
                    Start-Sleep -Milliseconds 150
                    if ([SmokeDesktop]::GetForegroundWindow() -ne $handle) {
                        throw '화면 복사 전에 대상 창을 활성화하지 못했습니다.'
                    }
                    $graphics.CopyFromScreen($Window.Left, $Window.Top, 0, 0, $bitmap.Size)
                }
            } finally {
                $graphics.Dispose()
            }

            $pixels = $bitmap.LockBits($bounds, [Drawing.Imaging.ImageLockMode]::ReadOnly, $format)
            try {
                $stats = [SmokeDesktop]::MeasurePixels($pixels.Scan0, $pixels.Stride, $bitmap.Width, $bitmap.Height)
            } finally {
                $bitmap.UnlockBits($pixels)
            }
            # GPU 창에서는 PrintWindow가 성공을 반환해도 모든 픽셀이 검정일 수 있습니다.
            if ($stats[0] -eq 0 -and $method -eq 'PrintWindow') { continue }
            $path = Join-Path $OutputDir $FileName
            $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
            return [ordered]@{
                file = $FileName
                handle = $Window.Handle
                method = $method
                width = $bitmap.Width
                height = $bitmap.Height
                nonBlackPixels = $stats[0]
                meanLuminance = [Math]::Round($stats[1] / (10000.0 * $bitmap.Width * $bitmap.Height), 2)
                bytes = (Get-Item -LiteralPath $path).Length
            }
        }
    } finally {
        $bitmap.Dispose()
    }
}

function Save-DarkHubImage($Window, $LightHub) {
    # 테마 변경 알림 뒤 다시 그리기가 늦을 수 있어 허브 휘도가 20 이상 낮아질 때까지 재시도합니다.
    # https://learn.microsoft.com/windows/win32/winmsg/wm-settingchange
    $timer = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Milliseconds 500
    do {
        Assert-AppRunning
        $image = Save-WindowImage $Window 'dark-hub.png'
        $darkHub = $image.meanLuminance
        $delta = [Math]::Round($LightHub - $darkHub, 2)
        $summary.themeLuminance = @{ lightHub = $LightHub; darkHub = $darkHub; delta = $delta }
        if ($image.bytes -gt 0 -and $image.nonBlackPixels -gt 0 -and $delta -ge 20 -and
            $timer.Elapsed.TotalSeconds -lt 3) {
            return $image
        }
        $remaining = 3000 - $timer.ElapsedMilliseconds
        if ($remaining -le 0) { break }
        Start-Sleep -Milliseconds ([Math]::Min(300L, $remaining))
    } while ($timer.Elapsed.TotalSeconds -lt 3)
    throw "3초 안에 유효한 허브 화면에서 휘도 감소량 20 이상을 확인하지 못했습니다. Light $LightHub, Dark $darkHub, 차이 $delta"
}

function Save-ThemeImages($Theme, $LightHub) {
    Assert-AppRunning
    $windows = [SmokeDesktop]::VisibleWindows($app.Id)
    $summary.windows[$Theme] = $windows
    $counts = @{}
    $saved = 0
    if ('Sticky Memo' -notin $windows.Title) { throw "$Theme 모드에서 메모 목록 창을 찾지 못했습니다." }
    # 전환이 확인된 뒤 나머지 창을 캡처하도록 허브를 먼저 처리합니다.
    foreach ($window in ($windows | Sort-Object { $_.Title -ne 'Sticky Memo' })) {
        $kind = if ($window.Title -eq 'Sticky Memo') { 'hub' }
                elseif ($window.Title -like '* - Sticky Memo') { 'sticky' }
                else { 'window' }
        $counts[$kind]++
        $suffix = if ($counts[$kind] -gt 1) { "-$($counts[$kind])" } else { '' }
        $fileName = "$Theme-$kind$suffix.png"
        try {
            $image = if ($fileName -eq 'dark-hub.png') {
                Save-DarkHubImage $window $LightHub
            } else {
                Save-WindowImage $window $fileName
            }
            $summary.screenshots += $image
            Write-Host "$fileName $($image.width)x$($image.height) | 비검정 픽셀 $($image.nonBlackPixels) | 평균 휘도 $($image.meanLuminance)"
            if ($image.bytes -gt 0 -and $image.nonBlackPixels -gt 0) { $saved++ }
            elseif ($kind -eq 'hub') { throw "$fileName 화면 내용이 없습니다." }
        } catch {
            $summary.captureErrors += @{ file = $fileName; reason = $_.Exception.Message }
            if ($kind -eq 'hub') { throw }
        }
        Assert-AppRunning
    }
    if (!$saved) { throw "$Theme 모드에서 화면 내용이 있는 PNG를 저장하지 못했습니다." }
    Write-Host "$Theme 모드에서 창 $($windows.Length)개 중 PNG $($saved)개를 확인했습니다."
}

function Test-ClipboardPaste {
    $sticky = [SmokeDesktop]::VisibleWindows($app.Id) | Where-Object Title -Like '* - Sticky Memo' | Select-Object -First 1
    if (!$sticky) { throw '붙여넣을 스티키 창을 찾지 못했습니다.' }
    $attachments = Join-Path $stage 'data/attachments'
    $existing = @(Get-ChildItem -LiteralPath $attachments -File -Recurse -ErrorAction SilentlyContinue)
    $extensions = '.png', '.jpg', '.jpeg', '.gif', '.webp', '.bmp', '.tiff'
    $database = Join-Path $stage 'data/sticky-memo.sqlite'
    # 파일 생성 뒤 본문 저장이 늦어질 수 있어 반복마다 읽기 전용 연결로 최신 커밋을 확인합니다.
    # 기본 잠금 대기(5초)가 폴링 한도를 넘으므로 100ms 뒤 잠금 상태면 다음 반복에서 재시도합니다.
    # https://docs.python.org/3/library/sqlite3.html#sqlite3.connect
    $query = @'
import sqlite3, sys
from pathlib import Path

db = None
try:
    db = sqlite3.connect(Path(sys.argv[1]).as_uri() + '?mode=ro', uri=True, timeout=0.1)
    print(db.execute(
        'SELECT EXISTS(SELECT 1 FROM notes WHERE id = ? AND deleted_at IS NULL AND instr(body, ?) > 0)',
        (sys.argv[2], sys.argv[3])).fetchone()[0])
except sqlite3.OperationalError as error:
    code = getattr(error, 'sqlite_errorcode', None)
    if code is None or (code & 0xFF) not in (sqlite3.SQLITE_BUSY, sqlite3.SQLITE_LOCKED):
        raise
    print(0)
finally:
    if db is not None:
        db.close()
'@
    $pattern = [Drawing.Bitmap]::new(64, 64)
    try {
        $graphics = [Drawing.Graphics]::FromImage($pattern)
        try {
            $graphics.Clear([Drawing.Color]::RoyalBlue)
            $graphics.FillRectangle([Drawing.Brushes]::Gold, 0, 0, 32, 32)
            $graphics.FillRectangle([Drawing.Brushes]::Coral, 32, 32, 32, 32)
        } finally {
            $graphics.Dispose()
        }
        [Windows.Forms.Clipboard]::SetImage($pattern)
        if (![SmokeDesktop]::IsClipboardFormatAvailable([SmokeDesktop]::CF_DIB)) {
            return @{ status = 'skipped_non_interactive'; reason = '클립보드에서 CF_DIB를 읽을 수 없습니다.' }
        }
        $handle = [IntPtr]$sticky.Handle
        [void][SmokeDesktop]::SetForegroundWindow($handle)
        Start-Sleep -Milliseconds 150
        if ([SmokeDesktop]::GetForegroundWindow() -ne $handle) {
            if ($sticky.Handle -notin [SmokeDesktop]::VisibleWindows($app.Id).Handle) {
                throw '붙여넣을 스티키 창이 사라졌습니다.'
            }
            return @{ status = 'skipped_non_interactive'; reason = '스티키 창에 포커스를 설정하지 못해 키 입력을 생략했습니다.' }
        }
        [Windows.Forms.SendKeys]::SendWait("^v")
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $uri = $null
        while ($timer.Elapsed.TotalSeconds -lt 3) {
            Assert-AppRunning
            $files = Get-ChildItem -LiteralPath $attachments -Recurse -File -ErrorAction SilentlyContinue |
                Where-Object { $_.Length -gt 0 -and $_.Extension -in $extensions -and $_.FullName -notin $existing.FullName }
            foreach ($file in $files) {
                if ($timer.Elapsed.TotalSeconds -ge 3) { break }
                $noteId = $file.Directory.Name
                $uri = "sticky-attachment://$($file.Name)"
                $markdown = "![이미지]($uri)"
                $found = python -c $query $database $noteId $markdown
                if ($LASTEXITCODE -ne 0) { throw 'SQLite 첨부 이미지 마크다운 읽기 전용 조회에 실패했습니다.' }
                if ($timer.Elapsed.TotalSeconds -lt 3 -and $found -eq '1') {
                    return @{
                        status = 'verified'
                        uri = $uri
                        path = [IO.Path]::GetRelativePath($stage, $file.FullName)
                        bytes = $file.Length
                    }
                }
            }
            $remaining = 3000 - $timer.ElapsedMilliseconds
            if ($remaining -le 0) { break }
            Start-Sleep -Milliseconds ([Math]::Min(100L, $remaining))
        }
        if (!$uri) { throw 'Ctrl+V 전송 후 3초 안에 새 이미지 첨부 파일을 확인하지 못했습니다.' }
        throw "Ctrl+V 전송 후 3초 안에 SQLite 활성 메모 $noteId 본문에서 이미지 마크다운을 확인하지 못했습니다. $markdown"
    } finally {
        $pattern.Dispose()
    }
}

$OutputDir = [IO.Path]::GetFullPath($OutputDir, $PWD.Path)
[void][IO.Directory]::CreateDirectory($OutputDir)
$summary = [ordered]@{
    status = 'failed'
    processId = $null
    firstWindowMs = $null
    windows = @{}
    sqlite = $null
    themeLuminance = $null
    screenshots = @()
    captureErrors = @()
    clipboardPaste = @{ status = 'not_run' }
    aliveBeforeCleanup = $false
    errors = @()
}
$themePath = 'Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$themeName = 'AppsUseLightTheme'
$currentUser = [Microsoft.Win32.Registry]::CurrentUser
$restoreTheme = $false
$themeKey = $null
$stage = $null
$app = $null
$previousLog = $env:RUST_LOG
try {
    Initialize-WindowsSmoke
    $temporaryPath = Join-Path ([IO.Path]::GetTempPath()) "sticky-memo-$([guid]::NewGuid())"
    $stage = (New-Item -ItemType Directory -Path $temporaryPath).FullName
    $executable = Join-Path $stage 'sticky-memo.exe'
    Copy-Item -LiteralPath $Binary -Destination $executable
    New-Item -ItemType File -Path (Join-Path $stage '.portable') | Out-Null

    # HKCU의 기존 값과 형식을 보존하고, 처음 만든 키는 비어 있을 때만 제거합니다.
    $themeKey = $currentUser.OpenSubKey($themePath, $true)
    $createdKey = $null -eq $themeKey
    if ($createdKey) { $themeKey = $currentUser.CreateSubKey($themePath) }
    $hadValue = $themeKey.GetValueNames() -contains $themeName
    if ($hadValue) {
        $previousKind = $themeKey.GetValueKind($themeName)
        $previousValue = $themeKey.GetValue($themeName, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    }
    $restoreTheme = $true
    $themeKey.SetValue($themeName, 1, [Microsoft.Win32.RegistryValueKind]::DWord)
    $summary.lightBroadcast = [SmokeDesktop]::NotifyThemeChange()
    $env:RUST_LOG = 'info,sticky_memo=debug'
    # 배포판과 같이 .portable 마커만 사용해 명령줄 옵션이 자동 감지 회귀를 가리지 않게 합니다.
    $launch = @{
        FilePath = $executable
        WorkingDirectory = $stage
        RedirectStandardOutput = Join-Path $OutputDir 'stdout.log'
        RedirectStandardError = Join-Path $OutputDir 'stderr.log'
        PassThru = $true
    }
    $app = Start-Process @launch
    $summary.processId = $app.Id
    Wait-AppWindow
    Test-PortableDatabase
    Save-ThemeImages 'light'
    $lightHub = $summary.screenshots | Where-Object file -EQ 'light-hub.png'

    $themeKey.SetValue($themeName, 0, [Microsoft.Win32.RegistryValueKind]::DWord)
    $summary.darkBroadcast = [SmokeDesktop]::NotifyThemeChange()
    Save-ThemeImages 'dark' $lightHub.meanLuminance

    try {
        $summary.clipboardPaste = Test-ClipboardPaste
    } catch {
        $summary.clipboardPaste = @{ status = 'failed'; reason = $_.Exception.Message }
        throw
    }
    Assert-AppRunning
} catch {
    $summary.errors += $_.Exception.Message
} finally {
    $env:RUST_LOG = $previousLog
    try {
        if ($app -and !$app.HasExited) {
            $summary.aliveBeforeCleanup = $true
            # 트레이가 활성화되면 QuitMode::Explicit이므로 창을 닫은 뒤에도 프로세스가 남을 수 있습니다.
            try {
                [void]$app.CloseMainWindow()
            } finally {
                if (!$app.WaitForExit(2000)) { $app.Kill() }
                if (!$app.WaitForExit(5000)) { throw '앱 종료 대기 시간을 초과했습니다.' }
            }
        } elseif ($app -and !$summary.errors.Count) {
            Assert-AppRunning
        }
    } catch {
        $summary.errors += $_.Exception.Message
    } finally {
        if ($app) { $app.Dispose() }
    }

    try {
        if ($restoreTheme) {
            if ($hadValue) {
                $themeKey.SetValue($themeName, $previousValue, $previousKind)
            } else {
                $themeKey.DeleteValue($themeName, $false)
            }
            if ($createdKey -and !$themeKey.ValueCount -and !$themeKey.SubKeyCount) {
                $currentUser.DeleteSubKey($themePath, $false)
            }
            $summary.restoreBroadcast = [SmokeDesktop]::NotifyThemeChange()
        }
    } catch {
        $summary.errors += "테마 복원 실패. $($_.Exception.Message)"
    } finally {
        if ($themeKey) { $themeKey.Dispose() }
    }

    try {
        if ($stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    } catch {
        $summary.errors += "임시 디렉터리 삭제 실패. $($_.Exception.Message)"
    }
    if (!$summary.errors.Count) { $summary.status = 'passed' }
    $summary | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $OutputDir 'smoke-summary.json') -Encoding utf8NoBOM
    Write-Host "Windows App Smoke $($summary.status) | PID $($summary.processId) | SQLite $($summary.sqlite.journalMode) | Ctrl+V $($summary.clipboardPaste.status)"
}
if ($summary.errors.Count) { throw ($summary.errors -join [Environment]::NewLine) }
