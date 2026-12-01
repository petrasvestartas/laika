//! Multi-touch viewport gesture tracker (`1`-finger orbit, `2`-finger midpoint pan +
//! clamped `0.5..=2.0` pinch-zoom, single-tap pick, and double-tap `view.fit`).

use eframe::egui::{self, Event, Pos2, TouchPhase};
use laika_viewer_geometry::OrbitCamera;

/// Maximum touch movement (`pt` / CSS `px`) still recognized as a tap.
pub const TAP_SLOP_PT: f32 = 12.0;
const TAP_MAX_MS: f64 = 300.0;
const DOUBLE_TAP_MS: f64 = 320.0;
const DOUBLE_TAP_SLOP_PT: f32 = 40.0;
const PINCH_MAX_RATIO: f64 = 2.0;

/// High-level viewport action produced by a touch event stream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchAction {
    None,
    Moved,
    SingleTap(Pos2),
    DoubleTapFit(Pos2),
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    pos: Pos2,
    down: Pos2,
    t0_ms: f64,
}

/// Stateful multi-touch gesture recognizer matching `session_viewer/src/app/touch.rs`.
#[derive(Clone, Debug, Default)]
pub struct TouchState {
    fingers: Vec<Finger>,
    span: f64,
    mid: Pos2,
    multi_seen: bool,
    last_tap: Option<(f64, Pos2)>,
}

impl TouchState {
    pub fn has_fingers(&self) -> bool {
        !self.fingers.is_empty()
    }

    /// Process all `egui::Event::Touch` events in the current frame inside `vp_rect`.
    pub fn handle_ui_touches(
        &mut self,
        ui: &egui::Ui,
        vp_rect: egui::Rect,
        camera: &mut OrbitCamera,
    ) -> TouchAction {
        let (now_ms, events) = ui.input(|i| {
            let touches: Vec<(u64, TouchPhase, Pos2)> = i
                .events
                .iter()
                .filter_map(|ev| match ev {
                    Event::Touch { id, phase, pos, .. } => Some((id.0, *phase, *pos)),
                    _ => None,
                })
                .collect();
            (i.time * 1_000.0, touches)
        });
        let mut out = TouchAction::None;
        for (id, phase, pos) in events {
            if phase == TouchPhase::Start && !vp_rect.contains(pos) {
                continue;
            }
            let act = self.step(camera, id, phase, pos, vp_rect, now_ms);
            if !matches!(act, TouchAction::None) {
                out = act;
            }
        }
        out
    }

    /// Apply a single touch transition (`Start`, `Move`, `End`, `Cancel`) to `camera`.
    pub fn step(
        &mut self,
        camera: &mut OrbitCamera,
        id: u64,
        phase: TouchPhase,
        pos: Pos2,
        vp_rect: egui::Rect,
        now_ms: f64,
    ) -> TouchAction {
        match phase {
            TouchPhase::Start => {
                if self.fingers.is_empty() {
                    self.multi_seen = false;
                }
                self.fingers.retain(|f| f.id != id);
                self.fingers.push(Finger {
                    id,
                    pos,
                    down: pos,
                    t0_ms: now_ms,
                });
                self.multi_seen |= self.fingers.len() >= 2;
                self.span = 0.0;
                TouchAction::None
            }
            TouchPhase::Move => self.on_move(camera, id, pos, vp_rect),
            TouchPhase::End => self.on_end(id, pos, now_ms),
            TouchPhase::Cancel => {
                self.drop_finger(id);
                self.last_tap = None;
                TouchAction::None
            }
        }
    }

