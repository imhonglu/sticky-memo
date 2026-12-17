//! 모니터 작업 영역과 창의 항상 위에 표시 설정을 관리합니다.

mod monitors;

use raw_window_handle::HasWindowHandle;
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::HWND;

use crate::PlatformError;

pub use monitors::active_monitors;

/// [`set_window_always_on_top`]이 창 순서 변경을 요청한 뒤 확인한 결과를 나타냅니다.
///
/// Windows에서는 `SetWindowPos` 성공 후 `WS_EX_TOPMOST`를 확인합니다.
/// 다른 환경에서는 창 순서를 유지하고 요청값을 [`Self::Applied`]로 반환합니다.
#[doc(alias = "HWND_TOPMOST")]
#[doc(alias = "topmost")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopmostApplyOutcome {
    /// 고정 상태가 요청과 일치함을 나타냅니다.
    Applied(
        /// 항상 위에 표시를 설정하면 `true`, 해제하면 `false`를 전달합니다.
        bool,
    ),
    /// 요청과 다른 고정 상태를 확인했음을 나타냅니다.
    Mismatch {
        /// [`set_window_always_on_top`]에 전달한 설정을 보존합니다.
        requested: bool,
        /// `WS_EX_TOPMOST`로 확인한 실제 고정 상태를 전달합니다.
        actual: bool,
    },
    /// 최초 조회와 한 번의 재조회가 모두 실패해 실제 고정 상태를 알 수 없음을 나타냅니다.
    Unverified {
        /// 두 번의 `GetWindowLongPtrW` 조회가 실패한 이유를 전달합니다.
        reason: String,
    },
}

#[cfg(not(target_os = "windows"))]
/// 개발 환경에서는 창 순서를 유지하고 요청값을 [`TopmostApplyOutcome::Applied`]로 반환합니다.
///
/// # Examples
///
/// ```rust,no_run
/// use raw_window_handle::HasWindowHandle;
/// use sticky_memo_platform::{PlatformError, TopmostApplyOutcome, set_window_always_on_top};
///
/// fn pin_window(window: &impl HasWindowHandle, previous: bool) -> Result<bool, PlatformError> {
///     match set_window_always_on_top(window, true)? {
///         TopmostApplyOutcome::Applied(pinned) => Ok(pinned),
///         TopmostApplyOutcome::Mismatch { actual, .. } => Ok(actual),
///         TopmostApplyOutcome::Unverified { .. } => Ok(previous),
///     }
/// }
/// ```
///
/// # Errors
///
/// Windows 이외의 환경에서는 항상 성공합니다.
#[doc(alias = "HWND_TOPMOST")]
#[doc(alias = "topmost")]
pub fn set_window_always_on_top(
    _handle: &impl HasWindowHandle,
    always_on_top: bool,
) -> Result<TopmostApplyOutcome, PlatformError> {
    tracing::debug!(always_on_top, "개발 환경에서는 창 순서를 변경하지 않습니다");
    Ok(TopmostApplyOutcome::Applied(always_on_top))
}

