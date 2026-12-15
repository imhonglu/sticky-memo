use std::fmt;

use crate::PlatformError;

/// 가드가 살아 있는 동안 같은 앱의 중복 실행을 방지합니다.
pub struct SingleInstanceGuard {
    #[cfg(target_os = "windows")]
    handle: windows::Win32::Foundation::HANDLE,
    #[cfg(not(target_os = "windows"))]
    id: String,
    #[cfg(not(target_os = "windows"))]
    file: std::fs::File,
}

impl fmt::Debug for SingleInstanceGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SingleInstanceGuard")
            .finish_non_exhaustive()
    }
}

impl SingleInstanceGuard {
    /// 앱 ID의 영숫자와 `-`, `_`, `.` 이외 문자를 `_`로 치환한 이름으로 잠금을 획득합니다.
    ///
    /// # Errors
    ///
    /// 같은 이름의 잠금이 사용 중이면 [`PlatformError::AlreadyRunning`]을,
    /// 운영체제의 잠금 처리에 실패하면 [`PlatformError::Io`]를 반환합니다.
    pub fn acquire(app_id: &str) -> Result<Self, PlatformError> {
        let id = app_id.replace(
            |c: char| !c.is_alphanumeric() && !matches!(c, '-' | '_' | '.'),
            "_",
        );
        Self::lock(&id)
    }
}

#[cfg(not(target_os = "windows"))]
mod portable {
    use std::collections::HashSet;
    use std::fs::{File, TryLockError};
    use std::sync::{LazyLock, Mutex, PoisonError};

    use super::{PlatformError, SingleInstanceGuard};

    static ACTIVE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

    impl SingleInstanceGuard {
        pub(super) fn lock(id: &str) -> Result<Self, PlatformError> {
            let mut active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
            if active.contains(id) {
                return Err(PlatformError::AlreadyRunning);
            }
            // 파일을 지우면 다른 프로세스가 같은 경로에 별도의 잠금 파일을 만들 수 있습니다.
            let file = File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(std::env::temp_dir().join(format!("{id}.lock")))?;
            file.try_lock().map_err(|error| match error {
                TryLockError::WouldBlock => PlatformError::AlreadyRunning,
                TryLockError::Error(error) => PlatformError::Io(error),
            })?;
            active.insert(id.to_owned());
            Ok(Self {
                id: id.to_owned(),
                file,
            })
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            let mut active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = self.file.unlock();
            active.remove(&self.id);
        }
    }
}

#[cfg(target_os = "windows")]
mod win32 {
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::HSTRING;

    use super::{PlatformError, SingleInstanceGuard};

    impl SingleInstanceGuard {
        pub(super) fn lock(id: &str) -> Result<Self, PlatformError> {
            let name = HSTRING::from(format!("Local\\{id}"));
            #[expect(unsafe_code, reason = "Win32 FFI: 이름 있는 뮤텍스 생성 및 상태 확인")]
            // SAFETY: name은 호출 중 유효한 UTF-16 문자열이며 기본 보안 속성을 사용합니다.
            let (handle, status) = unsafe {
                let handle = CreateMutexW(None, false, &name).map_err(std::io::Error::from)?;
                (handle, GetLastError())
            };
            let guard = Self { handle };
            if status == ERROR_ALREADY_EXISTS {
                return Err(PlatformError::AlreadyRunning);
            }
            Ok(guard)
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            #[expect(unsafe_code, reason = "Win32 FFI: 뮤텍스 핸들 해제")]
            // SAFETY: 성공한 CreateMutexW 호출에서 받은 핸들을 한 번만 닫습니다.
            let _ = unsafe { CloseHandle(self.handle) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_is_blocked_until_drop() {
        let id = format!("sticky-memo/test-{}", std::process::id());
        let guard = SingleInstanceGuard::acquire(&id).unwrap();
        assert!(matches!(
            SingleInstanceGuard::acquire(&id),
            Err(PlatformError::AlreadyRunning)
        ));
        assert_eq!(format!("{guard:?}"), "SingleInstanceGuard { .. }");
        drop(guard);
        let _again = SingleInstanceGuard::acquire(&id).unwrap();
    }

    #[test]
    fn another_process_cannot_acquire_the_same_id() {
        const CHILD_ID: &str = "STICKY_MEMO_TEST_CHILD_LOCK_ID";
        if let Ok(id) = std::env::var(CHILD_ID) {
            assert!(matches!(
                SingleInstanceGuard::acquire(&id),
                Err(PlatformError::AlreadyRunning)
            ));
            return;
        }

        let id = format!("sticky-memo-process-{}", std::process::id());
        let _guard = SingleInstanceGuard::acquire(&id).unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "instance::tests::another_process_cannot_acquire_the_same_id",
            ])
            .env(CHILD_ID, id)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        // --exact에 일치하는 테스트가 없어도 자식 프로세스는 정상 종료합니다.
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "{output:?}"
        );
    }
}
