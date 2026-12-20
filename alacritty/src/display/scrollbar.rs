//! Geometry, animation and input math for the scrollback scrollbar.

use std::time::{Duration, Instant};

use crate::display::SizeInfo;

/// How much faster scrolling with the pointer over the scrollbar is.
pub const WHEEL_MULTIPLIER: f64 = 3.;

/// Scrollbar width, margin, hit area extension and minimum thumb height in logical pixels.
const WIDTH: f32 = 5.;
const HOVER_EXTRA_WIDTH: f32 = 4.;
const MARGIN: f32 = 2.;
const HIT_PADDING: f32 = 5.;
const MIN_THUMB_HEIGHT: f32 = 28.;

/// Time the scrollbar stays fully visible after a scroll in seconds.
const ACTIVITY_HOLD: f32 = 0.3;

/// Fade and motion time constants in seconds.
const FADE_IN_TAU: f32 = 0.035;
const FADE_OUT_TAU: f32 = 0.07;
const EXPAND_TAU: f32 = 0.04;
const THUMB_TAU: f32 = 0.03;

/// Longest frame delta used for animation, in seconds.
const MAX_FRAME_TIME: f32 = 1. / 30.;

/// Interval between scrollbar animation frames.
pub const ANIMATION_FRAME_INTERVAL: Duration = Duration::from_millis(33);

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScrollbarRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl ScrollbarRect {
    /// Check whether a point is inside this rectangle.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        rect_contains(*self, x, y)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScrollbarDrag {
    /// Pointer position at the start of the drag.
    pub start_y: usize,
    /// Scrollbar offset at the start of the drag.
    pub start_offset: usize,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScrollbarVisual {
    pub track: Option<ScrollbarRect>,
    pub thumb: ScrollbarRect,
    pub track_alpha: f32,
    pub thumb_alpha: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScrollbarGeometry {
    track: ScrollbarRect,
    thumb: ScrollbarRect,
    hit: ScrollbarRect,
    history_size: usize,
    display_offset: usize,
    scale_factor: f32,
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
            scale_factor,
        })
    }

    /// Check whether the pointer is anywhere in the scrollbar's interaction area.
    #[inline]
    pub fn contains(&self, x: usize, y: usize) -> bool {
        rect_contains(self.hit, x as f32, y as f32)
    }

    /// Check whether the pointer is over the thumb, including its expanded hover area.
    #[inline]
    pub fn thumb_contains(&self, x: usize, y: usize) -> bool {
        let expanded = ScrollbarRect {
            x: self.thumb.x - HOVER_EXTRA_WIDTH * self.scale_factor,
            width: self.thumb.width + HOVER_EXTRA_WIDTH * self.scale_factor,
            ..self.thumb
        };
        rect_contains(expanded, x as f32, y as f32)
    }

    /// Offset to use when jumping from the track.
    #[inline]
    pub fn track_grab_offset(&self) -> f32 {
        self.thumb.height / 2.
    }

    /// Current display offset represented by this geometry.
    #[inline]
    pub fn display_offset(&self) -> usize {
        self.display_offset
    }

    /// Compute the drag state and whether the press starts with a track jump.
    pub fn drag_start(
        &self,
        rendered_thumb: Option<ScrollbarRect>,
        x: usize,
        y: usize,
    ) -> (ScrollbarDrag, bool) {
        let clicked_thumb = rendered_thumb.is_some_and(|thumb| thumb.contains(x as f32, y as f32))
            || (rendered_thumb.is_none() && self.thumb_contains(x, y));

        if clicked_thumb {
            (ScrollbarDrag { start_y: y, start_offset: self.display_offset() }, false)
        } else {
            let start_offset = self.target_offset(y, self.track_grab_offset());
            (ScrollbarDrag { start_y: y, start_offset }, true)
        }
    }

    /// Scroll offset reached by moving the pointer while dragging.
    #[inline]
    pub fn offset_for_drag(&self, y: usize, drag: ScrollbarDrag) -> usize {
        let travel = self.track.height - self.thumb.height;
        if travel <= 0. {
            return drag.start_offset.min(self.history_size);
        }

        let lines_per_pixel = self.history_size as f32 / travel;
        let delta = ((drag.start_y as f32 - y as f32) * lines_per_pixel).round() as i64;
        (drag.start_offset as i64 + delta).clamp(0, self.history_size as i64) as usize
    }

    /// Scrollbar position for a pointer with the given grab offset.
    #[inline]
    pub fn target_offset(&self, y: usize, grab_offset: f32) -> usize {
        self.offset_for_thumb_top(y as f32 - grab_offset)
    }

    /// Scrollbar position represented by the top of a thumb at the given coordinate.
    #[inline]
    pub fn offset_for_thumb_top(&self, thumb_top: f32) -> usize {
        let track = self.track;
        let travel = track.height - self.thumb.height;
        if travel <= 0. {
            return self.display_offset;
        }

        let thumb_top = thumb_top.clamp(track.y, track.y + travel);
        let fraction_from_top = (thumb_top - track.y) / travel;

        (self.history_size as f32 * (1. - fraction_from_top))
            .round()
            .clamp(0., self.history_size as f32) as usize
    }
}

