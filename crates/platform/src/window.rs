use raw_window_handle::HasWindowHandle;

use sticky_memo_domain::MonitorRect;

use crate::PlatformError;

const DEFAULT_WORK_AREA: MonitorRect = MonitorRect {
    x: 0.0,
    y: 0.0,
    width: 1440.0,
    height: 900.0,
};

#[cfg(not(target_os = "windows"))]
/// 개발 환경에서는 창 순서를 유지하고 요청을 로그에 기록합니다.
///
/// # Errors
///
/// Windows 이외의 환경에서는 항상 성공합니다.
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

/// 주 모니터의 작업 영역을 맨 앞에 두고 활성 모니터의 작업 영역을 반환합니다.
/// 조회 결과가 없거나 조회를 지원하지 않으면 기본 작업 영역 하나를 반환합니다.
pub fn active_monitors() -> Vec<MonitorRect> {
    #[cfg(target_os = "windows")]
    {
        let screens = work_areas();
        if !screens.is_empty() {
            return screens;
        }
    }
    vec![DEFAULT_WORK_AREA]
}

#[cfg(target_os = "windows")]
fn work_areas() -> Vec<MonitorRect> {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
    use windows::core::BOOL;

    #[expect(unsafe_code, reason = "Win32 FFI: 동기 모니터 열거 콜백")]
    #[expect(
        clippy::cast_precision_loss,
        reason = "실제 화면 픽셀 좌표는 f32 정밀도 범위 내에 있습니다."
    )]
    // SAFETY: 아래 EnumDisplayMonitors 호출에서만 사용하며 data는 호출 중 유효합니다.
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or_default(),
            ..MONITORINFO::default()
        };
        // SAFETY: 열거 중인 모니터와 크기를 초기화한 출력 버퍼를 전달합니다.
        let success = unsafe { GetMonitorInfoW(monitor, &raw mut info) };
        if success.as_bool() {
            let area = info.rcWork;
            if area.right > area.left && area.bottom > area.top {
                // SAFETY: 동기 콜백 실행 중에는 이 콜백만 벡터에 접근합니다.
                let screens = unsafe { &mut *(data.0 as *mut Vec<MonitorRect>) };
                let rect = MonitorRect {
                    x: area.left as f32,
                    y: area.top as f32,
                    width: area.right.saturating_sub(area.left) as f32,
                    height: area.bottom.saturating_sub(area.top) as f32,
                };
                if info.dwFlags & MONITORINFOF_PRIMARY != 0 {
                    screens.insert(0, rect);
                } else {
                    screens.push(rect);
                }
            }
        } else {
            tracing::warn!(?monitor, "GetMonitorInfoW 호출에 실패했습니다.");
        }
        BOOL(1)
    }

    let mut screens = Vec::new();
    let data = LPARAM(&raw mut screens as isize);
    #[expect(unsafe_code, reason = "Win32 FFI: 모니터 열거")]
    // SAFETY: screens는 동기 열거가 끝날 때까지 이동하거나 해제하지 않습니다.
    let ok = unsafe { EnumDisplayMonitors(None, None, Some(collect), data) };
    if !ok.as_bool() {
        tracing::warn!("EnumDisplayMonitors 호출에 실패했습니다.");
    }
    screens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_areas_are_usable() {
        let areas = active_monitors();
        assert_ne!(areas, []);
        assert!(areas.iter().all(|area| area.intersection_area(*area) > 0.0));
        #[cfg(not(target_os = "windows"))]
        assert_eq!(areas, [DEFAULT_WORK_AREA]);
    }
}
