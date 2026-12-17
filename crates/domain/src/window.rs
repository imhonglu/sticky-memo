//! 스티키 창의 위치와 크기를 복원하고 대상 모니터를 선택합니다.
//!
//! 도메인은 DPI 변환을 수행하지 않습니다. 호출자는 모든 [`WindowBounds`]와 [`MonitorRect`]를
//! 논리 좌표 또는 물리 좌표 중 하나로 통일해 전달해야 합니다.

use serde::{Deserialize, Serialize};

/// 스티키 창의 최소 너비를 픽셀 단위로 정의합니다.
pub const MIN_STICKY_WIDTH: f32 = 240.0;
/// 스티키 창의 최소 높이를 픽셀 단위로 정의합니다.
pub const MIN_STICKY_HEIGHT: f32 = 220.0;
/// 새 스티키 창의 기본 너비를 픽셀 단위로 정의합니다.
pub const DEFAULT_STICKY_WIDTH: f32 = 320.0;
/// 새 스티키 창의 기본 높이를 픽셀 단위로 정의합니다.
pub const DEFAULT_STICKY_HEIGHT: f32 = 360.0;

/// 스티키 창의 위치와 크기를 픽셀 단위로 나타냅니다.
///
/// 도메인은 DPI 변환을 수행하지 않으므로 창과 모든 [`MonitorRect`]에
/// 동일한 좌표계(논리 좌표 또는 물리 좌표)를 사용해야 합니다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowBounds {
    /// 창 왼쪽 가장자리의 가로 좌표를 지정하며 위치를 모르면 `None`을 사용합니다.
    pub x: Option<f32>,
    /// 창 위쪽 가장자리의 세로 좌표를 지정하며 위치를 모르면 `None`을 사용합니다.
    pub y: Option<f32>,
    /// 창의 너비를 지정하며 기본값으로 [`DEFAULT_STICKY_WIDTH`]를 사용합니다.
    pub width: f32,
    /// 창의 높이를 지정하며 기본값으로 [`DEFAULT_STICKY_HEIGHT`]를 사용합니다.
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
    /// 각 축에서 유한하지 않은 좌표를 `None`으로, 유한하지 않은 크기를 기본값으로 교체합니다.
    ///
    /// 유한한 너비와 높이는 각각 [`MIN_STICKY_WIDTH`]와 [`MIN_STICKY_HEIGHT`] 이상으로 보정합니다.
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

/// [`WindowBounds`]와 같은 좌표계에서 모니터의 작업 영역을 픽셀 단위로 나타냅니다.
///
/// 너비와 높이가 양수이고 네 변의 좌표가 모두 유한한 영역을 유효한 작업 영역으로 취급합니다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MonitorRect {
    /// 작업 영역의 왼쪽 경계를 지정하며 원점 왼쪽에서는 음수를 사용합니다.
    pub x: f32,
    /// 작업 영역의 위쪽 경계를 지정하며 원점 위쪽에서는 음수를 사용합니다.
    pub y: f32,
    /// 왼쪽 경계에서 오른쪽 경계까지의 거리를 지정합니다.
    pub width: f32,
    /// 위쪽 경계에서 아래쪽 경계까지의 거리를 지정합니다.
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

    /// 왼쪽과 위쪽 경계는 포함하고 오른쪽과 아래쪽 경계는 제외하여 점의 포함 여부를 판별합니다.
    pub fn contains_point(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// 두 작업 영역이 겹치는 면적을 제곱픽셀 단위로 계산하며 유효하지 않은 영역이 있으면 0을 반환합니다.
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

/// 제목 표시줄을 잡을 수 있도록 창의 위치와 크기를 보정합니다.
///
/// 먼저 [`WindowBounds::sanitized`]를 적용합니다. 유효한 화면이 없거나 한 화면에
/// 창 상단이 너비 64픽셀, 높이 48픽셀 이상 보이면 이 결과를 그대로 반환합니다.
///
/// 그 외에는 최소 크기를 유지하면서 첫 번째 유효한 화면에 맞춰 창을 축소하고 위치를 조정합니다.
/// 좌표가 하나라도 없으면 두 축 모두 화면 중앙에 맞춥니다.
///
/// # Examples
///
/// ```
/// # use sticky_memo_domain::{MonitorRect, WindowBounds, clamp_bounds_to_monitors};
/// let screen = MonitorRect { x: 0.0, y: 0.0, width: 1000.0, height: 800.0 };
/// let left = MonitorRect { x: -1000.0, ..screen };
/// let saved = WindowBounds { x: Some(-900.0), y: Some(20.0), ..Default::default() };
/// assert_eq!(clamp_bounds_to_monitors(saved, &[screen, left]), saved);
///
/// let restored = clamp_bounds_to_monitors(saved, &[screen]);
/// assert_eq!((restored.x, restored.y), (Some(0.0), Some(20.0)));
/// ```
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

/// 창 중심점을 포함하는 첫 번째 모니터의 인덱스를 0부터 세어 반환합니다.
///
/// 입력 좌표를 그대로 사용하므로 복원 위치를 보정하려면 먼저 [`clamp_bounds_to_monitors`]를 호출합니다.
/// 경계에 있는 점은 [`MonitorRect::contains_point`]의 규칙을 따릅니다.
/// 창 좌표가 하나라도 없거나 중심점을 포함하는 모니터가 없으면 `None`을 반환합니다.
///
/// # Examples
///
/// ```
/// # use sticky_memo_domain::{MonitorRect, WindowBounds, target_monitor_index};
/// let left = MonitorRect { x: 0.0, y: 0.0, width: 1000.0, height: 800.0 };
/// let right = MonitorRect { x: 1000.0, ..left };
/// let bounds = WindowBounds { x: Some(850.0), y: Some(0.0), width: 300.0, height: 300.0 };
/// assert_eq!(target_monitor_index(&bounds, &[left, right]), Some(1));
/// assert_eq!(target_monitor_index(&bounds, &[left]), None);
/// ```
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
    use crate::color::StickyColor;
    use crate::note::Note;

    const PRIMARY: MonitorRect = MonitorRect {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 800.0,
    };

    #[test]
    fn empty_note_can_be_restored_without_monitors() {
        let note = Note::new("", StickyColor::default(), time::OffsetDateTime::UNIX_EPOCH);
        assert_eq!(note.title(), "제목 없는 메모");
        assert_eq!(
            clamp_bounds_to_monitors(note.bounds, &[]),
            WindowBounds::default()
        );
    }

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
