//! Multi-touch viewport gesture tracker (`1`-finger Gumball drag/tap, `1`-finger orbit,
//! `2`-finger midpoint pan + clamped `0.5..=2.0` pinch-zoom, single-tap pick, and double-tap `view.fit`).

use eframe::egui::{self, Event, Pos2, TouchPhase};
use laika_viewer_geometry::{GizmoHandle, OrbitCamera};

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
    GizmoDown(Pos2, GizmoHandle),
    GizmoMove { down: Pos2, pos: Pos2 },
    GizmoTap(Pos2),
    GizmoEnd,
    GizmoCancel,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    pos: Pos2,
    down: Pos2,
    t0_ms: f64,
}

/// Stateful multi-touch gesture recognizer with 1-finger 3D Gumball capture + 2-finger pinch handoff.
#[derive(Clone, Debug, Default)]
pub struct TouchState {
    fingers: Vec<Finger>,
    span: f64,
    mid: Pos2,
    multi_seen: bool,
    gizmo_captured: bool,
    last_tap: Option<(f64, Pos2)>,
}

impl TouchState {
    pub fn has_fingers(&self) -> bool {
        !self.fingers.is_empty()
    }

    /// Process `egui::Event::Touch` events with UI-overlay filtering and 1-finger Gumball hit-testing.
    pub fn handle_ui_touches_gizmo(
        &mut self,
        ui: &egui::Ui,
        vp_rect: egui::Rect,
        camera: &mut OrbitCamera,
        over_ui: impl Fn(Pos2) -> bool,
        gizmo_hit: impl Fn(Pos2) -> Option<GizmoHandle>,
    ) -> (bool, Vec<TouchAction>) {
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
        let (mut saw_touch, mut acts) = (false, Vec::new());
        for (id, phase, pos) in events {
            if phase == TouchPhase::Start && !vp_rect.contains(pos) {
                continue;
            }
            if phase == TouchPhase::Start && over_ui(pos) {
                saw_touch = true;
                continue;
            }
            if phase != TouchPhase::Start && !self.fingers.iter().any(|f| f.id == id) {
                continue;
            }
            saw_touch = true;
            let act = self.step_gizmo(camera, id, phase, pos, vp_rect, now_ms, &gizmo_hit);
            if !matches!(act, TouchAction::None) {
                acts.push(act);
            }
        }
        (saw_touch, acts)
    }

    /// Apply a single touch transition (`Start`, `Move`, `End`, `Cancel`) without Gumball capture.
    pub fn step(
        &mut self,
        camera: &mut OrbitCamera,
        id: u64,
        phase: TouchPhase,
        pos: Pos2,
        vp_rect: egui::Rect,
        now_ms: f64,
    ) -> TouchAction {
        self.step_gizmo(camera, id, phase, pos, vp_rect, now_ms, |_| None)
    }

    /// Apply a single touch transition with 1-finger Gumball hit-test & 2-finger pinch cancellation.
    #[allow(clippy::too_many_arguments)]
    pub fn step_gizmo(
        &mut self,
        camera: &mut OrbitCamera,
        id: u64,
        phase: TouchPhase,
        pos: Pos2,
        vp_rect: egui::Rect,
        t0_ms: f64,
        gizmo_hit: impl FnOnce(Pos2) -> Option<GizmoHandle>,
    ) -> TouchAction {
        match phase {
            TouchPhase::Start => {
                let first = self.fingers.is_empty();
                if first {
                    (self.multi_seen, self.gizmo_captured) = (false, false);
                }
                self.fingers.retain(|f| f.id != id);
                let down = pos;
                self.fingers.push(Finger {
                    id,
                    pos,
                    down,
                    t0_ms,
                });
                self.multi_seen |= self.fingers.len() >= 2;
                self.span = 0.0;
                if first && let Some(h) = gizmo_hit(pos) {
                    self.gizmo_captured = true;
                    return TouchAction::GizmoDown(pos, h);
                }
                if self.fingers.len() >= 2 && std::mem::replace(&mut self.gizmo_captured, false) {
                    return TouchAction::GizmoCancel;
                }
                TouchAction::None
            }
            TouchPhase::Move => self.on_move(camera, id, pos, vp_rect),
            TouchPhase::End => self.on_end(id, pos, t0_ms),
            TouchPhase::Cancel => {
                (self.last_tap, _) = (None, self.drop_finger(id));
                if self.fingers.is_empty() && std::mem::replace(&mut self.gizmo_captured, false) {
                    TouchAction::GizmoCancel
                } else {
                    TouchAction::None
                }
            }
        }
    }

