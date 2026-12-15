mod monitors;

use raw_window_handle::HasWindowHandle;

use crate::PlatformError;

pub use monitors::active_monitors;

#[cfg(not(target_os = "windows"))]
/// 개발 환경에서는 창 순서를 유지하고 요청을 로그에 기록합니다.
///
/// # Errors
///
/// Windows 이외의 환경에서는 항상 성공합니다.
#[doc(alias = "HWND_TOPMOST")]
#[doc(alias = "topmost")]
pub fn set_window_always_on_top(
    _handle: &impl HasWindowHandle,
    always_on_top: bool,
) -> Result<(), PlatformError> {
    tracing::debug!(always_on_top, "개발 환경에서는 창 순서를 변경하지 않습니다");
    Ok(())
}

#[cfg(target_os = "windows")]
/// 창을 항상 위에 표시하도록 설정하거나 해제합니다.
///
/// # Errors
///
/// Win32 창 핸들을 얻지 못하거나 창 순서 변경 또는 상태 확인에 실패하면 오류를 반환합니다.
/// 실제 상단 고정 상태가 요청과 다른 경우에도 오류를 반환합니다.
#[doc(alias = "HWND_TOPMOST")]
#[doc(alias = "topmost")]
pub fn set_window_always_on_top(
    handle: &impl HasWindowHandle,
    always_on_top: bool,
) -> Result<(), PlatformError> {
    use raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::{ERROR_SUCCESS, GetLastError, HWND, SetLastError};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SetWindowPos, WS_EX_TOPMOST,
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
        return Err(PlatformError::WindowControl(format!(
            "GetWindowLongPtrW 호출에 실패했습니다. Win32 오류 {}",
            error.0
        )));
    }
    let applied = style.cast_unsigned() as u64 & u64::from(WS_EX_TOPMOST.0) != 0;
    tracing::debug!(
        requested = always_on_top,
        applied,
        "Win32 창 항상 위 상태를 적용했습니다."
    );
    if applied != always_on_top {
        tracing::warn!(
            requested = always_on_top,
            applied,
            "Win32 SetWindowPos 성공 후 WS_EX_TOPMOST 상태가 요청과 다릅니다."
        );
        return Err(PlatformError::WindowControl(format!(
            "WS_EX_TOPMOST 상태가 요청과 다릅니다. 요청={always_on_top}, 적용={applied}"
        )));
    }
    Ok(())
}
