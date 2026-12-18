//! Zero-allocation `PointCloud` splat extraction (`push_point_cloud`), reading `coords()`,
//! `colors()`, and `normals()` slices directly without per-point `Point`/`Color` heap `String`s,
//! then emitting the octree `CloudNode`s and shuffled Morton order the GPU LOD reads.

use crate::cloud_order::{cloud_nodes, order_cloud};
use crate::extract::{DisplayBatch, ExtractLimits, grow_bounds_xyz};
use crate::layout::{MarkerDot, pack_rgba8};
use crate::octahedral::{NO_NORMAL, OCT_NORMAL_UNLIT, oct32_encode};
use laika_rs::{AABB, PointCloud};
use laika_viewer_model::{Error, Result};

pub(crate) fn push_point_cloud(
    out: &mut DisplayBatch,
    cloud: &PointCloud,
    object_row: u32,
    layer_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let n = cloud.point_count();
    if n == 0 {
        return Ok(());
    }
    let cap = limits.max_points.max(1);
    let (end, step) = if cloud.has_lod() && n > cap {
        (cap, 1)
    } else {
        (n, (n / cap).max(1))
    };
    let (coords, colors, normals) = (cloud.coords(), cloud.colors(), cloud.normals());
    let (has_normals, color_cnt, base) =
        (normals.len() >= n * 3, colors.len() / 4, out.markers.len());
    let fallback_col = pack_rgba8(layer_rgba);
    out.markers.reserve(end.div_ceil(step));
    let mut cloud_bounds = AABB::empty();
    for i in (0..end).step_by(step) {
        let p = [coords[3 * i], coords[3 * i + 1], coords[3 * i + 2]];
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            return Err(Error::non_finite("PointCloud point"));
        }
        grow_bounds_xyz(&mut cloud_bounds, p);
        grow_bounds_xyz(&mut out.local_bounds, p);
        let packed = if i < color_cnt {
            let c = &colors[4 * i..4 * i + 3];
            u32::from_le_bytes([
                c[0].clamp(0, 255) as u8,
                c[1].clamp(0, 255) as u8,
                c[2].clamp(0, 255) as u8,
                255,
            ])
        } else {
            fallback_col
        };
        let nrm = if has_normals {
            let enc = oct32_encode([
                normals[3 * i] as f32,
                normals[3 * i + 1] as f32,
                normals[3 * i + 2] as f32,
            ]);
            if enc == NO_NORMAL {
                OCT_NORMAL_UNLIT
            } else {
                enc
            }
        } else {
            OCT_NORMAL_UNLIT
        };
        out.markers.push(MarkerDot {
            position: [p[0] as f32, p[1] as f32, p[2] as f32],
            radius_px: -20.0,
            color_rgba: packed,
            normal_oct: nrm,
            object_row,
            sub_id: cloud.point_id(i),
        });
    }
    let drawn = (out.markers.len() - base).max(1) as f64;
    let mut e = [cloud_bounds.hx, cloud_bounds.hy, cloud_bounds.hz].map(|h| 2.0 * h.max(0.0));
    e.sort_by(|a, b| b.total_cmp(a));
    let area = e[0] * e[1];
    let spacing_mm = if area > 1.0e-9 {
        (area / drawn).sqrt() as f32
    } else if e[0] > 1.0e-6 {
        (e[0] / drawn) as f32
    } else {
        20.0
    };
    let neg_r = -spacing_mm.max(1.0e-4);
    for m in &mut out.markers[base..] {
        m.radius_px = neg_r;
    }
    let nodes = if cloud.has_lod() && step == 1 {
        cloud_nodes(cloud, end, base)
    } else {
        Vec::new()
    };
    order_cloud(&mut out.markers[base..], &nodes, base);
    out.cloud_nodes.extend(nodes);
    Ok(())
}
