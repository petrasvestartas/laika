//! Compact `bytemuck::Pod` GPU NURBS span descriptors (`GpuCurveSpan`, `GpuSurfaceSpan`),
//! shared control-point/knot table (`NurbsGpuTable`), and `cox_de_boor_f32` evaluator
//! mirrored 1-to-1 in `nurbs.wgsl` (`order <= 8`, OpenNURBS knot convention).

use bytemuck::{Pod, Zeroable};

/// Maximum NURBS order (`degree + 1`) evaluated directly in WGSL registers (`degree <= 7`).
pub const MAX_GPU_NURBS_ORDER: usize = 8;

/// `48`-byte GPU NURBS curve span descriptor (`12 x 4 B`) evaluated in `nurbs.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GpuCurveSpan {
    pub prefix_segs: u32,
    pub seg_count: u32,
    pub cv_offset: u32,
    pub knot_offset: u32,
    pub t0: f32,
    pub t1: f32,
    pub width_px: f32,
    pub order: u32,
    pub object_row: u32,
    pub color_rgba: u32,
    pub head_kind: u32,
    pub sub_id: u32,
}

const _: () = assert!(core::mem::size_of::<GpuCurveSpan>() == 48);

/// `64`-byte GPU NURBS surface span descriptor (`16 x 4 B`) evaluated in `nurbs.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GpuSurfaceSpan {
    pub prefix_quads: u32,
    pub steps_u: u32,
    pub steps_v: u32,
    pub cv_offset: u32,
    pub cv_stride_u: u32,
    pub knot_u_offset: u32,
    pub knot_v_offset: u32,
    pub orders: u32,
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
    pub object_row: u32,
    pub color_rgba: u32,
    pub sub_id: u32,
    pub flags: u32,
}

const _: () = assert!(core::mem::size_of::<GpuSurfaceSpan>() == 64);

/// Compact control-point, knot, and span tables uploaded as `@group(2)` SSBOs for shader subdivision.
#[derive(Clone, Debug, Default)]
pub struct NurbsGpuTable {
    pub cvs: Vec<[f32; 4]>,
    pub knots: Vec<f32>,
    pub curves: Vec<GpuCurveSpan>,
    pub surfaces: Vec<GpuSurfaceSpan>,
    pub total_curve_segs: u32,
    pub opaque_surf_quads: u32,
    pub total_surf_quads: u32,
}

impl NurbsGpuTable {
    pub fn is_empty(&self) -> bool {
        self.curves.is_empty() && self.surfaces.is_empty()
    }

    /// Merge per-entity `src` spans into `self`, rebasing CV/knot offsets.
    pub fn append_entity(
        &mut self,
        src: &Self,
        object_row: u32,
        defer_surfaces: Option<&mut Vec<GpuSurfaceSpan>>,
    ) -> ([u32; 2], [u32; 2]) {
        if src.cvs.is_empty() && src.curves.is_empty() && src.surfaces.is_empty() {
            let (c, s) = (self.curves.len() as u32, self.surfaces.len() as u32);
            return ([c, c], [s, s]);
        }
        let (cv_base, knot_base) = (self.cvs.len() as u32, self.knots.len() as u32);
        self.cvs.extend_from_slice(&src.cvs);
        self.knots.extend_from_slice(&src.knots);

        let c0 = self.curves.len() as u32;
        for sp in &src.curves {
            self.total_curve_segs = self.total_curve_segs.saturating_add(sp.seg_count);
            self.curves.push(GpuCurveSpan {
                prefix_segs: self.total_curve_segs,
                cv_offset: cv_base + sp.cv_offset,
                knot_offset: knot_base + sp.knot_offset,
                object_row,
                ..*sp
            });
        }
        let c1 = self.curves.len() as u32;

        let s0 = self.surfaces.len() as u32;
        if let Some(trans_out) = defer_surfaces {
            for sp in &src.surfaces {
                trans_out.push(GpuSurfaceSpan {
                    prefix_quads: 0,
                    cv_offset: cv_base + sp.cv_offset,
                    knot_u_offset: knot_base + sp.knot_u_offset,
                    knot_v_offset: knot_base + sp.knot_v_offset,
                    object_row,
                    flags: sp.flags | 1,
                    ..*sp
                });
            }
        } else {
            for sp in &src.surfaces {
                let quads = sp.steps_u.saturating_mul(sp.steps_v);
                self.total_surf_quads = self.total_surf_quads.saturating_add(quads);
                self.surfaces.push(GpuSurfaceSpan {
                    prefix_quads: self.total_surf_quads,
                    cv_offset: cv_base + sp.cv_offset,
                    knot_u_offset: knot_base + sp.knot_u_offset,
                    knot_v_offset: knot_base + sp.knot_v_offset,
                    object_row,
                    ..*sp
                });
            }
        }
        ([c0, c1], [s0, self.surfaces.len() as u32])
    }

    /// Finalize opaque vs translucent surface quad ranges after appending all entities.
    pub fn finish_translucent_surfaces(&mut self, trans: Vec<GpuSurfaceSpan>) {
        self.opaque_surf_quads = self.total_surf_quads;
        for mut sp in trans {
            let quads = sp.steps_u.saturating_mul(sp.steps_v);
            self.total_surf_quads = self.total_surf_quads.saturating_add(quads);
            sp.prefix_quads = self.total_surf_quads;
            self.surfaces.push(sp);
        }
    }

