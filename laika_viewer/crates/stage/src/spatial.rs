//! Synchronize Stage 3D `objects3` (`Point`, `Line`, `Arrow`, dashed segments, `Polyline`)
//! and orthographic `Cam`/`Lens` with a dedicated `laika_viewer_doc::Document` (`Scene3`).

use crate::flat::ARROWHEAD_LENGTH;
use crate::geometry::{Spatial, SpatialKind};
use crate::paint::Frame;
use crate::run::Stage;
use crate::spatial_geom::{dist3, lerp3, over, push_dashed_segment, trim_polyline};
use crate::tex::Rgba;
use crate::view::Lens;
use egui::Rect;
use laika_rs::{Color, Line, Point, Polyline};
use laika_viewer_doc::Document;
use laika_viewer_model::{MM_PER_METRE, Rgba8};

const MAX_PITCH_RAD: f64 = 1.560_324_3;

/// Stateful bridge syncing `Stage::objects3` and `Cam` onto a dedicated 3D `Document`.
#[derive(Default)]
pub struct Scene3 {
    pub doc: Document,
    epoch: u64,
    serial: u64,
    last_rect: [u32; 4],
    last_objects: Vec<Spatial>,
    last_bg: Rgba,
    last_zoom_bucket: i64,
    last_scale_bits: u32,
}

impl Scene3 {
    pub fn new() -> Self {
        let mut s = Self::default();
        s.doc.display.show_grid = false;
        s.doc.display.shadows = false;
        s.doc.display.ground_shadow = false;
        s.doc.display.lighting = false;
        s.doc.camera.orthographic = true;
        s
    }

