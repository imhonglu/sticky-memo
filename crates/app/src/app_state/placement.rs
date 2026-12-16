//! 디스플레이 작업 영역에 맞춰 창의 위치와 크기, 대상 모니터를 결정합니다.

use gpui_kit::{App, Bounds, DisplayId, WindowOptions, component::TitleBar, point, px, size};

use sticky_memo_domain::{
    MIN_STICKY_HEIGHT, MIN_STICKY_WIDTH, MonitorRect, WindowBounds, clamp_bounds_to_monitors,
    target_monitor_index,
};
use sticky_memo_platform::active_monitors;

use crate::theme::layout::{
    HUB_DEFAULT_HEIGHT, HUB_DEFAULT_WIDTH, HUB_MIN_HEIGHT, HUB_MIN_WIDTH, WINDOW_CASCADE_ORIGIN,
    WINDOW_CASCADE_SLOTS, WINDOW_CASCADE_STEP,
};

/// 열린 창과 생성 중인 창의 수에 따라 새 메모의 시작 좌표를 엇갈리게 배치합니다.
pub(super) fn next_position(count: usize) -> f32 {
    let slot = u8::try_from(count % WINDOW_CASCADE_SLOTS).unwrap_or_default();
    WINDOW_CASCADE_ORIGIN + WINDOW_CASCADE_STEP * f32::from(slot)
}

/// 위치 보정에 사용할 주 모니터를 맨 앞에 두고 나머지 모니터의 순서를 유지합니다.
fn prioritize_primary(displays: &mut [(DisplayId, MonitorRect)], primary: Option<DisplayId>) {
    if let Some(primary) = primary {
        displays.sort_by_key(|(id, _)| *id != primary);
    }
}

/// 논리 좌표로 복원 위치를 보정하고 창 중심이 놓일 디스플레이를 선택합니다.
fn placement_for_open(
    bounds: WindowBounds,
    displays: &[(DisplayId, MonitorRect)],
) -> (WindowBounds, Option<DisplayId>) {
    if displays.is_empty() {
        return (clamp_bounds_to_monitors(bounds, &active_monitors()), None);
    }
    let monitors = displays.iter().map(|(_, rect)| *rect).collect::<Vec<_>>();
    let bounds = clamp_bounds_to_monitors(bounds, &monitors);
    let display = target_monitor_index(&bounds, &monitors).map(|index| displays[index].0);
    (bounds, display)
}

/// 현재 디스플레이에 맞게 메모 창 옵션과 저장할 위치를 구성합니다.
pub(super) fn sticky_options(bounds: WindowBounds, cx: &App) -> (WindowOptions, WindowBounds) {
    let mut displays = cx
        .displays()
        .into_iter()
        .map(|display| {
            let area = display.visible_bounds();
            (
                display.id(),
                MonitorRect {
                    x: area.origin.x.into(),
                    y: area.origin.y.into(),
                    width: area.size.width.into(),
                    height: area.size.height.into(),
                },
            )
        })
        .collect::<Vec<_>>();
    prioritize_primary(
        &mut displays,
        cx.primary_display().map(|display| display.id()),
    );
    let (bounds, display_id) = placement_for_open(bounds, &displays);
    let options = WindowOptions {
        display_id,
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(Bounds::new(
            point(
                px(bounds.x.unwrap_or_default()),
                px(bounds.y.unwrap_or_default()),
            ),
            size(px(bounds.width), px(bounds.height)),
        ))),
        window_min_size: Some(size(px(MIN_STICKY_WIDTH), px(MIN_STICKY_HEIGHT))),
        ..TitleBar::window_options()
    };
    (options, bounds)
}

/// 허브 창의 초기 위치와 최소 크기를 지정합니다.
pub(super) fn hub_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::centered(
            None,
            size(px(HUB_DEFAULT_WIDTH), px(HUB_DEFAULT_HEIGHT)),
            cx,
        )),
        window_min_size: Some(size(px(HUB_MIN_WIDTH), px(HUB_MIN_HEIGHT))),
        ..TitleBar::window_options()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIMARY: MonitorRect = MonitorRect {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    const LEFT: MonitorRect = MonitorRect {
        x: -1280.0,
        y: 0.0,
        width: 1280.0,
        height: 720.0,
    };

    #[test]
    fn new_note_positions_repeat_after_all_cascade_slots() {
        assert_eq!(next_position(0), WINDOW_CASCADE_ORIGIN);
        assert_eq!(
            next_position(2),
            WINDOW_CASCADE_ORIGIN + 2.0 * WINDOW_CASCADE_STEP
        );
        assert_eq!(next_position(WINDOW_CASCADE_SLOTS), WINDOW_CASCADE_ORIGIN);
    }

    #[test]
    fn missing_position_uses_primary_even_when_listed_last() {
        let primary_id = DisplayId::new(2);
        let mut displays = [(DisplayId::new(1), LEFT), (primary_id, PRIMARY)];

        prioritize_primary(&mut displays, Some(primary_id));
        let (bounds, display) = placement_for_open(WindowBounds::default(), &displays);
        assert_eq!(display, Some(primary_id));
        assert_eq!(bounds.x, Some((PRIMARY.width - bounds.width) / 2.0));
    }

    #[test]
    fn restored_center_selects_the_logical_display_after_clamping() {
        let displays = [(DisplayId::new(1), PRIMARY), (DisplayId::new(2), LEFT)];
        let mut bounds = WindowBounds {
            x: Some(-400.0),
            y: Some(30.0),
            ..WindowBounds::default()
        };
        assert_eq!(
            placement_for_open(bounds, &displays),
            (bounds, Some(displays[1].0))
        );
        bounds.x = Some(-80.0);
        assert_eq!(
            placement_for_open(bounds, &displays),
            (bounds, Some(displays[0].0))
        );
        bounds.x = Some(-3000.0);
        let (clamped, display) = placement_for_open(bounds, &displays);
        assert_eq!(clamped.x, Some(0.0));
        assert_eq!(display, Some(displays[0].0));
    }
}
