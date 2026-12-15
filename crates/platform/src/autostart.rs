//! 로그인 시 실행할 명령과 자동 실행 등록 상태를 관리합니다.

use std::path::PathBuf;

use crate::PlatformError;

/// 로그인 시 앱의 자동 실행 여부를 관리합니다. 운영체제별 구현은 [`OsAutoStart`]에서 제공합니다.
pub trait AutoStart {
    /// 설정한 명령으로 앱이 자동 실행되도록 등록되어 있는지 확인합니다.
    ///
    /// Windows에서 [`OsAutoStart`]는 실행 파일 경로와 인자로 널 종료 `UTF-16` 명령을 구성합니다.
    /// 같은 앱 이름으로 등록된 레지스트리 값의 타입이 `REG_SZ`이고 명령과 등록 데이터의
    /// 바이트열이 길이와 내용까지 모두 일치할 때만 `true`를 반환합니다.
    ///
    /// # Errors
    ///
    /// - 앱 이름이나 실행 명령이 유효하지 않거나 설정 조회에 실패하면 [`PlatformError::AutoStart`]를 반환합니다.
    /// - 현재 실행 파일의 경로를 확인할 수 없으면 [`PlatformError::Io`]를 반환합니다.
    fn is_enabled(&self) -> Result<bool, PlatformError>;

    /// `enabled`가 `true`이면 실행 명령을 등록하고, `false`이면 등록을 해제합니다.
    ///
    /// Windows에서는 앱 이름을 기준으로 기존 명령을 덮어쓰거나 삭제합니다.
    /// 해제할 항목이 없어도 성공합니다.
    ///
    /// # Errors
    ///
    /// - 앱 이름이나 등록할 명령이 유효하지 않거나 설정 변경에 실패하면 [`PlatformError::AutoStart`]를 반환합니다.
    /// - 등록할 때 현재 실행 파일의 경로를 확인할 수 없으면 [`PlatformError::Io`]를 반환합니다.
    fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError>;
}

fn validate_args(args: &[String]) -> Result<(), PlatformError> {
    if args.iter().any(|arg| arg.contains('\0')) {
        return Err(PlatformError::AutoStart(
            "실행 인자에 NUL이 있습니다.".into(),
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "windows", test))]
fn build_command(
    path: impl Iterator<Item = u16>,
    args: &[String],
) -> Result<Vec<u16>, PlatformError> {
    validate_args(args)?;
    let quote = u16::from(b'"');
    let mut command = vec![quote];
    for unit in path {
        if unit == 0 || unit == quote {
            return Err(PlatformError::AutoStart("잘못된 실행 파일 경로".into()));
        }
        command.push(unit);
    }
    if command.len() == 1 {
        return Err(PlatformError::AutoStart("빈 실행 파일 경로".into()));
    }
    command.push(quote);
    for arg in args {
        command.push(u16::from(b' '));
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            command.extend(arg.encode_utf16());
            continue;
        }

        command.push(quote);
        // Windows 인자 파서는 따옴표 바로 앞의 역슬래시 두 개를 하나로 해석합니다.
        // https://learn.microsoft.com/cpp/c-language/parsing-c-command-line-arguments
        let slash = u16::from(b'\\');
        let mut slashes = 0;
        for unit in arg.encode_utf16() {
            if unit == quote {
                command.extend(std::iter::repeat_n(slash, slashes + 1));
            }
            command.push(unit);
            slashes = if unit == slash { slashes + 1 } else { 0 };
        }
        command.extend(std::iter::repeat_n(slash, slashes));
        command.push(quote);
    }
    command.push(0);
    Ok(command)
}