    /// Update `doc.camera` from `Stage` when animating/stepped and return the live `Lens`.
    pub fn sync_camera(&mut self, stage: &Stage, whole: &Frame, screen: Rect, now: f64) -> Lens {
        let scene_side = whole.side(0.0);
        let rect_3d = whole.rect_3d(screen, stage.split);
        let rect_key = [
            rect_3d.min.x.to_bits(),
            rect_3d.min.y.to_bits(),
            rect_3d.width().to_bits(),
            rect_3d.height().to_bits(),
        ];
        let (cam, busy) = stage.camera(now);
        let bg = stage.palette("bg");
        self.doc.display.show_grid = false;
        self.doc.display.shadows = false;
        self.doc.display.ground_shadow = false;
        self.doc.display.lighting = false;
        self.doc.theme.viewport_bg = Rgba8::rgb(
            (bg[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (bg[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (bg[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        );

        if busy
            || stage.cam_serial != self.serial
            || stage.epoch != self.epoch
            || rect_key != self.last_rect
        {
            self.serial = stage.cam_serial;
            self.last_rect = rect_key;
            self.doc.camera.orthographic = true;
            self.doc.camera.yaw_rad = (cam.yaw + stage.user[0]).to_radians();
            self.doc.camera.pitch_rad = (cam.pitch + stage.user[1])
                .to_radians()
                .clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD);
            let vh = f64::from(rect_3d.height().max(1.0));
            let zoom_pts = (cam.zoom * stage.user[2].max(0.05) * f64::from(scene_side.k)).max(1e-3);
            let tan_half = (0.5 * self.doc.camera.fov_y_rad).tan().max(1e-4);
            self.doc.camera.distance_m = (vh / (2.0 * zoom_pts * tan_half)).clamp(0.05, 1.0e5);

            let want = scene_side.pt(stage.origin());
            let vp_c = rect_3d.center();
            let dx_m = f64::from(want.x - vp_c.x) / zoom_pts;
            let dy_m = f64::from(want.y - vp_c.y) / zoom_pts;
            let (right, up, _) = self.doc.camera.basis();
            for k in 0..3 {
                self.doc.camera.target_m[k] = cam.center[k] - dx_m * right[k] + dy_m * up[k];
            }
        }

        let (right, up, _) = self.doc.camera.basis();
        let half_m = (self.doc.camera.ortho_half_height_mm() / MM_PER_METRE).max(1e-6);
        let vh = f64::from(rect_3d.height().max(1.0));
        let k = f64::from(scene_side.k.max(1e-4));
        let s_slide = (vh / (2.0 * half_m)) / k;
        let vp_c = rect_3d.center();
        let centre = [
            (f64::from(vp_c.x) - f64::from(scene_side.ox)) / k,
            (f64::from(vp_c.y) - f64::from(scene_side.oy)) / k,
        ];
        let a = [
            [right[0] * s_slide, right[1] * s_slide, right[2] * s_slide],
            [-up[0] * s_slide, -up[1] * s_slide, -up[2] * s_slide],
        ];
        let t = self.doc.camera.target_m;
        Lens {
            a,
            b: [
                centre[0] - (a[0][0] * t[0] + a[0][1] * t[1] + a[0][2] * t[2]),
                centre[1] - (a[1][0] * t[0] + a[1][1] * t[1] + a[1][2] * t[2]),
            ],
        }
    }

    /// Rebuild `doc` entities whenever `stage.objects3`, theme `bg`, or dash zoom changes.
    pub fn sync_objects(&mut self, stage: &Stage, whole: &Frame) {
        let scene_side = whole.side(0.0);
        let view = stage.view(stage.now);
        let half_m = (self.doc.camera.ortho_half_height_mm() / MM_PER_METRE).max(1e-4);
        let zoom_slide = (450.0 / half_m).clamp(1.0, 10_000.0);
        let zoom_bucket = (zoom_slide * 4.0).round() as i64;
        let scale_px = scene_side.k * scene_side.ppp;
        let bg = stage.palette("bg");

        if stage.epoch == self.epoch
            && self.last_objects == stage.objects3
            && self.last_bg == bg
            && self.last_zoom_bucket == zoom_bucket
            && self.last_scale_bits == scale_px.to_bits()
        {
            return;
        }
        self.epoch = stage.epoch;
        self.last_objects.clone_from(&stage.objects3);
        self.last_bg = bg;
        self.last_zoom_bucket = zoom_bucket;
        self.last_scale_bits = scale_px.to_bits();

        self.doc.clear_transient();
        let px_m = 1.0 / zoom_slide;
        let (dash_m, gap_m) = (7.0 * px_m, 5.0 * px_m);

        let mut discs: Vec<([f32; 2], f32)> = Vec::new();
        for sp in &stage.objects3 {
            if sp.kind == SpatialKind::Point
                && sp.color[3] > 0.02
                && sp.reveal > 0.001
                && let Some(&p0) = sp.pts.first()
            {
                let sw = (sp.width * 0.85).clamp(1.6, 2.8);
                discs.push((
                    view.project(p0),
                    5.4 * sp.size * sp.reveal.sqrt() + 0.5 * sw,
                ));
            }
        }

        for sp in &stage.objects3 {
            if sp.color[3] <= 0.02 || sp.reveal <= 0.001 {
                continue;
            }
            let col = over(sp.color, bg);
            let width_px = f64::from((sp.width * scale_px * 0.82).clamp(1.4, 9.5));
            match sp.kind {
                SpatialKind::Point => {
                    if let Some(&p) = sp.pts.first() {
                        let mut pt = Point::new(
                            p[0] * MM_PER_METRE,
                            p[1] * MM_PER_METRE,
                            p[2] * MM_PER_METRE,
                        );
                        pt.width = f64::from((2.0_f32 * scale_px).clamp(2.5, 4.0));
                        pt.pointcolor = Color::new(bg[0], bg[1], bg[2], 1.0);
                        self.doc.add_point(pt, &sp.id);
                    }
                }
                SpatialKind::Line | SpatialKind::Arrow => {
                    let [a_raw, b_full, ..] = sp.pts.as_slice() else {
                        continue;
                    };
                    let mut a = *a_raw;
                    let mut b = lerp3(a, *b_full, f64::from(sp.reveal));
                    if sp.kind == SpatialKind::Arrow {
                        let (sa, sb) = (view.project(a), view.project(b));
                        let full_2d = (sb[0] - sa[0]).hypot(sb[1] - sa[1]);
                        if full_2d > 0.5 {
                            let (mut t0, mut t1) = (0.0_f32, 0.0_f32);
                            for &(c, r) in &discs {
                                if (sa[0] - c[0]).hypot(sa[1] - c[1]) <= r.max(2.0) {
                                    t0 = t0.max(r);
                                }
                                if (sb[0] - c[0]).hypot(sb[1] - c[1]) <= r.max(2.0) {
                                    t1 = t1.max(r);
                                }
                            }
                            let rem = (full_2d - t0 - t1).max(0.0);
                            if rem <= 2.0 {
                                continue;
                            }
                            let head = ARROWHEAD_LENGTH.min(rem * 0.45);
                            let s0 = f64::from(t0 / full_2d);
                            let s1 = f64::from((full_2d - t1 - head * 0.88) / full_2d);
                            if s1 <= s0 {
                                continue;
                            }
                            (a, b) = (lerp3(a, b, s0), lerp3(a, b, s1));
                        }
                    }
                    if dist3(a, b) <= 1e-9 {
                        continue;
                    }
                    if sp.dash {
                        push_dashed_segment(&mut self.doc, a, b, dash_m, gap_m, width_px, &col);
                    } else {
                        let mut ln = Line::new(
                            a[0] * MM_PER_METRE,
                            a[1] * MM_PER_METRE,
                            a[2] * MM_PER_METRE,
                            b[0] * MM_PER_METRE,
                            b[1] * MM_PER_METRE,
                            b[2] * MM_PER_METRE,
                        );
                        ln.width = width_px;
                        ln.linecolor = col;
                        self.doc.add_line(ln, &sp.id);
                    }
                }
                SpatialKind::Polyline => {
                    let trimmed = trim_polyline(&sp.pts, f64::from(sp.reveal));
                    if trimmed.len() < 2 {
                        continue;
                    }
                    if sp.dash {
                        for seg in trimmed.windows(2) {
                            push_dashed_segment(
                                &mut self.doc,
                                seg[0],
                                seg[1],
                                dash_m,
                                gap_m,
                                width_px,
                                &col,
                            );
                        }
                    } else {
                        let mut poly = Polyline::from_coords(
                            trimmed
                                .iter()
                                .flat_map(|p| {
                                    [
                                        p[0] * MM_PER_METRE,
                                        p[1] * MM_PER_METRE,
                                        p[2] * MM_PER_METRE,
                                    ]
                                })
                                .collect(),
                        );
                        poly.width = width_px;
                        poly.linecolor = col;
                        let _ = self.doc.add_polyline(poly, &sp.id);
                    }
                }
            }
        }
        self.doc.bump_revision();
    }
}