    fn on_move(
        &mut self,
        camera: &mut OrbitCamera,
        id: u64,
        pos: Pos2,
        vp: egui::Rect,
    ) -> TouchAction {
        let Some(idx) = self.fingers.iter().position(|f| f.id == id) else {
            return TouchAction::None;
        };
        let delta = pos - self.fingers[idx].pos;
        self.fingers[idx].pos = pos;
        let (vw, vh) = (
            f64::from(vp.width().max(1.0)),
            f64::from(vp.height().max(1.0)),
        );

        if self.fingers.len() == 1 {
            let _ = camera.orbit(-f64::from(delta.x) * 0.007, f64::from(delta.y) * 0.007);
            return TouchAction::Moved;
        }
        let (a, b) = (self.fingers[0].pos, self.fingers[1].pos);
        let span = f64::from(a.distance(b)).max(1.0);
        let mid = egui::pos2(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
        if self.span == 0.0 {
            (self.span, self.mid) = (span, mid);
            return TouchAction::None;
        }
        let _ = camera.pan_pixels(
            f64::from(mid.x - self.mid.x),
            f64::from(mid.y - self.mid.y),
            vw,
            vh,
        );
        let ratio = (span / self.span).clamp(1.0 / PINCH_MAX_RATIO, PINCH_MAX_RATIO);
        let ndc_x = (f64::from(mid.x - vp.left()) / vw) * 2.0 - 1.0;
        let ndc_y = 1.0 - (f64::from(mid.y - vp.top()) / vh) * 2.0;
        let _ = camera.zoom_at_ndc(1.0 / ratio, ndc_x, ndc_y, vw / vh);
        (self.span, self.mid) = (span, mid);
        TouchAction::Moved
    }

    fn on_end(&mut self, id: u64, pos: Pos2, now_ms: f64) -> TouchAction {
        let Some(f) = self.drop_finger(id) else {
            return TouchAction::None;
        };
        if !self.fingers.is_empty()
            || self.multi_seen
            || pos.distance(f.down) > TAP_SLOP_PT
            || now_ms - f.t0_ms > TAP_MAX_MS
        {
            self.last_tap = None;
            return TouchAction::None;
        }
        if let Some((t0, prev)) = self.last_tap.take()
            && now_ms - t0 < DOUBLE_TAP_MS
            && pos.distance(prev) < DOUBLE_TAP_SLOP_PT
        {
            return TouchAction::DoubleTapFit(pos);
        }
        self.last_tap = Some((now_ms, pos));
        TouchAction::SingleTap(pos)
    }

    fn drop_finger(&mut self, id: u64) -> Option<Finger> {
        let idx = self.fingers.iter().position(|f| f.id == id)?;
        self.span = 0.0;
        Some(self.fingers.remove(idx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_gestures_orbit_pinch_clamp_single_tap_and_double_tap_fit() {
        let (mut ts, mut cam) = (TouchState::default(), OrbitCamera::default());
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let yaw0 = cam.yaw_rad;
        let mut go =
            |c: &mut OrbitCamera, id, ph, x, y, t| ts.step(c, id, ph, egui::pos2(x, y), vp, t);

        go(&mut cam, 1, TouchPhase::Start, 200.0, 200.0, 0.0);
        assert_eq!(
            go(&mut cam, 1, TouchPhase::Move, 240.0, 210.0, 16.0),
            TouchAction::Moved
        );
        assert!(cam.yaw_rad != yaw0);
        assert_eq!(
            go(&mut cam, 1, TouchPhase::End, 240.0, 210.0, 32.0),
            TouchAction::None
        );

        let d0 = cam.distance_m;
        go(&mut cam, 1, TouchPhase::Start, 350.0, 300.0, 100.0);
        go(&mut cam, 2, TouchPhase::Start, 450.0, 300.0, 100.0);
        go(&mut cam, 1, TouchPhase::Move, 350.0, 300.0, 116.0);
        go(&mut cam, 2, TouchPhase::Move, 1350.0, 300.0, 132.0);
        assert!((cam.distance_m - d0 * 0.5).abs() < 1.0e-6);
        go(&mut cam, 1, TouchPhase::End, 350.0, 300.0, 140.0);
        go(&mut cam, 2, TouchPhase::End, 1350.0, 300.0, 140.0);

        go(&mut cam, 3, TouchPhase::Start, 400.0, 300.0, 500.0);
        assert_eq!(
            go(&mut cam, 3, TouchPhase::End, 402.0, 301.0, 560.0),
            TouchAction::SingleTap(egui::pos2(402.0, 301.0))
        );
        go(&mut cam, 4, TouchPhase::Start, 405.0, 302.0, 680.0);
        assert_eq!(
            go(&mut cam, 4, TouchPhase::End, 405.0, 302.0, 720.0),
            TouchAction::DoubleTapFit(egui::pos2(405.0, 302.0))
        );
    }
}
