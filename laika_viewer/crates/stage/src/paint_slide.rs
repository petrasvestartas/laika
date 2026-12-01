//! Full-slide painter: 2D paper column, subtle divider, 3D open-circle nodes & elongated
//! arrowheads + haloed TeX labels clipped to the 3D side, headers, `say` prose, and progress bar.

use crate::flat::{ARROWHEAD_ASPECT, ARROWHEAD_LENGTH, circle};
use crate::geometry::SpatialKind;
use crate::paint_atlas::Atlas;
use crate::paint_frame::{Frame, c32};
use crate::paint_logos::logos;
use crate::paint_prims::{Out, draw, prim};
use crate::run_types::{DPrim, Draw, H, Stage, W};
use crate::tex::Rgba;
use crate::tween::{smooth, with_alpha};
use egui::{Pos2, Rect, Shape as EShape, Stroke};

const SAY: f32 = 40.0;
const TEXT: f32 = 23.0;

fn text(
    stage: &mut Stage,
    out: &mut Out,
    atlas: &mut Atlas,
    f: &Frame,
    spec: (&str, bool, [f32; 2], f32, f32, Rgba),
) {
    let (src, bold, at, size, width, color) = spec;
    if src.is_empty() || color[3] <= 0.0 {
        return;
    }
    let e = stage.chrome(src, bold, width / size);
    for p in &e.prims {
        let c = p
            .color
            .map_or(color, |c| [c[0], c[1], c[2], c[3] * color[3]]);
        let d = DPrim {
            shape: p.shape.resized(size),
            x: at[0] + p.x * size,
            y: at[1] + e.h * size + p.y * size,
            color: c,
        };
        prim(out, atlas, f, &d, true);
    }
}

fn paint_spatial_markers(stage: &Stage, left: &mut Out, atlas: &mut Atlas, f: &Frame, bg: Rgba) {
    let view = stage.view(stage.now);
    for sp in &stage.objects3 {
        if sp.kind != SpatialKind::Arrow || sp.color[3] <= 0.02 || sp.reveal <= 0.001 {
            continue;
        }
        let [p0, p1, ..] = sp.pts.as_slice() else {
            continue;
        };
        let tip3 = core::array::from_fn(|i| p0[i] + (p1[i] - p0[i]) * f64::from(sp.reveal));
        let (a, b) = (view.project(*p0), view.project(tip3));
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = d[0].hypot(d[1]);
        if len < 0.5 {
            continue;
        }
        let u = [d[0] / len, d[1] / len];
        let head = ARROWHEAD_LENGTH.min(len * 0.45);
        let base = [b[0] - head * u[0], b[1] - head * u[1]];
        let half = head * ARROWHEAD_ASPECT / 2.0;
        let n = [-u[1] * half, u[0] * half];
        let tip_draw = Draw::Path {
            pts: vec![
                b,
                [base[0] + n[0], base[1] + n[1]],
                [base[0] - n[0], base[1] - n[1]],
            ],
            closed: true,
            width: 0.0,
            color: sp.color,
            dash: false,
            fill: Some(sp.color),
        };
        draw(left, atlas, f, &tip_draw, bg, false);
    }
    for sp in &stage.objects3 {
        if sp.kind != SpatialKind::Point || sp.color[3] <= 0.02 || sp.reveal <= 0.001 {
            continue;
        }
        let Some(&p0) = sp.pts.first() else { continue };
        let radius = 5.4 * sp.size * sp.reveal.sqrt();
        let node_draw = Draw::Path {
            pts: circle(view.project(p0), radius),
            closed: true,
            width: (sp.width * 0.85).clamp(1.6, 2.8),
            color: sp.color,
            dash: false,
            fill: Some(with_alpha(bg, sp.color[3])),
        };
        draw(left, atlas, f, &node_draw, bg, false);
    }
}

/// Paint the complete Stage slide without 2D spatial node/arrow markers.
pub fn paint(
    stage: &mut Stage,
    atlas: &mut Atlas,
    painter: &egui::Painter,
    whole: &Frame,
    screen: Rect,
) {
    paint_with_options(stage, atlas, painter, whole, screen, false);
}

