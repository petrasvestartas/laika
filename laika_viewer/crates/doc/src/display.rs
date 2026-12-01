//! Serializable viewport `DisplaySettings`, `ClipMode` geometry builders, and
//! `RenderOptions` conversion (`<= 6` arbitrary clipping planes, outlines, lighting, EDL).

use laika_rs::{Plane, Point, Vector, Xform};
use laika_viewer_model::{Error, Result};
pub use laika_viewer_render::MAX_CLIP_PLANES;
use laika_viewer_render::{DisplayStyle, RenderOptions};
use serde::{Deserialize, Serialize};

const fn default_true() -> bool {
    true
}
const fn default_outline_px() -> f32 {
    0.5
}
const fn default_one() -> f32 {
    1.0
}
const fn default_edl() -> f32 {
    0.35
}

/// Canonical object name marking a `laika_rs::Plane` entity as an active clipping plane.
pub const CLIPPING_PLANE_NAME: &str = "Clipping Plane";

pub fn is_clipping_plane_name(name: &str) -> bool {
    name == CLIPPING_PLANE_NAME || name == "clipping_plane"
}

/// Pure document display settings persisted in `.laika` project files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisplaySettings {
    pub style: DisplayStyle,
    pub opacity: f32,
    pub show_grid: bool,
    pub section_plane: Option<[f64; 4]>,
    #[serde(default)]
    pub shadows: bool,
    #[serde(default = "default_outline_px")]
    pub outline_px: f32,
    #[serde(default = "default_true")]
    pub ground_shadow: bool,
    #[serde(default)]
    pub outlines: bool,
    #[serde(default = "default_true")]
    pub lighting: bool,
    #[serde(default)]
    pub backfaces: bool,
    #[serde(default = "default_true")]
    pub show_edges: bool,
    #[serde(default = "default_one")]
    pub point_size: f32,
    #[serde(default = "default_edl")]
    pub edl_strength: f32,
    #[serde(default)]
    pub clip_planes: [[f64; 4]; MAX_CLIP_PLANES],
    #[serde(default)]
    pub clip_count: usize,
    #[serde(default = "default_true")]
    pub clip_enabled: bool,
    #[serde(default = "default_true")]
    pub clip_fill: bool,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            style: DisplayStyle::ShadedEdges,
            opacity: 1.0,
            show_grid: true,
            section_plane: None,
            shadows: false,
            outline_px: default_outline_px(),
            ground_shadow: true,
            outlines: false,
            lighting: true,
            backfaces: false,
            show_edges: true,
            point_size: 1.0,
            edl_strength: default_edl(),
            clip_planes: [[0.0; 4]; MAX_CLIP_PLANES],
            clip_count: 0,
            clip_enabled: true,
            clip_fill: true,
        }
    }
}

impl DisplaySettings {
    pub const fn uses_ao(&self) -> bool {
        matches!(self.style, DisplayStyle::Arctic) || self.shadows
    }

    pub const fn uses_post_pass(&self) -> bool {
        self.uses_ao() || (self.outlines && self.outline_px > 0.0)
    }

    /// Assemble GPU `RenderOptions`, merging active `clip_planes` and `section_plane` (`<= 6`).
    pub fn to_render_options(&self) -> RenderOptions {
        let mut planes = [[0.0; 4]; MAX_CLIP_PLANES];
        let mut count = 0_usize;
        if self.clip_enabled {
            for &pl in self
                .clip_planes
                .iter()
                .take(self.clip_count.min(MAX_CLIP_PLANES))
            {
                planes[count] = pl;
                count += 1;
            }
        }
        if let Some(sec) = self.section_plane
            && count < MAX_CLIP_PLANES
        {
            planes[count] = sec;
            count += 1;
        }
        RenderOptions {
            style: self.style,
            opacity: self.opacity,
            show_grid: self.show_grid,
            show_edges: self.show_edges,
            lighting: self.lighting,
            backfaces: self.backfaces,
            outlines: self.outlines,
            outline_px: self.outline_px,
            ground_shadow: self.ground_shadow,
            shadows: self.shadows,
            point_size: self.point_size,
            edl_strength: self.edl_strength,
            clip_planes: planes,
            clip_count: count,
            clip_fill: self.clip_fill,
        }
    }
}