#[cfg(target_os = "windows")]
/// 창의 항상 위에 표시 설정을 변경하고 `WS_EX_TOPMOST` 확인 결과를 반환합니다.
///
/// 요청과 다르면 [`TopmostApplyOutcome::Mismatch`]를, 한 번 더 조회해도 확인할 수 없으면
/// [`TopmostApplyOutcome::Unverified`]를 반환합니다.
///
/// # Examples
///
/// ```rust,no_run
/// use raw_window_handle::HasWindowHandle;
/// use sticky_memo_platform::{PlatformError, TopmostApplyOutcome, set_window_always_on_top};
///
/// fn pin_window(window: &impl HasWindowHandle, previous: bool) -> Result<bool, PlatformError> {
///     match set_window_always_on_top(window, true)? {
///         TopmostApplyOutcome::Applied(pinned) => Ok(pinned),
///         TopmostApplyOutcome::Mismatch { actual, .. } => Ok(actual),
///         TopmostApplyOutcome::Unverified { .. } => Ok(previous),
///     }
/// }
/// ```
///
/// # Errors
///
/// `Win32` 창 핸들을 얻지 못하거나 `SetWindowPos`가 실패하면 [`PlatformError::WindowControl`]을 반환합니다.
#[doc(alias = "HWND_TOPMOST")]
#[doc(alias = "topmost")]
pub fn set_window_always_on_top(
    handle: &impl HasWindowHandle,
    always_on_top: bool,
) -> Result<TopmostApplyOutcome, PlatformError> {
    use raw_window_handle::RawWindowHandle;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };

    let window = handle
        .window_handle()
        .map_err(|e| PlatformError::WindowControl(e.to_string()))?;
    let RawWindowHandle::Win32(win32) = window.as_raw() else {
        return Err(PlatformError::WindowControl(
            "Win32 창 핸들이 필요합니다".into(),
        ));
    };
    let hwnd = HWND(win32.hwnd.get() as *mut _);
    let order = if always_on_top {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    #[expect(unsafe_code, reason = "Win32 FFI: 창 순서 변경")]
    // SAFETY: 호출 중 창 핸들의 대여를 유지하고 위치·크기 인자는 플래그로 무시합니다.
    let result = unsafe {
        SetWindowPos(
            hwnd,
            Some(order),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
    result.map_err(|e| PlatformError::WindowControl(e.to_string()))?;
    Ok(verify_topmost(always_on_top, || {
        query_window_always_on_top(hwnd)
    }))
}

#[cfg(target_os = "windows")]
fn query_window_always_on_top(hwnd: HWND) -> Result<bool, u32> {
    use windows::Win32::Foundation::{ERROR_SUCCESS, GetLastError, SetLastError};
    use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, WS_EX_TOPMOST};

    // 확장 스타일이 0인 정상 창과 조회 실패를 구분합니다.
    #[expect(
        unsafe_code,
        reason = "Win32 FFI: 창 확장 스타일과 스레드 오류 코드 조회"
    )]
    // SAFETY: 대여 중인 창의 스타일을 읽고 같은 스레드에서 즉시 오류 코드를 확인합니다.
    let (style, error) = unsafe {
        SetLastError(ERROR_SUCCESS);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        (style, GetLastError())
    };
    if style == 0 && error != ERROR_SUCCESS {
        return Err(error.0);
    }
    Ok(style.cast_unsigned() as u64 & u64::from(WS_EX_TOPMOST.0) != 0)
}