/// Paint the Stage slide, optionally rendering crisp open-circle 3D nodes and elongated arrowheads.
pub fn paint_with_options(
    stage: &mut Stage,
    atlas: &mut Atlas,
    painter: &egui::Painter,
    whole: &Frame,
    screen: Rect,
    with_3d_markers: bool,
) {
    let bg = stage.palette("bg");
    let (scene_side, f) = (&whole.side(0.0), &whole.side(W));
    let ground = whole.rect_2d(screen, stage.split);
    painter.add(EShape::rect_filled(ground, 0.0, c32(bg)));

    let snap = !stage.animating();
    let draws = stage.frame(stage.now);
    let mut out = Out {
        painter,
        mesh: None,
    };
    let faint = stage.palette("faint");
    let div_stroke = Stroke::new(1.0_f32, c32([faint[0], faint[1], faint[2], 0.5]));
    if !whole.is_stacked() {
        let x = stage.split * W;
        out.add(EShape::line_segment(
            [f.pt([x, 96.0]), f.pt([x, H - 56.0])],
            div_stroke,
        ));
    } else {
        let y = ground.min.y;
        out.add(EShape::line_segment(
            [
                Pos2::new(screen.min.x + 24.0, y),
                Pos2::new(screen.max.x - 24.0, y),
            ],
            div_stroke,
        ));
    }

    let clip = whole.rect_3d(screen, stage.split).intersect(screen);
    let spatial = painter.with_clip_rect(clip);
    let mut left = Out {
        painter: &spatial,
        mesh: None,
    };
    if with_3d_markers {
        paint_spatial_markers(stage, &mut left, atlas, scene_side, bg);
    }
    let (spatial_draws, panel_draws) = draws.split_at(stage.spatial.min(draws.len()));
    for d in spatial_draws {
        draw(&mut left, atlas, scene_side, d, bg, snap);
    }
    left.flush();
    for d in panel_draws {
        draw(&mut out, atlas, f, d, bg, snap);
    }

    let (ink, accent, now) = (stage.palette("ink"), stage.palette("accent"), stage.now);
    let ch_title = stage
        .chapters
        .get(stage.chapter)
        .map_or("", |c| c.title.as_str());
    let head = if !stage.title.0.is_empty() {
        stage.title.0.clone()
    } else {
        ch_title.to_owned()
    };
    text(
        stage,
        &mut out,
        atlas,
        scene_side,
        (
            &head,
            true,
            [40.0, SAY],
            TEXT,
            stage.split * W - 80.0,
            accent,
        ),
    );

    let (x0, pw) = (stage.split * W + 33.6, W - 56.0 - (stage.split * W + 33.6));
    let fs = (((now - stage.say.2) / 650.0).clamp(0.0, 1.0)) as f32;
    let in_a = smooth(f64::from((fs - 0.4) / 0.6)) as f32;
    let (say, old_say) = (stage.say.0.clone(), stage.say.1.clone());
    if fs < 1.0 {
        let out_a = 1.0 - smooth(f64::from(fs / 0.4)) as f32;
        text(
            stage,
            &mut out,
            atlas,
            f,
            (
                &old_say,
                false,
                [x0, SAY],
                TEXT,
                pw,
                [ink[0], ink[1], ink[2], out_a],
            ),
        );
    }
    let rise = (1.0 - in_a) * 6.0;
    text(
        stage,
        &mut out,
        atlas,
        f,
        (
            &say,
            false,
            [x0, SAY + rise],
            TEXT,
            pw,
            [ink[0], ink[1], ink[2], in_a],
        ),
    );

    let (done, steps) = stage.progress();
    let strip = (4.0 * f.k).max(2.0);
    let bottom = screen.bottom();
    let reached = screen.left() + screen.width() * done as f32 / steps as f32;
    let track = Rect::from_min_max(Pos2::new(screen.left(), bottom - strip), screen.max);
    out.add(EShape::rect_filled(
        track,
        0.0,
        c32([faint[0], faint[1], faint[2], 0.6]),
    ));
    out.add(EShape::rect_filled(
        Rect::from_min_max(track.min, Pos2::new(reached, bottom)),
        0.0,
        c32(accent),
    ));
    logos(&mut out, atlas, f, ink);
    if !stage.errors.is_empty() {
        let msg = stage
            .errors
            .iter()
            .rev()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ")
            .replace('$', "");
        text(
            stage,
            &mut out,
            atlas,
            scene_side,
            (
                &msg,
                false,
                [40.0, 70.0],
                15.0,
                1500.0,
                [0.95, 0.45, 0.45, 1.0],
            ),
        );
    }
    out.flush();
}