    /// Evaluate point `step in 0..=span.seg_count` on a `GpuCurveSpan` (exact CPU mirror of `nurbs.wgsl`).
    pub fn eval_curve_span(&self, sp: &GpuCurveSpan, step: u32) -> [f32; 3] {
        let frac = step.min(sp.seg_count) as f32 / sp.seg_count.max(1) as f32;
        let t = sp.t0 + (sp.t1 - sp.t0) * frac;
        let ord = (sp.order as usize).clamp(2, MAX_GPU_NURBS_ORDER);
        let (b, _) = cox_de_boor_f32(&self.knots, sp.knot_offset as usize, ord, t);
        let mut h = [0.0_f32; 4];
        for (i, &bi) in b[..ord].iter().enumerate() {
            if let Some(&cv) = self.cvs.get(sp.cv_offset as usize + i) {
                for k in 0..4 {
                    h[k] += bi * cv[k];
                }
            }
        }
        let inv_w = if h[3].abs() > 1.0e-12 {
            1.0 / h[3]
        } else {
            1.0
        };
        [h[0] * inv_w, h[1] * inv_w, h[2] * inv_w]
    }

    /// Evaluate `(position, unit_normal)` at grid `(iu, iv)` on a `GpuSurfaceSpan`.
    pub fn eval_surface_span(&self, sp: &GpuSurfaceSpan, iu: u32, iv: u32) -> ([f32; 3], [f32; 3]) {
        let fu = iu.min(sp.steps_u) as f32 / sp.steps_u.max(1) as f32;
        let fv = iv.min(sp.steps_v) as f32 / sp.steps_v.max(1) as f32;
        let (u, v) = (sp.u0 + (sp.u1 - sp.u0) * fu, sp.v0 + (sp.v1 - sp.v0) * fv);
        let (pos, nrm) = self.eval_surface_uv(sp, u, v);
        if let Some(unit) = unit3_f32(nrm) {
            (pos, unit)
        } else {
            let un = u + (0.5 * (sp.u0 + sp.u1) - u) * 1.0e-3;
            let vn = v + (0.5 * (sp.v0 + sp.v1) - v) * 1.0e-3;
            (
                pos,
                unit3_f32(self.eval_surface_uv(sp, un, vn).1).unwrap_or([0.0, 0.0, 1.0]),
            )
        }
    }

    fn eval_surface_uv(&self, sp: &GpuSurfaceSpan, u: f32, v: f32) -> ([f32; 3], [f32; 3]) {
        let ou = ((sp.orders & 0xFFFF) as usize).clamp(2, MAX_GPU_NURBS_ORDER);
        let ov = ((sp.orders >> 16) as usize).clamp(2, MAX_GPU_NURBS_ORDER);
        let (bu, dbu) = cox_de_boor_f32(&self.knots, sp.knot_u_offset as usize, ou, u);
        let (bv, dbv) = cox_de_boor_f32(&self.knots, sp.knot_v_offset as usize, ov, v);
        let (mut s, mut su, mut sv) = ([0.0_f32; 4], [0.0_f32; 4], [0.0_f32; 4]);
        let stride = sp.cv_stride_u as usize;
        for i in 0..ou {
            let row = sp.cv_offset as usize + i * stride;
            for j in 0..ov {
                if let Some(&cv) = self.cvs.get(row + j) {
                    let (w0, wu, wv) = (bu[i] * bv[j], dbu[i] * bv[j], bu[i] * dbv[j]);
                    for k in 0..4 {
                        s[k] += w0 * cv[k];
                        su[k] += wu * cv[k];
                        sv[k] += wv * cv[k];
                    }
                }
            }
        }
        let w = if s[3].abs() > 1.0e-12 { s[3] } else { 1.0 };
        let (iw, iw2) = (1.0 / w, 1.0 / (w * w));
        let du = [0, 1, 2].map(|k| (su[k] * w - s[k] * su[3]) * iw2);
        let dv = [0, 1, 2].map(|k| (sv[k] * w - s[k] * sv[3]) * iw2);
        (
            [s[0] * iw, s[1] * iw, s[2] * iw],
            [
                du[1] * dv[2] - du[2] * dv[1],
                du[2] * dv[0] - du[0] * dv[2],
                du[0] * dv[1] - du[1] * dv[0],
            ],
        )
    }
}

/// Zero-allocation `f32` Cox-de Boor basis & 1st derivative (`order <= 8`, OpenNURBS knot slice).
pub fn cox_de_boor_f32(
    knots: &[f32],
    knot_off: usize,
    order: usize,
    t: f32,
) -> ([f32; MAX_GPU_NURBS_ORDER], [f32; MAX_GPU_NURBS_ORDER]) {
    let (mut b, mut db) = (
        [0.0_f32; MAX_GPU_NURBS_ORDER],
        [0.0_f32; MAX_GPU_NURBS_ORDER],
    );
    let (mut left, mut right) = (
        [0.0_f32; MAX_GPU_NURBS_ORDER],
        [0.0_f32; MAX_GPU_NURBS_ORDER],
    );
    let (off, deg) = (knot_off + order - 2, order - 1);
    b[0] = 1.0;
    for j in 1..order {
        left[j] = t - knots.get(off + 1 - j).copied().unwrap_or(0.0);
        right[j] = knots.get(off + j).copied().unwrap_or(1.0) - t;
        let (mut saved, mut dsaved) = (0.0_f32, 0.0_f32);
        for r in 0..j {
            let denom = right[r + 1] + left[j - r];
            let temp = if denom.abs() > 1.0e-20 {
                b[r] / denom
            } else {
                0.0
            };
            if j == deg {
                let term = (deg as f32) * temp;
                db[r] = dsaved - term;
                dsaved = term;
            }
            b[r] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        if j == deg {
            db[deg] = dsaved;
        }
        b[j] = saved;
    }
    (b, db)
}

fn unit3_f32(v: [f32; 3]) -> Option<[f32; 3]> {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (l > 1.0e-8 && l.is_finite()).then(|| [v[0] / l, v[1] / l, v[2] / l])
}
