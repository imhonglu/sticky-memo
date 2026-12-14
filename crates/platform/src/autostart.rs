use std::path::PathBuf;

use crate::PlatformError;

/// 로그인 시 앱의 자동 실행 여부를 관리합니다.
pub trait AutoStart {
    /// 자동 실행 등록 여부를 반환합니다.
    ///
    /// # Errors
    ///
    /// 앱 이름이나 실행 경로·인자가 유효하지 않거나 운영체제 설정을 조회할 수 없으면 오류를 반환합니다.
    fn is_enabled(&self) -> Result<bool, PlatformError>;

    /// 자동 실행을 등록하거나 해제합니다.
    ///
    /// # Errors
    ///
    /// 앱 이름이나 등록할 실행 경로·인자가 유효하지 않거나 설정을 변경할 수 없으면 오류를 반환합니다.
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

/// Windows에서는 사용자 레지스트리로, 개발 환경에서는 메모리로 자동 실행을 관리합니다.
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
    pub fn new(app_name: impl Into<String>, exe_path: PathBuf) -> Self {
        Self::from_parts(app_name, Some(exe_path), Vec::new())
    }

    /// 현재 실행 파일을 지정한 인자와 함께 등록하도록 초기화합니다.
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
mod win32 {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE,
        REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteValueW,
        RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    use super::{AutoStart, OsAutoStart, PlatformError};

    const RUN_PATH: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

    struct RunKey(HKEY);

    fn check(status: WIN32_ERROR) -> Result<(), PlatformError> {
        status
            .ok()
            .map_err(|e| PlatformError::AutoStart(e.to_string()))
    }

    impl RunKey {
        fn create() -> Result<Self, PlatformError> {
            let mut key = HKEY::default();
            #[expect(unsafe_code, reason = "Win32 FFI로 사용자 Run 키를 생성하거나 엽니다.")]
            // SAFETY: 경로는 널 종료 상수이며 key는 호출 중 유효한 출력 공간입니다.
            let status = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    RUN_PATH,
                    None,
                    None,
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE,
                    None,
                    &raw mut key,
                    None,
                )
            };
            check(status)?;
            Ok(Self(key))
        }

        fn open(access: REG_SAM_FLAGS) -> Result<Option<Self>, PlatformError> {
            let mut key = HKEY::default();
            #[expect(unsafe_code, reason = "Win32 FFI: 사용자 Run 키 열기")]
            // SAFETY: 경로는 널 종료 상수이고 유효한 출력 공간으로 key를 전달합니다.
            let status =
                unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_PATH, None, access, &raw mut key) };
            if status == ERROR_FILE_NOT_FOUND {
                return Ok(None);
            }
            check(status)?;
            Ok(Some(Self(key)))
        }
    }

    impl Drop for RunKey {
        fn drop(&mut self) {
            #[expect(unsafe_code, reason = "Win32 FFI: Run 키 해제")]
            // SAFETY: 성공적으로 연 키만 소유하고 한 번만 닫습니다.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    impl OsAutoStart {
        fn value_name(&self) -> Result<HSTRING, PlatformError> {
            if self.app_name.is_empty() || self.app_name.contains('\0') {
                return Err(PlatformError::AutoStart("잘못된 앱 이름".into()));
            }
            Ok(HSTRING::from(self.app_name.as_str()))
        }

        fn command(&self) -> Result<Vec<u8>, PlatformError> {
            let current;
            let path = if let Some(path) = &self.exe_path {
                path
            } else {
                current = std::env::current_exe()?;
                &current
            };
            Ok(
                super::build_command(path.as_os_str().encode_wide(), &self.args)?
                    .into_iter()
                    .flat_map(u16::to_le_bytes)
                    .collect(),
            )
        }
    }

    impl AutoStart for OsAutoStart {
        fn is_enabled(&self) -> Result<bool, PlatformError> {
            let name = self.value_name()?;
            let Some(key) = RunKey::open(KEY_QUERY_VALUE)? else {
                return Ok(false);
            };
            let expected = self.command()?;
            let mut data = vec![0; expected.len()];
            let mut size = u32::try_from(data.len())
                .map_err(|_| PlatformError::AutoStart("자동 실행 명령이 너무 깁니다.".into()))?;
            let mut kind = REG_VALUE_TYPE::default();
            #[expect(
                unsafe_code,
                reason = "Win32 FFI로 자동 실행 값의 타입과 내용을 조회합니다."
            )]
            // SAFETY: 키와 이름은 호출 중 유효하며 size는 쓰기 가능한 버퍼의 바이트 수입니다.
            let status = unsafe {
                RegQueryValueExW(
                    key.0,
                    &name,
                    None,
                    Some(&raw mut kind),
                    Some(data.as_mut_ptr()),
                    Some(&raw mut size),
                )
            };
            // 기대 명령보다 긴 값은 버퍼를 늘려 다시 읽지 않아도 불일치로 판정합니다.
            if matches!(status, ERROR_FILE_NOT_FOUND | ERROR_MORE_DATA) {
                return Ok(false);
            }
            check(status)?;
            Ok(kind == REG_SZ && size as usize == expected.len() && data == expected)
        }

        fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError> {
            let name = self.value_name()?;
            if enabled {
                let data = self.command()?;
                let key = RunKey::create()?;
                #[expect(unsafe_code, reason = "Win32 FFI: 자동 실행 명령 저장")]
                // SAFETY: 키와 이름은 유효하고 data는 널 종료 UTF-16 명령 전체를 포함합니다.
                let status = unsafe { RegSetValueExW(key.0, &name, None, REG_SZ, Some(&data)) };
                check(status)
            } else {
                let Some(key) = RunKey::open(KEY_SET_VALUE)? else {
                    return Ok(());
                };
                #[expect(unsafe_code, reason = "Win32 FFI: 자동 실행 값 삭제")]
                // SAFETY: 유효한 키에서 검증된 이름의 값만 삭제합니다.
                let status = unsafe { RegDeleteValueW(key.0, &name) };
                if status == ERROR_FILE_NOT_FOUND {
                    return Ok(());
                }
                check(status)
            }
        }
    }
}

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
