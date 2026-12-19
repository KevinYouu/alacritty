//! Geometry and input math for the scrollback scrollbar.

use crate::display::SizeInfo;

/// How much faster scrolling with the pointer over the scrollbar is.
pub const WHEEL_MULTIPLIER: f64 = 3.;

/// Scrollbar width, margin, hit area extension and minimum thumb height in logical pixels.
const WIDTH: f32 = 6.;
const MARGIN: f32 = 2.;
const HIT_PADDING: f32 = 4.;
const MIN_THUMB_HEIGHT: f32 = 24.;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScrollbarRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScrollbarDrag {
    /// Distance between the pointer and the top of the thumb.
    pub grab_offset: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScrollbarVisual {
    pub track: Option<ScrollbarRect>,
    pub thumb: ScrollbarRect,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScrollbarGeometry {
    track: ScrollbarRect,
    thumb: ScrollbarRect,
    hit: ScrollbarRect,
    history_size: usize,
    display_offset: usize,
}

impl ScrollbarGeometry {
    pub fn new(
        size_info: &SizeInfo,
        history_size: usize,
        screen_lines: usize,
        display_offset: usize,
        scale_factor: f32,
    ) -> Option<Self> {
        if history_size == 0 || screen_lines == 0 {
            return None;
        }

        let scale_factor = scale_factor.max(0.1);
        let window_width = size_info.width();
        let bar_width = (WIDTH * scale_factor).min(window_width);
        let margin = (MARGIN * scale_factor).min((window_width - bar_width).max(0.));
        let x = (window_width - margin - bar_width).max(0.);
        let y = size_info.padding_y();
        let track_height = screen_lines as f32 * size_info.cell_height();
        if track_height <= 0. {
            return None;
        }

        let track = ScrollbarRect { x, y, width: bar_width, height: track_height };
        let min_thumb_height = (MIN_THUMB_HEIGHT * scale_factor).min(track_height);
        let thumb_height = (track_height * screen_lines as f32
            / (history_size + screen_lines) as f32)
            .max(min_thumb_height)
            .min(track_height);
        let thumb_y = thumb_y(track, thumb_height, history_size, display_offset);
        let thumb = ScrollbarRect { x, y: thumb_y, width: bar_width, height: thumb_height };

        let hit_x = (x - HIT_PADDING * scale_factor).max(0.);
        let hit = ScrollbarRect { x: hit_x, y, width: window_width - hit_x, height: track_height };

        Some(Self {
            track,
            thumb,
            hit,
            history_size,
            display_offset: display_offset.min(history_size),
        })
    }

    /// Check whether the pointer is anywhere in the scrollbar's interaction area.
    #[inline]
    pub fn contains(&self, x: usize, y: usize) -> bool {
        rect_contains(self.hit, x as f32, y as f32)
    }

    /// Check whether the pointer is over the thumb.
    #[inline]
    pub fn thumb_contains(&self, x: usize, y: usize) -> bool {
        rect_contains(self.thumb, x as f32, y as f32)
    }

    /// Offset between the pointer and the top of the thumb.
    #[inline]
    pub fn grab_offset(&self, y: usize) -> f32 {
        (y as f32 - self.thumb.y).clamp(0., self.thumb.height)
    }

    /// Offset to use when jumping from the track.
    #[inline]
    pub fn track_grab_offset(&self) -> f32 {
        self.thumb.height / 2.
    }

    /// Scrollbar position for a pointer with the given grab offset.
    #[inline]
    pub fn target_offset(&self, y: usize, grab_offset: f32) -> usize {
        let track = self.track;
        let travel = track.height - self.thumb.height;
        if travel <= 0. {
            return self.display_offset;
        }

        let thumb_top = (y as f32 - grab_offset).clamp(track.y, track.y + travel);
        let fraction_from_top = (thumb_top - track.y) / travel;

        (self.history_size as f32 * (1. - fraction_from_top))
            .round()
            .clamp(0., self.history_size as f32) as usize
    }

    pub fn visual(&self, show_track: bool) -> ScrollbarVisual {
        ScrollbarVisual { track: show_track.then_some(self.track), thumb: self.thumb }
    }
}

/// Compute the vertical thumb position for a display offset.
fn thumb_y(
    track: ScrollbarRect,
    thumb_height: f32,
    history_size: usize,
    display_offset: usize,
) -> f32 {
    let display_offset = display_offset.min(history_size);
    let fraction_from_top = (history_size - display_offset) as f32 / history_size as f32;
    let travel = (track.height - thumb_height).max(0.);

    track.y + travel * fraction_from_top
}

#[inline]
fn rect_contains(rect: ScrollbarRect, x: f32, y: f32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

/// Extract a pure vertical line-based wheel movement.
///
/// Diagonal line deltas stay on the normal path so their horizontal component is not dropped.
pub fn vertical_line_delta(columns: f32, lines: f32) -> Option<f32> {
    (columns == 0. && lines != 0.).then_some(lines)
}

/// Extract vertical pixel scrolling, ignoring horizontally dominant gestures.
///
/// This mirrors the horizontal scrolling heuristic used by the normal mouse wheel path.
pub fn vertical_pixel_delta(x: f64, y: f64) -> Option<f64> {
    if !x.is_finite() || !y.is_finite() || y == 0. {
        return None;
    }

    if x.abs() / x.hypot(y) > 0.9 {
        return None;
    }

    Some(y)
}

/// Accumulate pixel scroll deltas and return the number of whole lines to scroll.
///
/// The fraction of a line that remains stays in `accumulated` so switching input devices does not
/// change the effective speed.
pub fn accumulate_lines(accumulated: &mut f64, delta_y: f64, cell_height: f64) -> i32 {
    if !delta_y.is_finite() || !cell_height.is_finite() || cell_height <= 0. {
        return 0;
    }

    *accumulated += delta_y;
    let lines = (*accumulated / cell_height).trunc();
    let clamped = lines.clamp(i32::MIN as f64, i32::MAX as f64);
    *accumulated -= clamped * cell_height;

    clamped as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size_info() -> SizeInfo {
        SizeInfo::new(800., 600., 10., 20., 0., 0., false)
    }

    fn geometry(history: usize, screen: usize, offset: usize) -> ScrollbarGeometry {
        ScrollbarGeometry::new(&size_info(), history, screen, offset, 1.).unwrap()
    }

    #[test]
    fn no_history_has_no_scrollbar() {
        assert!(ScrollbarGeometry::new(&size_info(), 0, 30, 0, 1.).is_none());
    }

    #[test]
    fn thumb_tracks_offsets() {
        let bottom = geometry(100, 20, 0);
        let top = geometry(100, 20, 100);
        let middle = geometry(100, 20, 50);

        assert_eq!(bottom.thumb.y + bottom.thumb.height, bottom.track.y + bottom.track.height);
        assert_eq!(top.thumb.y, top.track.y);
        assert!(middle.thumb.y > top.thumb.y && middle.thumb.y < bottom.thumb.y);
    }

    #[test]
    fn thumb_has_minimum_height() {
        let geometry = geometry(10_000, 2, 0);
        assert_eq!(geometry.thumb.height, MIN_THUMB_HEIGHT);
    }

    #[test]
    fn pointer_mapping_clamps_to_history() {
        let geometry = geometry(100, 20, 0);
        let grab = geometry.track_grab_offset();

        assert_eq!(geometry.target_offset(0, grab), 100);
        assert_eq!(geometry.target_offset(u32::MAX as usize, grab), 0);
    }

    #[test]
    fn pointer_mapping_round_trips() {
        let start = geometry(100, 20, 0);
        let grab = start.grab_offset((start.thumb.y + 5.) as usize);

        for offset in [0, 25, 50, 75, 100] {
            let current = geometry(100, 20, offset);
            let y = (current.thumb.y + grab) as usize;
            let target = current.target_offset(y, grab);
            assert!(target.abs_diff(offset) <= 1, "{offset} != {target}");
        }
    }

    #[test]
    fn pointer_does_not_jump_without_thumb_travel() {
        let size = SizeInfo::new(20., 20., 10., 20., 0., 0., false);
        let geometry = ScrollbarGeometry::new(&size, 100, 1, 50, 1.).unwrap();

        assert_eq!(geometry.target_offset(0, geometry.track_grab_offset()), 50);
        assert_eq!(geometry.target_offset(u32::MAX as usize, 0.), 50);
    }

    #[test]
    fn hit_area_is_wider_than_visual_bar() {
        let geometry = geometry(100, 20, 0);
        let y = (geometry.track.y + 1.) as usize;
        let x = (geometry.track.x - 1.).max(0.) as usize;

        assert!(!geometry.thumb_contains(x, y));
        assert!(geometry.contains(x, y));
        assert!(!geometry.contains(0, 0));
    }

    #[test]
    fn hidpi_scales_dimensions() {
        let normal = geometry(100, 20, 0);
        let scaled = ScrollbarGeometry::new(&size_info(), 100, 20, 0, 2.).unwrap();
        let normal_min = geometry(10_000, 2, 0);
        let scaled_min = ScrollbarGeometry::new(&size_info(), 10_000, 2, 0, 2.).unwrap();

        assert!(scaled.track.width > normal.track.width);
        assert!(scaled_min.thumb.height > normal_min.thumb.height);
    }

    #[test]
    fn line_scrolling_requires_vertical_only_input() {
        assert_eq!(vertical_line_delta(0., 1.), Some(1.));
        assert_eq!(vertical_line_delta(1., 0.), None);
        assert_eq!(vertical_line_delta(1., 1.), None);
        assert_eq!(vertical_line_delta(0., 0.), None);
    }

    #[test]
    fn vertical_pixel_scrolling_ignores_horizontal_gestures() {
        assert_eq!(vertical_pixel_delta(0., 10.), Some(10.));
        assert_eq!(vertical_pixel_delta(5., 10.), Some(10.));
        assert_eq!(vertical_pixel_delta(10., 0.), None);
        assert_eq!(vertical_pixel_delta(10., 1.), None);
        assert_eq!(vertical_pixel_delta(0., 0.), None);
    }

    #[test]
    fn accumulate_lines_preserves_fraction() {
        let mut accumulated = 0.;
        assert_eq!(accumulate_lines(&mut accumulated, 25., 20.), 1);
        assert_eq!(accumulated, 5.);
        assert_eq!(accumulate_lines(&mut accumulated, 15., 20.), 1);
        assert_eq!(accumulated, 0.);
        assert_eq!(accumulate_lines(&mut accumulated, -25., 20.), -1);
        assert_eq!(accumulated, -5.);
    }
}