/// Animated presentation state of the scrollbar.
#[derive(Debug)]
pub struct ScrollbarAnimation {
    interaction: bool,
    dragging: bool,
    opacity: f32,
    expansion: f32,
    thumb_y: Option<f32>,
    visible_until: Option<Instant>,
    last_update: Instant,
    thumb_animating: bool,
    has_geometry: bool,
}

impl Default for ScrollbarAnimation {
    fn default() -> Self {
        Self::new(Instant::now())
    }
}

impl ScrollbarAnimation {
    pub fn new(now: Instant) -> Self {
        Self {
            interaction: false,
            dragging: false,
            opacity: 0.,
            expansion: 0.,
            thumb_y: None,
            visible_until: None,
            last_update: now,
            thumb_animating: false,
            has_geometry: false,
        }
    }

    /// Update whether the pointer is hovering the scrollbar or dragging its thumb.
    pub fn set_interaction(&mut self, interaction: bool, now: Instant) -> bool {
        let changed = self.interaction != interaction;
        if changed {
            self.interaction = interaction;
            self.last_update = now;
        }
        changed
    }

    /// Update whether the thumb is currently being dragged.
    pub fn set_dragging(&mut self, dragging: bool) {
        self.dragging = dragging;
    }

    /// Keep the scrollbar visible after a scroll.
    pub fn note_activity(&mut self, now: Instant) {
        let idle = now.saturating_duration_since(self.last_update)
            > Duration::from_secs_f32(MAX_FRAME_TIME);
        if idle {
            self.last_update = now;
        }
        self.visible_until = Some(now + Duration::from_secs_f32(ACTIVITY_HOLD));
    }

    /// Check whether another frame is needed to finish an animation.
    pub fn is_animating(&self, now: Instant) -> bool {
        if !self.has_geometry {
            return false;
        }

        let target_opacity = if self.is_visible(now) { 1. } else { 0. };
        let target_expansion = if self.interaction { 1. } else { 0. };

        (self.opacity - target_opacity).abs() > 0.001
            || (self.expansion - target_expansion).abs() > 0.001
            || (!self.dragging && self.thumb_animating)
    }

    /// Deadline at which a visible scrollbar needs a redraw to start fading out.
    pub fn fade_deadline(&self, now: Instant) -> Option<Instant> {
        if self.interaction || self.opacity <= 0.001 {
            return None;
        }
        self.visible_until.filter(|deadline| *deadline > now)
    }

    /// Current animated thumb bounds, if the thumb is visible.
    pub fn rendered_thumb(&self, geometry: &ScrollbarGeometry) -> Option<ScrollbarRect> {
        if self.opacity <= 0.001 {
            return None;
        }

        let rendered_y = self.thumb_y.unwrap_or(geometry.thumb.y);
        Some(thumb_rect(geometry, self.expansion, rendered_y))
    }

