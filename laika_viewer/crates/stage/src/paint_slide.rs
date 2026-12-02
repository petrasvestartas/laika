//! Full-slide painter: 2D paper column, subtle divider, 3D open-circle nodes & elongated
//! arrowheads + haloed TeX labels clipped to the 3D side, headers, `say` prose, and progress bar.

use crate::layout::{TypesetMode, typeset_cached};
use crate::paint_atlas::Atlas;
use crate::paint_frame::{Frame, c32};
use crate::paint_logos::{logos, paint_spatial_markers};
use crate::paint_prims::{Out, draw, halo_prim, prim};
use crate::run_types::{DPrim, Draw, H, Stage, W};
use crate::tex::Rgba;
use crate::tween::smooth;
use egui::{Pos2, Rect, Shape as EShape, Stroke};

const SAY: f32 = 40.0;
const TEXT: f32 = 23.0;

fn emit_chrome(
    stage: &Stage,
    cache: &mut std::collections::HashMap<
        (TypesetMode, u32),
        std::collections::HashMap<String, std::rc::Rc<crate::tex::Expr>>,
    >,
    errors: &mut Vec<String>,
    out: &mut Out,
    atlas: &mut Atlas,
    f: &Frame,
    spec: (&str, bool, [f32; 2], f32, f32, Rgba),
) {
    let (src, bold, at, size, width, color) = spec;
    if src.is_empty() || color[3] <= 0.0 {
        return;
    }
    let mode = if bold {
        TypesetMode::BoldProse
    } else {
        TypesetMode::Prose
    };
    let e = typeset_cached(
        &stage.fonts,
        &stage.palette,
        cache,
        errors,
        src,
        mode,
        width / size,
    );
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

/// Evaluate `Stage::frame` and paint the complete Stage slide.
pub fn paint_with_options(
    stage: &mut Stage,
    atlas: &mut Atlas,
    painter: &egui::Painter,
    whole: &Frame,
    screen: Rect,
    with_3d_markers: bool,
) {
    let draws = stage.frame(stage.now);
    paint_draws(
        stage,
        atlas,
        painter,
        whole,
        screen,
        with_3d_markers,
        &draws,
    );
}

/// Paint a precomputed `draws` slice onto `painter` (`0` duplicate `Stage::frame` calls).
pub fn paint_draws(
    stage: &mut Stage,
    atlas: &mut Atlas,
    painter: &egui::Painter,
    whole: &Frame,
    screen: Rect,
    with_3d_markers: bool,
    draws: &[Draw],
) {
    let bg = stage.palette("bg");
    let (scene_side, f) = (&whole.side(0.0), &whole.side(W));
    let ground = whole.rect_2d(screen, stage.split);
    painter.add(EShape::rect_filled(ground, 0.0, c32(bg)));

    let snap = !stage.animating();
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
    let (spatial_draws, panel_draws) = draws.split_at(stage.spatial.min(draws.len()));
    for d in spatial_draws {
        if let Draw::Label(prims) = d {
            for p in prims {
                halo_prim(&mut left, atlas, scene_side, p, bg, snap);
            }
        } else {
            draw(&mut left, atlas, scene_side, d, bg, snap);
        }
    }
    if with_3d_markers {
        paint_spatial_markers(stage, &mut left, atlas, scene_side, bg);
    }
    for d in spatial_draws {
        if let Draw::Label(prims) = d {
            for p in prims {
                prim(&mut left, atlas, scene_side, p, snap);
            }
        }
    }
    left.flush();
    for d in panel_draws {
        draw(&mut out, atlas, f, d, bg, snap);
    }

    let (ink, accent, now) = (stage.palette("ink"), stage.palette("accent"), stage.now);
    let mut cache = std::mem::take(&mut stage.cache);
    let mut errors = std::mem::take(&mut stage.errors);
    let head = if !stage.title.0.is_empty() {
        stage.title.0.as_str()
    } else {
        stage
            .chapters
            .get(stage.chapter)
            .map_or("", |c| c.title.as_str())
    };
    emit_chrome(
        stage,
        &mut cache,
        &mut errors,
        &mut out,
        atlas,
        scene_side,
        (
            head,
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
    if fs < 1.0 {
        let out_a = 1.0 - smooth(f64::from(fs / 0.4)) as f32;
        emit_chrome(
            stage,
            &mut cache,
            &mut errors,
            &mut out,
            atlas,
            f,
            (
                &stage.say.1,
                false,
                [x0, SAY],
                TEXT,
                pw,
                [ink[0], ink[1], ink[2], out_a],
            ),
        );
    }
    let rise = (1.0 - in_a) * 6.0;
    emit_chrome(
        stage,
        &mut cache,
        &mut errors,
        &mut out,
        atlas,
        f,
        (
            &stage.say.0,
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
    if !errors.is_empty() {
        let msg = errors
            .iter()
            .rev()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ")
            .replace('$', "");
        emit_chrome(
            stage,
            &mut cache,
            &mut errors,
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
    stage.cache = cache;
    stage.errors = errors;
    out.flush();
}
