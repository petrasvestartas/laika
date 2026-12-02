//! 13-handle 3D Gumball (`Gizmo`, `GizmoHandle`, `GizmoAlign`, `GizmoAxis`) frames and constructors.

use crate::camera::OrbitCamera;
use crate::cplane::CPlane;
use crate::projection::{cross3, dot3};
use laika_rs::{Point, Xform};
use serde::{Deserialize, Serialize};

pub use crate::gizmo_hit::{line_line_parameters, plane_hit};

pub const ARM: f64 = 96.0;
pub const HUB: f64 = 6.0;
pub const BALL_AT: f64 = 48.0;
pub const PLANE_MIN: f64 = 22.0;
pub const PLANE_MAX: f64 = 34.0;
pub const GRAB_PX: f64 = 8.0;
pub const TOUCH_GRAB_PX: f64 = 18.0;

pub type RayMm = ([f64; 3], [f64; 3]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GizmoAxis {
    X = 0,
    Y = 1,
    Z = 2,
}

impl GizmoAxis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn other_indices(self) -> (usize, usize) {
        [(1, 2), (2, 0), (0, 1)][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GizmoAlign {
    #[default]
    World,
    Object,
    CPlane,
}

/// All 13 interactive handles mapped bijectively to shader/mesh IDs `0..=12`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GizmoHandle {
    Translate(GizmoAxis),      // 0..=2
    Rotate(GizmoAxis),         // 3..=5
    Scale(GizmoAxis),          // 6..=8
    ScaleUniform,              // 9
    TranslatePlane(GizmoAxis), // 10..=12 (plane normal to axis: YZ, XZ, XY)
}

impl GizmoHandle {
    pub const fn shader_id(self) -> u32 {
        match self {
            Self::Translate(a) => a as u32,
            Self::Rotate(a) => a as u32 + 3,
            Self::Scale(a) => a as u32 + 6,
            Self::ScaleUniform => 9,
            Self::TranslatePlane(a) => a as u32 + 10,
        }
    }

    pub const fn from_shader_id(id: u32) -> Option<Self> {
        const AX: [GizmoAxis; 3] = GizmoAxis::ALL;
        match id {
            0..=2 => Some(Self::Translate(AX[id as usize])),
            3..=5 => Some(Self::Rotate(AX[(id - 3) as usize])),
            6..=8 => Some(Self::Scale(AX[(id - 6) as usize])),
            9 => Some(Self::ScaleUniform),
            10..=12 => Some(Self::TranslatePlane(AX[(id - 10) as usize])),
            _ => None,
        }
    }

    pub const fn labels(self) -> (&'static str, &'static str, &'static str) {
        const AX: [&str; 3] = ["X", "Y", "Z"];
        const PL: [&str; 3] = ["YZ", "XZ", "XY"];
        match self {
            Self::Translate(a) => ("Move", AX[a as usize], "mm"),
            Self::TranslatePlane(a) => ("Move", PL[a as usize], "mm"),
            Self::Rotate(a) => ("Rotate", AX[a as usize], "deg"),
            Self::Scale(a) => ("Scale", AX[a as usize], "factor"),
            Self::ScaleUniform => ("Scale", "", "factor"),
        }
    }

    pub fn title(self) -> String {
        let (verb, axis, _) = self.labels();
        [verb, if axis.is_empty() { "" } else { " " }, axis].concat()
    }
}

pub const fn world_axes() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}

fn unit_or(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = dot3(v, v).sqrt();
    (len.is_finite() && len > 1.0e-9).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

fn try_orthonormal_basis(x: [f64; 3], y: [f64; 3]) -> Option<[[f64; 3]; 3]> {
    let ux = unit_or(x)?;
    let uy = unit_or(add_scaled(y, ux, -dot3(ux, y)))?;
    let uz = unit_or(cross3(ux, uy))?;
    Some([ux, uy, uz])
}

pub fn orthonormal_basis(x: [f64; 3], y: [f64; 3]) -> [[f64; 3]; 3] {
    try_orthonormal_basis(x, y).unwrap_or_else(world_axes)
}

pub fn basis_from_xform(place: &Xform) -> [[f64; 3]; 3] {
    let col0 = [place.m[0], place.m[1], place.m[2]];
    let col1 = [place.m[4], place.m[5], place.m[6]];
    orthonormal_basis(col0, col1)
}

pub fn basis_rotation(axes: &[[f64; 3]; 3]) -> Xform {
    let [x, y, z] = *axes;
    Xform::from_matrix([
        x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, 0.0, 0.0, 0.0, 1.0,
    ])
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gizmo {
    pub origin_mm: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub arm_px: f64,
    pub align: GizmoAlign,
    pub custom_pivot: Option<[f64; 3]>,
}

impl Gizmo {
    pub fn world_at(origin_mm: [f64; 3]) -> Self {
        Self::with_axes(origin_mm, world_axes(), GizmoAlign::World)
    }

    pub fn from_cplane(origin_mm: [f64; 3], cplane: &CPlane) -> Self {
        let axes = orthonormal_basis(cplane.x_axis, cplane.y_axis);
        Self::with_axes(origin_mm, axes, GizmoAlign::CPlane)
    }

    pub fn with_axes(origin_mm: [f64; 3], axes: [[f64; 3]; 3], align: GizmoAlign) -> Self {
        Self {
            origin_mm,
            axes,
            arm_px: ARM,
            align,
            custom_pivot: None,
        }
    }

    pub fn mm_per_px(&self, cam: &OrbitCamera, vh_px: f64) -> f64 {
        let vh = vh_px.max(1.0);
        if cam.orthographic {
            ((2.0 * cam.ortho_half_height_mm()) / vh).max(1.0e-6)
        } else {
            let depth = dot3(sub3(self.origin_mm, cam.eye_mm()), cam.basis().2).max(1.0);
            ((2.0 * depth * (0.5 * cam.fov_y_rad).tan()) / vh).max(1.0e-6)
        }
    }

    pub fn centred_about(inner: &Xform, p: &Point) -> Xform {
        (&Xform::translation(p[0], p[1], p[2]) * inner) * Xform::translation(-p[0], -p[1], -p[2])
    }

    pub fn in_frame(&self, inner: &Xform) -> Xform {
        let [x, y, z] = self.axes;
        let inv = Xform::from_matrix([
            x[0], y[0], z[0], 0.0, x[1], y[1], z[1], 0.0, x[2], y[2], z[2], 0.0, 0.0, 0.0, 0.0, 1.0,
        ]);
        let pivot = Point::new(self.origin_mm[0], self.origin_mm[1], self.origin_mm[2]);
        Self::centred_about(&((&basis_rotation(&self.axes) * inner) * inv), &pivot)
    }

    pub fn axis_others(&self, axis: GizmoAxis) -> ([f64; 3], [f64; 3]) {
        let (i, j) = axis.other_indices();
        (self.axes[i], self.axes[j])
    }

    pub fn handle_point_mm(&self, handle: GizmoHandle, scale: f64) -> [f64; 3] {
        let o = self.origin_mm;
        match handle {
            GizmoHandle::Translate(a) => add_scaled(o, self.axes[a.index()], ARM * 0.9 * scale),
            GizmoHandle::Scale(a) => add_scaled(o, self.axes[a.index()], BALL_AT * scale),
            GizmoHandle::ScaleUniform => o,
            GizmoHandle::TranslatePlane(a) => {
                let (u, v) = self.axis_others(a);
                let mid = 0.5 * (PLANE_MIN + PLANE_MAX) * scale;
                add_scaled(add_scaled(o, u, mid), v, mid)
            }
            GizmoHandle::Rotate(a) => {
                let (u, v) = self.axis_others(a);
                let r = -ARM * scale / core::f64::consts::SQRT_2;
                add_scaled(add_scaled(o, u, r), v, r)
            }
        }
    }
}

pub(crate) fn add_scaled(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

pub(crate) fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