    /// Advance the animation and return the current visual state.
    pub fn update(
        &mut self,
        now: Instant,
        geometry: Option<&ScrollbarGeometry>,
    ) -> Option<ScrollbarVisual> {
        let Some(geometry) = geometry else {
            self.reset(now);
            return None;
        };
        self.has_geometry = true;

        if self.visible_until.is_some_and(|deadline| now >= deadline) {
            self.visible_until = None;
            self.last_update = now;
        }

        let elapsed = now.saturating_duration_since(self.last_update).as_secs_f32();
        let dt = elapsed.min(MAX_FRAME_TIME);
        self.last_update = now;

        let target_opacity = if self.is_visible(now) { 1. } else { 0. };
        let opacity_tau = if target_opacity > self.opacity { FADE_IN_TAU } else { FADE_OUT_TAU };
        self.opacity = approach(self.opacity, target_opacity, dt, opacity_tau);
        if (self.opacity - target_opacity).abs() < 0.002 {
            self.opacity = target_opacity;
        }

        let target_expansion = if self.interaction { 1. } else { 0. };
        self.expansion = approach(self.expansion, target_expansion, dt, EXPAND_TAU);
        if (self.expansion - target_expansion).abs() < 0.002 {
            self.expansion = target_expansion;
        }

        let target_y = geometry.thumb.y;
        let current_y = self.thumb_y.unwrap_or(target_y);
        let rendered_y = if self.dragging {
            target_y
        } else {
            let next_y = approach(current_y, target_y, dt, THUMB_TAU);
            if (next_y - target_y).abs() < 0.05 { target_y } else { next_y }
        };
        self.thumb_y = Some(rendered_y);
        self.thumb_animating = !self.dragging && (rendered_y - target_y).abs() > 0.05;

        if self.opacity <= 0.001 {
            if target_opacity == 0. {
                self.opacity = 0.;
                self.expansion = 0.;
                self.thumb_y = Some(target_y);
                self.thumb_animating = false;
            }
            return None;
        }

        let thumb = thumb_rect(geometry, self.expansion, rendered_y);
        let thumb_alpha = self.opacity * (0.55 + 0.25 * self.expansion);

        let track_alpha = self.opacity * self.expansion * 0.14;
        let track = if track_alpha > 0.005 {
            let rail_width =
                (geometry.track.width * (0.6 + 0.15 * self.expansion)).min(thumb.width);
            Some(ScrollbarRect {
                x: thumb.x + (thumb.width - rail_width) / 2.,
                y: geometry.track.y,
                width: rail_width,
                height: geometry.track.height,
            })
        } else {
            None
        };

        Some(ScrollbarVisual { track, thumb, track_alpha, thumb_alpha })
    }

    fn is_visible(&self, now: Instant) -> bool {
        self.interaction || self.visible_until.is_some_and(|deadline| now < deadline)
    }

    fn reset(&mut self, now: Instant) {
        self.interaction = false;
        self.dragging = false;
        self.opacity = 0.;
        self.expansion = 0.;
        self.thumb_y = None;
        self.visible_until = None;
        self.last_update = now;
        self.thumb_animating = false;
        self.has_geometry = false;
    }
}

/// Calculate the animated thumb bounds for the current expansion and position.
fn thumb_rect(geometry: &ScrollbarGeometry, expansion: f32, rendered_y: f32) -> ScrollbarRect {
    let extra_width = HOVER_EXTRA_WIDTH * geometry.scale_factor * expansion;
    let width = geometry.thumb.width + extra_width;
    let right = geometry.track.x + geometry.track.width;
    ScrollbarRect { x: right - width, y: rendered_y, width, height: geometry.thumb.height }
}

