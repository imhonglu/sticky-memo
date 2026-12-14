use serde::{Deserialize, Serialize};

/// 메모 창의 최소 너비를 정의합니다.
pub const MIN_STICKY_WIDTH: f32 = 240.0;
/// 메모 창의 최소 높이를 정의합니다.
pub const MIN_STICKY_HEIGHT: f32 = 220.0;
/// 메모 창의 기본 너비를 정의합니다.
pub const DEFAULT_STICKY_WIDTH: f32 = 320.0;
/// 메모 창의 기본 높이를 정의합니다.
pub const DEFAULT_STICKY_HEIGHT: f32 = 360.0;

/// 메모 창의 위치와 크기를 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowBounds {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: f32,
    pub height: f32,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: DEFAULT_STICKY_WIDTH,
            height: DEFAULT_STICKY_HEIGHT,
        }
    }
}

impl WindowBounds {
    /// 유한하지 않은 좌표를 제거하고 창 크기를 기본값과 최소 크기 기준에 따라 보정합니다.
    #[must_use]
    pub fn sanitized(self) -> Self {
        Self {
            x: self.x.filter(|x| x.is_finite()),
            y: self.y.filter(|y| y.is_finite()),
            width: if self.width.is_finite() {
                self.width.max(MIN_STICKY_WIDTH)
            } else {
                DEFAULT_STICKY_WIDTH
            },
            height: if self.height.is_finite() {
                self.height.max(MIN_STICKY_HEIGHT)
            } else {
                DEFAULT_STICKY_HEIGHT
            },
        }
    }
}

/// 모니터가 차지하는 직사각형 영역을 나타냅니다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MonitorRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl MonitorRect {
    fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width > 0.0
            && self.height > 0.0
            && (self.x + self.width).is_finite()
            && (self.y + self.height).is_finite()
    }

    /// 오른쪽과 아래쪽 경계를 제외한 영역에 점이 포함되는지 확인합니다.
    pub fn contains_point(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// 두 영역의 교집합 면적을 계산하며 유효하지 않은 영역이 있으면 0을 반환합니다.
    pub fn intersection_area(self, other: Self) -> f32 {
        if !self.is_valid() || !other.is_valid() {
            return 0.0;
        }
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }

    fn shows_header(self, x: f32, y: f32, width: f32) -> bool {
        let visible_width = (x + width).min(self.x + self.width) - x.max(self.x);
        visible_width >= 64.0 && y >= self.y && y + 48.0 <= self.y + self.height
    }
}

/// 제목 표시줄을 잡을 수 있는 위치는 유지하고, 복구가 필요하면 첫 유효 화면을 사용합니다.
pub fn clamp_bounds_to_monitors(bounds: WindowBounds, monitors: &[MonitorRect]) -> WindowBounds {
    let bounds = bounds.sanitized();
    let mut screens = monitors.iter().copied().filter(|screen| screen.is_valid());
    let Some(primary) = screens.next() else {
        return bounds;
    };

    if let (Some(x), Some(y)) = (bounds.x, bounds.y)
        && (primary.shows_header(x, y, bounds.width)
            || screens.any(|screen| screen.shows_header(x, y, bounds.width)))
    {
        return bounds;
    }

    let width = bounds.width.min(primary.width.max(MIN_STICKY_WIDTH));
    let height = bounds.height.min(primary.height.max(MIN_STICKY_HEIGHT));
    let dx = (primary.width - width).max(0.0);
    let dy = (primary.height - height).max(0.0);
    let (x, y) = match (bounds.x, bounds.y) {
        (Some(x), Some(y)) => (
            x.clamp(primary.x, primary.x + dx),
            y.clamp(primary.y, primary.y + dy),
        ),
        _ => (primary.x + dx / 2.0, primary.y + dy / 2.0),
    };
    WindowBounds {
        x: Some(x),
        y: Some(y),
        width,
        height,
    }
}