    fn on_move(
        &mut self,
        cam: &mut OrbitCamera,
        id: u64,
        pos: Pos2,
        vp: egui::Rect,
    ) -> TouchAction {
        let Some(idx) = self.fingers.iter().position(|f| f.id == id) else {
            return TouchAction::None;
        };
        let (delta, down) = (pos - self.fingers[idx].pos, self.fingers[idx].down);
        self.fingers[idx].pos = pos;
        if self.fingers.len() == 1 && self.gizmo_captured {
            return TouchAction::GizmoMove { down, pos };
        }
        let (vw, vh) = (
            f64::from(vp.width().max(1.0)),
            f64::from(vp.height().max(1.0)),
        );
        if self.fingers.len() == 1 {
            let _ = cam.orbit(-f64::from(delta.x) * 0.007, f64::from(delta.y) * 0.007);
            return TouchAction::Moved;
        }
        let (a, b) = (self.fingers[0].pos, self.fingers[1].pos);
        let span = f64::from(a.distance(b)).max(1.0);
        let mid = egui::pos2(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
        if self.span == 0.0 {
            (self.span, self.mid) = (span, mid);
            return TouchAction::None;
        }
        let (dx, dy) = (f64::from(mid.x - self.mid.x), f64::from(mid.y - self.mid.y));
        let _ = cam.pan_pixels(dx, dy, vw, vh);
        let ratio = (span / self.span).clamp(1.0 / PINCH_MAX_RATIO, PINCH_MAX_RATIO);
        let nx = (f64::from(mid.x - vp.left()) / vw) * 2.0 - 1.0;
        let ny = 1.0 - (f64::from(mid.y - vp.top()) / vh) * 2.0;
        let _ = cam.zoom_at_ndc(1.0 / ratio, nx, ny, vw / vh);
        (self.span, self.mid) = (span, mid);
        TouchAction::Moved
    }

    fn on_end(&mut self, id: u64, pos: Pos2, now_ms: f64) -> TouchAction {
        let Some(f) = self.drop_finger(id) else {
            return TouchAction::None;
        };
        let is_tap = !self.multi_seen
            && pos.distance(f.down) <= TAP_SLOP_PT
            && now_ms - f.t0_ms <= TAP_MAX_MS;
        if self.fingers.is_empty() && std::mem::replace(&mut self.gizmo_captured, false) {
            self.last_tap = None;
            return if is_tap {
                TouchAction::GizmoTap(pos)
            } else {
                TouchAction::GizmoEnd
            };
        }
        if !self.fingers.is_empty() || !is_tap {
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
        let (yaw0, st, mv, en) = (
            cam.yaw_rad,
            TouchPhase::Start,
            TouchPhase::Move,
            TouchPhase::End,
        );
        let p = egui::pos2;

        ts.step(&mut cam, 1, st, p(200.0, 200.0), vp, 0.0);
        assert_eq!(
            ts.step(&mut cam, 1, mv, p(240.0, 210.0), vp, 16.0),
            TouchAction::Moved
        );
        assert!(cam.yaw_rad != yaw0);
        assert_eq!(
            ts.step(&mut cam, 1, en, p(240.0, 210.0), vp, 32.0),
            TouchAction::None
        );

        let d0 = cam.distance_m;
        ts.step(&mut cam, 1, st, p(350.0, 300.0), vp, 100.0);
        ts.step(&mut cam, 2, st, p(450.0, 300.0), vp, 100.0);
        ts.step(&mut cam, 1, mv, p(350.0, 300.0), vp, 116.0);
        ts.step(&mut cam, 2, mv, p(1350.0, 300.0), vp, 132.0);
        assert!((cam.distance_m - d0 * 0.5).abs() < 1.0e-6);
        ts.step(&mut cam, 1, en, p(350.0, 300.0), vp, 140.0);
        ts.step(&mut cam, 2, en, p(1350.0, 300.0), vp, 140.0);

        ts.step(&mut cam, 3, st, p(400.0, 300.0), vp, 500.0);
        assert_eq!(
            ts.step(&mut cam, 3, en, p(402.0, 301.0), vp, 560.0),
            TouchAction::SingleTap(p(402.0, 301.0))
        );
        ts.step(&mut cam, 4, st, p(405.0, 302.0), vp, 680.0);
        assert_eq!(
            ts.step(&mut cam, 4, en, p(405.0, 302.0), vp, 720.0),
            TouchAction::DoubleTapFit(p(405.0, 302.0))
        );
    }
}