/// Split a rectangle into horizontal slices approximating a pill shape.
pub fn pill_segments(rect: ScrollbarRect, out: &mut Vec<ScrollbarRect>) {
    let radius = rect.width.min(rect.height) / 2.;
    let max_steps = (rect.height / 2.).floor() as usize;
    let steps = (radius.ceil() as usize).min(max_steps);
    if steps == 0 {
        out.push(rect);
        return;
    }

    let center_x = rect.x + rect.width / 2.;
    for step in 0..steps {
        let dy = radius - (step as f32 + 0.5);
        let half_width = (radius * radius - dy * dy).max(0.).sqrt();
        let width = (half_width * 2.).max(1.).min(rect.width);
        let x = center_x - width / 2.;
        let height = 1.;

        out.push(ScrollbarRect { x, y: rect.y + step as f32, width, height });
        out.push(ScrollbarRect { x, y: rect.y + rect.height - 1. - step as f32, width, height });
    }

    let top = rect.y + steps as f32;
    let bottom = rect.y + rect.height - steps as f32;
    if bottom > top {
        out.push(ScrollbarRect { x: rect.x, y: top, width: rect.width, height: bottom - top });
    }
}

fn approach(current: f32, target: f32, dt: f32, tau: f32) -> f32 {
    if (target - current).abs() < f32::EPSILON {
        return target;
    }
    let factor = 1. - (-dt / tau).exp();
    current + (target - current) * factor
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
    use std::time::Duration;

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
        let grab = geometry(100, 20, 0).track_grab_offset();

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
        let geometry = geometry(100, 20, 100);
        let y = (geometry.thumb.y + 1.) as usize;
        let x = (geometry.track.x - HOVER_EXTRA_WIDTH - 1.) as usize;

        assert!(!geometry.thumb_contains(x, y));
        assert!(geometry.contains(x, y));
        assert!(!geometry.contains(0, 0));
    }

    #[test]
    fn thumb_hit_area_includes_hover_expansion() {
        let geometry = geometry(100, 20, 0);
        let y = (geometry.thumb.y + 2.) as usize;
        let x = (geometry.thumb.x - HOVER_EXTRA_WIDTH + 1.) as usize;

        assert!(geometry.thumb_contains(x, y));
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

    #[test]
    fn scrollbar_fades_in_and_out() {
        let now = Instant::now();
        let mut animation = ScrollbarAnimation::new(now);
        let geometry = geometry(100, 20, 0);

        assert!(animation.update(now, Some(&geometry)).is_none());

        animation.note_activity(now);
        assert!(animation.is_animating(now));
        assert!(animation.update(now, Some(&geometry)).is_none());
        let first = now + Duration::from_millis(16);
        let visible = animation.update(first, Some(&geometry)).unwrap();
        assert!(visible.thumb_alpha > 0.);

        let mut time = first;
        for _ in 0..120 {
            time += Duration::from_millis(16);
            let _ = animation.update(time, Some(&geometry));
        }
        assert!(!animation.is_animating(time));
        assert!(animation.update(time, Some(&geometry)).is_none());
    }

    #[test]
    fn visibility_hold_does_not_request_frames() {
        let now = Instant::now();
        let mut animation = ScrollbarAnimation::new(now);
        let geometry = geometry(100, 20, 0);

        animation.note_activity(now);
        let mut time = now;
        for _ in 0..15 {
            time += Duration::from_millis(16);
            let _ = animation.update(time, Some(&geometry));
        }

        assert_eq!(animation.opacity, 1.);
        assert!(!animation.is_animating(time));
        let deadline = animation.fade_deadline(time).unwrap();
        assert!(deadline > time);
        assert!(animation.is_animating(deadline + Duration::from_millis(1)));

        let expire = deadline + Duration::from_millis(1);
        let _ = animation.update(expire, Some(&geometry));
        assert_eq!(animation.opacity, 1.);
        let _ = animation.update(expire + Duration::from_millis(16), Some(&geometry));
        assert!(animation.opacity < 1.);
    }

    #[test]
    fn interaction_transition_measures_from_transition_time() {
        let now = Instant::now();
        let mut animation = ScrollbarAnimation::new(now);
        let geometry = geometry(100, 20, 0);

        animation.set_interaction(true, now);
        let mut time = now;
        for _ in 0..30 {
            time += Duration::from_millis(16);
            let _ = animation.update(time, Some(&geometry));
        }

        let leave = time;
        animation.set_interaction(false, leave);
        let _ = animation.update(leave + Duration::from_millis(16), Some(&geometry));
        assert!(animation.opacity > 0.75);
    }

    #[test]
    fn hover_expands_and_reveals_track() {
        let now = Instant::now();
        let mut animation = ScrollbarAnimation::new(now);
        let geometry = geometry(100, 20, 0);

        animation.set_interaction(true, now);
        let mut time = now;
        for _ in 0..30 {
            time += Duration::from_millis(16);
            let _ = animation.update(time, Some(&geometry));
        }

        let visual = animation.update(time, Some(&geometry)).unwrap();
        assert!(visual.track.is_some());
        assert!(visual.thumb.width > geometry.thumb.width);
    }

    #[test]
    fn dragging_snaps_thumb_while_scrolling_eases_it() {
        let now = Instant::now();
        let start = geometry(100, 20, 0);
        let target = geometry(100, 20, 100);

        let mut animation = ScrollbarAnimation::new(now);
        animation.set_interaction(true, now);
        let first = animation.update(now + Duration::from_millis(16), Some(&start)).unwrap();
        let eased = animation.update(now + Duration::from_millis(32), Some(&target)).unwrap();
        assert!(eased.thumb.y < first.thumb.y);
        assert!(eased.thumb.y > target.thumb.y);

        animation.set_dragging(true);
        let dragged = animation.update(now + Duration::from_millis(48), Some(&target)).unwrap();
        assert_eq!(dragged.thumb.y, target.thumb.y);
    }

    #[test]
    fn reset_clears_interaction_state() {
        let now = Instant::now();
        let mut animation = ScrollbarAnimation::new(now);
        let geometry = geometry(100, 20, 0);

        animation.set_interaction(true, now);
        animation.set_dragging(true);
        let _ = animation.update(now + Duration::from_millis(16), Some(&geometry));
        let _ = animation.update(now + Duration::from_millis(32), None);

        assert!(!animation.interaction);
        assert!(!animation.dragging);
        assert!(animation.update(now + Duration::from_millis(48), Some(&geometry)).is_none());
    }

    #[test]
    fn thumb_press_during_easing_does_not_jump() {
        let geometry = geometry(100, 20, 50);
        let eased = ScrollbarRect {
            x: geometry.thumb.x,
            y: geometry.thumb.y + 25.,
            width: geometry.thumb.width,
            height: geometry.thumb.height,
        };
        let x = (eased.x + 1.) as usize;
        let y = (eased.y + 1.) as usize;

        let (drag, jump) = geometry.drag_start(Some(eased), x, y);
        assert!(!jump);
        assert_eq!(drag.start_offset, geometry.display_offset());
        assert_eq!(drag.start_y, y);
    }

    #[test]
    fn track_press_starts_with_jump() {
        let geometry = geometry(100, 20, 50);
        let x = (geometry.track.x + 1.) as usize;
        let y = (geometry.track.y + 1.) as usize;

        let (drag, jump) = geometry.drag_start(Some(geometry.thumb), x, y);
        assert!(jump);
        assert_ne!(drag.start_offset, geometry.display_offset());
    }

    #[test]
    fn relative_drag_uses_pointer_delta() {
        let geometry = geometry(100, 20, 50);
        let drag = ScrollbarDrag { start_y: 100, start_offset: 50 };
        let target = geometry.offset_for_drag(50, drag);
        assert!(target > 50);
        assert_eq!(geometry.offset_for_drag(100, drag), 50);
        assert!(geometry.offset_for_drag(150, drag) < 50);
    }

    #[test]
    fn pill_segments_stay_within_bounds() {
        let rect = ScrollbarRect { x: 10., y: 20., width: 8., height: 40. };
        let mut segments = Vec::new();
        pill_segments(rect, &mut segments);

        assert!(segments.len() > 2);
        for segment in segments {
            assert!(segment.x >= rect.x);
            assert!(segment.y >= rect.y);
            assert!(segment.x + segment.width <= rect.x + rect.width);
            assert!(segment.y + segment.height <= rect.y + rect.height);
            assert!(segment.width > 0. && segment.height > 0.);
        }
    }
}
