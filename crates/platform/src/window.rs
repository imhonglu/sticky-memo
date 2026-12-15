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
        let mut results = [Err(5), Err(1400)].into_iter();
        assert!(matches!(
            verify_topmost(false, || results.next().unwrap()),
            TopmostApplyOutcome::Unverified { reason } if reason.contains("1400")
        ));
    }
}
