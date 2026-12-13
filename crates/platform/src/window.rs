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
pub fn set_window_always_on_top(
    _handle: &impl HasWindowHandle,
    always_on_top: bool,
) -> Result<(), PlatformError> {
    tracing::debug!(always_on_top, "개발 환경에서는 창 순서를 변경하지 않습니다");
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn set_window_always_on_top(
    handle: &impl HasWindowHandle,
    always_on_top: bool,
) -> Result<(), PlatformError> {
    use raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::HWND;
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
    // SAFETY: 호출 중 창 핸들의 대여를 유지하고 위치·크기 인자는 플래그로 무시한다.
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
    result.map_err(|e| PlatformError::WindowControl(e.to_string()))
}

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
    use windows::core::BOOL;

    #[expect(unsafe_code, reason = "Win32 FFI: 동기 모니터 열거 콜백")]
    #[expect(
        clippy::cast_precision_loss,
        reason = "실제 화면 픽셀 좌표는 f32 정밀도 범위 내에 있다"
    )]
    // SAFETY: 아래 EnumDisplayMonitors 호출에서만 사용하며 data는 호출 중 유효하다.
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
        // SAFETY: 열거 중인 모니터와 크기를 초기화한 출력 버퍼를 전달한다.
        let success = unsafe { GetMonitorInfoW(monitor, &raw mut info) };
        if success.as_bool() {
            let area = info.rcWork;
            if area.right > area.left && area.bottom > area.top {
                // SAFETY: 동기 콜백 실행 중에는 이 콜백만 벡터에 접근한다.
                let screens = unsafe { &mut *(data.0 as *mut Vec<MonitorRect>) };
                screens.push(MonitorRect {
                    x: area.left as f32,
                    y: area.top as f32,
                    width: area.right.saturating_sub(area.left) as f32,
                    height: area.bottom.saturating_sub(area.top) as f32,
                });
            }
        }
        BOOL(1)
    }

    let mut screens = Vec::new();
    let data = LPARAM(&raw mut screens as isize);
    #[expect(unsafe_code, reason = "Win32 FFI: 모니터 열거")]
    // SAFETY: screens는 동기 열거가 끝날 때까지 이동하거나 해제하지 않는다.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect), data) };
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