/// Windows에서는 현재 사용자의 레지스트리 `Run` 키로 자동 실행을 관리합니다.
///
/// 다른 운영체제에서는 인스턴스마다 등록 상태를 메모리에만 보관하며
/// 초기 상태는 비활성입니다. 생성 후 [`AutoStart::set_enabled`]로 등록 상태를 변경합니다.
///
/// # Examples
///
/// ```rust,no_run
/// use sticky_memo_platform::{AutoStart, OsAutoStart};
///
/// let startup = OsAutoStart::with_args("Sticky Memo", vec!["--portable".into()]);
/// startup.set_enabled(true)?;
/// assert!(startup.is_enabled()?);
/// # Ok::<(), sticky_memo_platform::PlatformError>(())
/// ```
#[doc(alias = "HKCU")]
#[derive(Debug)]
pub struct OsAutoStart {
    #[cfg(target_os = "windows")]
    app_name: String,
    #[cfg(target_os = "windows")]
    exe_path: Option<PathBuf>,
    args: Vec<String>,
    #[cfg(not(target_os = "windows"))]
    enabled: std::sync::atomic::AtomicBool,
}

impl OsAutoStart {
    /// 지정한 실행 파일을 인자 없이 등록하도록 초기화합니다.
    ///
    /// Windows에서는 `app_name`을 레지스트리 값 이름으로 사용합니다.
    pub fn new(app_name: impl Into<String>, exe_path: PathBuf) -> Self {
        Self::from_parts(app_name, Some(exe_path), Vec::new())
    }

    /// 현재 실행 파일을 지정한 인자와 함께 등록하도록 초기화합니다.
    ///
    /// Windows에서는 조회하거나 등록할 때 현재 실행 파일의 경로를 확인합니다.
    pub fn with_args(app_name: impl Into<String>, args: Vec<String>) -> Self {
        Self::from_parts(app_name, None, args)
    }

    fn from_parts(
        app_name: impl Into<String>,
        exe_path: Option<PathBuf>,
        args: Vec<String>,
    ) -> Self {
        #[cfg(not(target_os = "windows"))]
        let _ = (app_name, exe_path);
        Self {
            #[cfg(target_os = "windows")]
            app_name: app_name.into(),
            #[cfg(target_os = "windows")]
            exe_path,
            args,
            #[cfg(not(target_os = "windows"))]
            enabled: false.into(),
        }
    }
}

#[cfg(not(target_os = "windows"))]
impl AutoStart for OsAutoStart {
    fn is_enabled(&self) -> Result<bool, PlatformError> {
        validate_args(&self.args)?;
        Ok(self.enabled.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError> {
        if enabled {
            validate_args(&self.args)?;
        }
        self.enabled
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(target_os = "windows")]
mod win32;

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_command(path: &str, args: &[&str], expected: &str) {
        let args = args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        let command = build_command(path.encode_utf16(), &args).unwrap();
        assert_eq!(
            command,
            expected.encode_utf16().chain([0]).collect::<Vec<_>>()
        );
    }

    #[test]
    fn quotes_executable_without_args() {
        assert_command(r"C:\sticky.exe", &[], r#""C:\sticky.exe""#);
    }

    #[test]
    fn preserves_portable_flag_after_spaced_path() {
        assert_command(
            r"C:\Sticky Memo\sticky.exe",
            &["--portable"],
            r#""C:\Sticky Memo\sticky.exe" --portable"#,
        );
    }

    #[test]
    fn escapes_quotes_empty_args_and_trailing_backslashes() {
        assert_command(
            "app.exe",
            &["", r#"a\"b"#, r"C:\my notes\"],
            r#""app.exe" "" "a\\\"b" "C:\my notes\\""#,
        );
    }

    #[test]
    fn rejects_nul_in_args() {
        assert!(matches!(
            build_command("app.exe".encode_utf16(), &["--bad\0arg".into()]),
            Err(PlatformError::AutoStart(_))
        ));
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn toggles_auto_start() {
        let manager = OsAutoStart::new("sticky-memo-test", PathBuf::from("sticky memo"));
        assert!(!manager.is_enabled().unwrap());
        manager.set_enabled(true).unwrap();
        assert!(manager.is_enabled().unwrap());
        manager.set_enabled(false).unwrap();
        assert!(!manager.is_enabled().unwrap());
    }
}
