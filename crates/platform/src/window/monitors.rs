//! 활성 모니터의 작업 영역을 조회합니다.

use sticky_memo_domain::MonitorRect;

const DEFAULT_WORK_AREA: MonitorRect = MonitorRect {
    x: 0.0,
    y: 0.0,
    width: 1440.0,
    height: 900.0,
};

/// 활성 모니터의 작업 영역을 픽셀 단위로 반환합니다.
///
/// Windows에서는 Win32의 `rcWork` 작업 영역을 별도의 DPI 변환 없이 [`MonitorRect`]로 반환합니다.
/// 정상적으로 조회된 주 모니터가 있으면 해당 작업 영역을 목록 맨 앞에 배치합니다.
/// 유효한 작업 영역을 찾지 못하거나 조회를 지원하지 않는 운영체제에서는
/// 원점 `(0, 0)`에서 시작하는 1440 × 900 픽셀의 기본 작업 영역 하나를 반환합니다.
///
/// # Examples
///
/// ```
/// use sticky_memo_platform::active_monitors;
///
/// let areas = active_monitors();
/// assert!(!areas.is_empty());
/// assert!(areas.iter().all(|area| area.width > 0.0 && area.height > 0.0));
/// ```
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

    #[cfg(target_os = "windows")]
    #[test]
    fn win32_work_areas_returns_real_non_empty_monitors() {
        let areas = work_areas();
        assert_ne!(areas, []);
        for area in areas {
            assert!(area.x.is_finite() && area.y.is_finite(), "{area:?}");
            assert!(area.width > 0.0 && area.height > 0.0, "{area:?}");
        }
    }

    #[test]
    fn work_areas_are_usable() {
        let areas = active_monitors();
        assert_ne!(areas, []);
        assert!(areas.iter().all(|area| area.intersection_area(*area) > 0.0));
        #[cfg(not(target_os = "windows"))]
        assert_eq!(areas, [DEFAULT_WORK_AREA]);
    }
}
