//! 현재 사용자의 Run 레지스트리 키에서 자동 실행 설정을 관리합니다.

use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE,
    REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows::core::{HSTRING, Owned, PCWSTR, w};

use super::{AutoStart, OsAutoStart, PlatformError};

const RUN_PATH: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

struct RunKey(Owned<HKEY>);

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
        #[expect(unsafe_code, reason = "Win32 Run 키 핸들의 소유권 이전")]
        // SAFETY: RegCreateKeyExW가 성공해 반환한 하위 키 핸들은 RunKey만 소유합니다.
        let key = unsafe { Owned::new(key) };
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
        #[expect(unsafe_code, reason = "Win32 Run 키 핸들의 소유권 이전")]
        // SAFETY: RegOpenKeyExW가 성공해 반환한 하위 키 핸들은 RunKey만 소유합니다.
        let key = unsafe { Owned::new(key) };
        Ok(Some(Self(key)))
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
                *key.0,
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
            let status = unsafe { RegSetValueExW(*key.0, &name, None, REG_SZ, Some(&data)) };
            check(status)
        } else {
            let Some(key) = RunKey::open(KEY_SET_VALUE)? else {
                return Ok(());
            };
            #[expect(unsafe_code, reason = "Win32 FFI: 자동 실행 값 삭제")]
            // SAFETY: 유효한 키에서 검증된 이름의 값만 삭제합니다.
            let status = unsafe { RegDeleteValueW(*key.0, &name) };
            if status == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            check(status)
        }
    }
}