/// Placement mode for `Clipping Plane` (`Normal`, `3Point`, `XY`, `YZ`, `ZX`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipMode {
    Normal,
    ThreePoint,
    Xy,
    Yz,
    Zx,
}

impl ClipMode {
    pub fn parse(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "normal" => Some(Self::Normal),
            "3point" | "threepoint" | "points" => Some(Self::ThreePoint),
            "xy" => Some(Self::Xy),
            "yz" => Some(Self::Yz),
            "zx" | "xz" => Some(Self::Zx),
            _ => None,
        }
    }

    pub const fn points_needed(self) -> usize {
        match self {
            Self::Normal => 2,
            Self::ThreePoint => 3,
            Self::Xy | Self::Yz | Self::Zx => 1,
        }
    }
}

/// Construct a sized `laika_rs::Plane` and its world `[nx, ny, nz, d]` kept-side equation.
pub fn clip_plane_from_mode(
    mode: ClipMode,
    pts: &[[f64; 3]],
    half_mm: f64,
) -> Result<(Plane, [f64; 4])> {
    if pts.len() != mode.points_needed() {
        return Err(Error::invalid(format!(
            "clipping mode {:?} requires {} point(s)",
            mode,
            mode.points_needed()
        )));
    }
    for p in pts {
        if p.iter().any(|v| !v.is_finite() || v.abs() > 1.0e12) {
            return Err(Error::non_finite("clipping plane point"));
        }
    }
    let o = pts[0];
    let half = half_mm.clamp(80.0, 1.0e8);
    let (x, y, z) = match mode {
        ClipMode::Normal => {
            let n = [pts[1][0] - o[0], pts[1][1] - o[1], pts[1][2] - o[2]];
            if vec_len(n) <= 1.0e-9 {
                return Err(Error::invalid(
                    "normal target must differ from plane origin",
                ));
            }
            let f = Plane::from_point_normal(
                Point::new(o[0], o[1], o[2]),
                Vector::new(n[0], n[1], n[2]),
                Some(true),
            );
            (v_arr(&f.x_axis()), v_arr(&f.y_axis()), v_arr(&f.z_axis()))
        }
        ClipMode::ThreePoint => {
            let a = [pts[1][0] - o[0], pts[1][1] - o[1], pts[1][2] - o[2]];
            let b = [pts[2][0] - o[0], pts[2][1] - o[1], pts[2][2] - o[2]];
            let c = cross(a, b);
            if vec_len(a) <= 1.0e-9 || vec_len(c) <= 1.0e-9 * vec_len(a).max(1.0) {
                return Err(Error::invalid("3Point clipping plane points are collinear"));
            }
            let ux = unit(a);
            let uz = unit(c);
            (ux, cross(uz, ux), uz)
        }
        ClipMode::Xy => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ClipMode::Yz => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        ClipMode::Zx => ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    };
    let mut pl = Plane::from_frame(
        Point::new(o[0], o[1], o[2]),
        Vector::new(x[0] * half, x[1] * half, x[2] * half),
        Vector::new(y[0] * half, y[1] * half, y[2] * half),
        Vector::new(z[0], z[1], z[2]),
    );
    pl.name = CLIPPING_PLANE_NAME.to_owned();
    let eq = world_clip_equation(&pl, &Xform::identity())
        .ok_or_else(|| Error::invalid("degenerate clipping plane frame"))?;
    Ok((pl, eq))
}

/// Kept-side world equation `n . p + d >= 0` (`n` opposite to cut-side `x_axis x y_axis`).
pub fn world_clip_equation(pln: &Plane, place: &Xform) -> Option<[f64; 4]> {
    let o = p_arr(&place.transform_point(&pln.origin()));
    let x = v_arr(&place.transform_vector(&pln.x_axis()));
    let y = v_arr(&place.transform_vector(&pln.y_axis()));
    let cut = cross(x, y);
    let len = vec_len(cut);
    if !len.is_finite() || len <= 1.0e-20 || o.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let n = unit(cut).map(|v| -v);
    let d = -(n[0] * o[0] + n[1] * o[1] + n[2] * o[2]);
    Some([n[0], n[1], n[2], d])
}

fn p_arr(p: &Point) -> [f64; 3] {
    [p[0], p[1], p[2]]
}
fn v_arr(v: &Vector) -> [f64; 3] {
    [v[0], v[1], v[2]]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn vec_len(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = vec_len(v);
    if l > 0.0 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}
