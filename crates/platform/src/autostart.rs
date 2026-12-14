use std::path::PathBuf;

use crate::PlatformError;

/// 로그인 시 앱의 자동 실행 여부를 관리합니다.
pub trait AutoStart {
    /// 자동 실행 등록 여부를 반환합니다.
    ///
    /// # Errors
    ///
    /// 앱 이름이 유효하지 않거나 운영체제 설정을 조회할 수 없으면 오류를 반환합니다.
    fn is_enabled(&self) -> Result<bool, PlatformError>;

    /// 자동 실행을 등록하거나 해제합니다.
    ///
    /// # Errors
    ///
    /// 앱 이름이나 등록할 실행 경로가 유효하지 않거나 설정을 변경할 수 없으면 오류를 반환합니다.
    fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError>;
}

#[cfg(not(target_os = "windows"))]
/// 개발 환경에서 자동 실행 상태를 메모리에 보관합니다.
#[derive(Debug)]
pub struct OsAutoStart {
    enabled: std::sync::atomic::AtomicBool,
}

#[cfg(not(target_os = "windows"))]
impl OsAutoStart {
    /// 앱 이름과 경로를 무시하고 자동 실행이 꺼진 상태로 초기화합니다.
    pub fn new(_app_name: impl Into<String>, _exe_path: PathBuf) -> Self {
        Self {
            enabled: false.into(),
        }
    }
}

#[cfg(not(target_os = "windows"))]
impl AutoStart for OsAutoStart {
    fn is_enabled(&self) -> Result<bool, PlatformError> {
        Ok(self.enabled.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError> {
        self.enabled
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(target_os = "windows")]
/// 현재 사용자의 Windows 레지스트리에서 자동 실행을 관리합니다.
#[derive(Debug)]
pub struct OsAutoStart {
    app_name: String,
    exe_path: PathBuf,
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SAM_FLAGS, REG_SZ,
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows::core::{HSTRING, w};

    use super::{AutoStart, OsAutoStart, PathBuf, PlatformError};

    struct RunKey(HKEY);

    fn check(status: WIN32_ERROR) -> Result<(), PlatformError> {
        status
            .ok()
            .map_err(|e| PlatformError::AutoStart(e.to_string()))
    }

    impl RunKey {
        fn open(access: REG_SAM_FLAGS) -> Result<Option<Self>, PlatformError> {
            let mut key = HKEY::default();
            let path = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
            #[expect(unsafe_code, reason = "Win32 FFI: 사용자 Run 키 열기")]
            // SAFETY: 경로는 널 종료 상수이고 유효한 출력 공간으로 key를 전달합니다.
            let status =
                unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path, None, access, &raw mut key) };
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
        /// 자동 실행에 사용할 앱 이름과 실행 파일 경로를 저장합니다.
        pub fn new(app_name: impl Into<String>, exe_path: PathBuf) -> Self {
            Self {
                app_name: app_name.into(),
                exe_path,
            }
        }

        fn value_name(&self) -> Result<HSTRING, PlatformError> {
            if self.app_name.is_empty() || self.app_name.contains('\0') {
                return Err(PlatformError::AutoStart("잘못된 앱 이름".into()));
            }
            Ok(HSTRING::from(self.app_name.as_str()))
        }

        fn command(&self) -> Result<Vec<u8>, PlatformError> {
            let path = self.exe_path.as_os_str();
            let quote = u16::from(b'"');
            if path.is_empty() || path.encode_wide().any(|c| c == 0 || c == quote) {
                return Err(PlatformError::AutoStart("잘못된 실행 파일 경로".into()));
            }
            Ok([quote]
                .into_iter()
                .chain(path.encode_wide())
                .chain([quote, 0])
                .flat_map(u16::to_le_bytes)
                .collect())
        }
    }

    impl AutoStart for OsAutoStart {
        fn is_enabled(&self) -> Result<bool, PlatformError> {
            let name = self.value_name()?;
            let Some(key) = RunKey::open(KEY_QUERY_VALUE)? else {
                return Ok(false);
            };
            #[expect(unsafe_code, reason = "Win32 FFI: 자동 실행 값 존재 확인")]
            // SAFETY: 키와 이름은 호출 동안 유효하며 데이터 출력은 요청하지 않습니다.
            let status = unsafe { RegQueryValueExW(key.0, &name, None, None, None, None) };
            if status == ERROR_FILE_NOT_FOUND {
                return Ok(false);
            }
            check(status)?;
            Ok(true)
        }

        fn set_enabled(&self, enabled: bool) -> Result<(), PlatformError> {
            let name = self.value_name()?;
            let Some(key) = RunKey::open(KEY_SET_VALUE)? else {
                return if enabled {
                    Err(PlatformError::AutoStart("Run 키가 없습니다".into()))
                } else {
                    Ok(())
                };
            };
            if enabled {
                let data = self.command()?;
                #[expect(unsafe_code, reason = "Win32 FFI: 자동 실행 명령 저장")]
                // SAFETY: 키와 이름은 유효하고 data는 널 종료 UTF-16 명령 전체를 포함합니다.
                let status = unsafe { RegSetValueExW(key.0, &name, None, REG_SZ, Some(&data)) };
                check(status)
            } else {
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

#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use super::*;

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