#[cfg(any(target_os = "windows", test))]
fn verify_topmost(
    requested: bool,
    mut query: impl FnMut() -> Result<bool, u32>,
) -> TopmostApplyOutcome {
    match query().or_else(|first| query().map_err(|second| (first, second))) {
        Ok(actual) if actual == requested => {
            tracing::debug!(actual, "Win32 창의 항상 위에 표시 설정을 확인했습니다.");
            TopmostApplyOutcome::Applied(actual)
        }
        Ok(actual) => {
            tracing::warn!(
                requested,
                actual,
                "SetWindowPos 성공 후 WS_EX_TOPMOST 상태가 요청과 다릅니다."
            );
            TopmostApplyOutcome::Mismatch { requested, actual }
        }
        Err((first, second)) => {
            let reason =
                format!("GetWindowLongPtrW 조회 및 재조회 실패 (Win32 오류 {first}, {second})");
            tracing::warn!(requested, %reason, "SetWindowPos 성공 후 WS_EX_TOPMOST 상태를 확인하지 못했습니다.");
            TopmostApplyOutcome::Unverified { reason }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verification_retries_only_failed_queries() {
        let mut results = [Err(5), Ok(true)].into_iter();
        assert_eq!(
            verify_topmost(true, || results.next().unwrap()),
            TopmostApplyOutcome::Applied(true)
        );
        let mut results = [Ok(false)].into_iter();
        assert_eq!(
            verify_topmost(true, || results.next().unwrap()),
            TopmostApplyOutcome::Mismatch {
                requested: true,
                actual: false
            }
        );
    }

    #[test]
    fn verification_stops_after_two_errors() {
        let mut results = [Err(5), Err(1400), Ok(true)].into_iter();
        let mut calls = 0;
        let outcome = verify_topmost(false, || {
            calls += 1;
            results.next().unwrap()
        });
        assert_eq!(calls, 2);
        let TopmostApplyOutcome::Unverified { reason } = outcome else {
            panic!("expected Unverified, got {outcome:?}");
        };
        let codes: Vec<_> = reason.split(|c: char| !c.is_ascii_digit()).collect();
        assert!(codes.contains(&"5"), "{reason}");
        assert!(codes.contains(&"1400"), "{reason}");
    }

    #[cfg(target_os = "windows")]
    mod win32 {
        use std::num::NonZeroIsize;

        use raw_window_handle::{HandleError, RawWindowHandle, Win32WindowHandle, WindowHandle};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
        };
        use windows::core::w;

        use super::*;

        struct TestWin32Window(HWND);

        impl TestWin32Window {
            fn new() -> Self {
                #[expect(unsafe_code, reason = "Win32 FFI: 숨김 테스트 창 생성")]
                // SAFETY: 내장 클래스와 제목은 널 종료된 정적 문자열이며 외부 데이터를 전달하지 않습니다.
                let hwnd = unsafe {
                    CreateWindowExW(
                        WINDOW_EX_STYLE::default(),
                        w!("STATIC"),
                        w!(""),
                        WS_OVERLAPPEDWINDOW,
                        0,
                        0,
                        120,
                        120,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                Self(hwnd.expect("테스트 창 생성 실패"))
            }

            fn hwnd(&self) -> HWND {
                self.0
            }

            fn raw_hwnd(&self) -> NonZeroIsize {
                NonZeroIsize::new(self.hwnd().0 as isize).expect("테스트 창 핸들이 null입니다")
            }
        }

        impl Drop for TestWin32Window {
            fn drop(&mut self) {
                #[expect(unsafe_code, reason = "Win32 FFI: 테스트 창 파괴")]
                // SAFETY: HWND를 소유한 래퍼가 생성 스레드에서 한 번만 창을 파괴합니다.
                let _ = unsafe { DestroyWindow(self.0) };
            }
        }

        impl HasWindowHandle for TestWin32Window {
            fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
                let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.raw_hwnd()));
                #[expect(unsafe_code, reason = "Win32 테스트 창 핸들 대여")]
                // SAFETY: 대여가 끝날 때까지 self가 창을 소유합니다.
                Ok(unsafe { WindowHandle::borrow_raw(raw) })
            }
        }

        #[test]
        fn win32_always_on_top_toggles_ws_ex_topmost() {
            let window = TestWin32Window::new();
            assert_eq!(query_window_always_on_top(window.hwnd()), Ok(false));

            for requested in [true, false] {
                assert_eq!(
                    set_window_always_on_top(&window, requested).unwrap(),
                    TopmostApplyOutcome::Applied(requested)
                );
                assert_eq!(query_window_always_on_top(window.hwnd()), Ok(requested));
            }
        }

        #[test]
        fn win32_destroyed_hwnd_returns_window_control_error() {
            struct StaleWindow(NonZeroIsize);

            impl HasWindowHandle for StaleWindow {
                fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
                    let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
                    #[expect(unsafe_code, reason = "Win32 파괴된 창 ID의 오류 경로 검증")]
                    // SAFETY: HWND는 역참조할 포인터가 아닌 정수 ID로, 이 테스트에서만 Win32에 전달합니다.
                    Ok(unsafe { WindowHandle::borrow_raw(raw) })
                }
            }

            let window = TestWin32Window::new();
            let hwnd = window.raw_hwnd();
            drop(window);
            let stale = StaleWindow(hwnd);
            assert!(matches!(
                set_window_always_on_top(&stale, true),
                Err(PlatformError::WindowControl(_))
            ));
        }
    }
}