/// 보정된 창의 중심점을 포함하는 첫 번째 모니터의 인덱스를 반환합니다.
/// 창 좌표가 하나라도 없거나 중심점을 포함하는 모니터가 없으면 `None`을 반환합니다.
pub fn target_monitor_index(bounds: &WindowBounds, monitors: &[MonitorRect]) -> Option<usize> {
    let x = bounds.x?;
    let y = bounds.y?;
    let cx = x + bounds.width / 2.0;
    let cy = y + bounds.height / 2.0;
    monitors.iter().position(|m| m.contains_point(cx, cy))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIMARY: MonitorRect = MonitorRect {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    };

    #[test]
    fn target_monitor_requires_both_coordinates() {
        for (x, y) in [(None, Some(0.0)), (Some(0.0), None), (None, None)] {
            let bounds = WindowBounds {
                x,
                y,
                ..WindowBounds::default()
            };
            assert_eq!(target_monitor_index(&bounds, &[PRIMARY]), None);
        }
    }

    #[test]
    fn target_monitor_uses_first_screen_containing_window_center() {
        let right = MonitorRect {
            x: PRIMARY.width,
            ..PRIMARY
        };
        let bounds = WindowBounds {
            x: Some(PRIMARY.width - DEFAULT_STICKY_WIDTH / 2.0),
            y: Some(0.0),
            ..WindowBounds::default()
        };
        assert_eq!(target_monitor_index(&bounds, &[PRIMARY, right]), Some(1));
        assert_eq!(target_monitor_index(&bounds, &[right, right]), Some(0));
    }

    #[test]
    fn target_monitor_is_absent_when_no_screen_contains_center() {
        let bounds = WindowBounds {
            x: Some(0.0),
            y: Some(700.0),
            ..WindowBounds::default()
        };
        assert_eq!(target_monitor_index(&bounds, &[]), None);
        assert_eq!(target_monitor_index(&bounds, &[PRIMARY]), None);
    }

    #[test]
    fn no_screens_still_sanitizes_values() {
        let bounds = WindowBounds {
            x: Some(f32::INFINITY),
            y: Some(f32::NAN),
            width: f32::NAN,
            height: f32::NEG_INFINITY,
        };
        assert_eq!(
            clamp_bounds_to_monitors(bounds, &[]),
            WindowBounds::default()
        );
        let small = WindowBounds {
            width: -1.0,
            height: 0.0,
            ..WindowBounds::default()
        };
        assert_eq!(
            small.sanitized(),
            WindowBounds {
                width: MIN_STICKY_WIDTH,
                height: MIN_STICKY_HEIGHT,
                ..WindowBounds::default()
            }
        );
    }

    #[test]
    fn rectangles_use_half_open_edges() {
        assert!(PRIMARY.contains_point(0.0, 0.0));
        assert!(!PRIMARY.contains_point(1000.0, 0.0));
        let other = MonitorRect {
            x: 900.0,
            y: 700.0,
            ..PRIMARY
        };
        assert!((PRIMARY.intersection_area(other) - 10000.0).abs() < f32::EPSILON);
        assert!(
            PRIMARY.intersection_area(MonitorRect {
                x: 1000.0,
                ..PRIMARY
            }) < f32::EPSILON
        );
    }

    #[test]
    fn missing_coordinate_centers_both_axes() {
        let bounds = WindowBounds {
            x: Some(30.0),
            ..WindowBounds::default()
        };
        let result = clamp_bounds_to_monitors(bounds, &[PRIMARY]);
        assert_eq!((result.x, result.y), (Some(340.0), Some(220.0)));
    }

    #[test]
    fn unplugging_left_monitor_recovers_window() {
        let left = MonitorRect {
            x: -1000.0,
            ..PRIMARY
        };
        let bounds = WindowBounds {
            x: Some(-900.0),
            y: Some(20.0),
            ..WindowBounds::default()
        };
        assert_eq!(clamp_bounds_to_monitors(bounds, &[PRIMARY, left]), bounds);
        assert_eq!(
            clamp_bounds_to_monitors(bounds, &[PRIMARY]),
            WindowBounds {
                x: Some(0.0),
                ..bounds
            }
        );
    }

    #[test]
    fn hidden_header_recovers_even_when_body_is_visible() {
        let bounds = WindowBounds {
            x: Some(0.0),
            y: Some(-60.0),
            width: 2000.0,
            height: 900.0,
        };
        assert_eq!(
            clamp_bounds_to_monitors(bounds, &[PRIMARY]),
            WindowBounds {
                x: Some(0.0),
                y: Some(0.0),
                width: PRIMARY.width,
                height: PRIMARY.height
            }
        );
    }

    #[test]
    fn header_visibility_requires_both_dimensions() {
        let bounds = WindowBounds {
            x: Some(936.0),
            y: Some(752.0),
            ..WindowBounds::default()
        };
        assert_eq!(clamp_bounds_to_monitors(bounds, &[PRIMARY]), bounds);
        for hidden in [
            WindowBounds {
                x: Some(937.0),
                ..bounds
            },
            WindowBounds {
                y: Some(753.0),
                ..bounds
            },
        ] {
            assert_eq!(
                clamp_bounds_to_monitors(hidden, &[PRIMARY]),
                WindowBounds {
                    x: Some(680.0),
                    y: Some(440.0),
                    ..bounds
                }
            );
        }
    }
}
