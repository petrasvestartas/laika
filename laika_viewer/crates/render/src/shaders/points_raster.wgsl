// Compute point rasterizer shared by the `u64` and `u32` passes, composed after `common.wgsl`,
// `point.wgsl` and `points_box.wgsl`. One `128`-thread workgroup draws one batch of the list
// `points_compact.wgsl` kept; each thread projects one point.

@group(1) @binding(0) var<uniform> rp: RasterParams;
@group(1) @binding(2) var<storage, read> positions: array<f32>;
@group(1) @binding(3) var<storage, read> batches: array<PointBatch>;
@group(1) @binding(4) var<storage, read> nodes: array<CloudNode>;
// `[0]` = kept batch count, then the kept batch indices.
@group(1) @binding(5) var<storage, read> kept: array<u32>;
@group(1) @binding(6) var scene_depth: texture_depth_2d;

struct PointJob {
    ok: bool,
    gid: u32,
    zb: u32,
    splat: CloudSplat,
};

// Project point `li` of this workgroup's kept batch; `gid` is its global marker index.
fn point_job(wg: vec3<u32>, nwg: vec3<u32>, li: u32) -> PointJob {
    var job: PointJob;
    job.ok = false;
    let k = wg.y * nwg.x + wg.x;
    if (k >= kept[0]) {
        return job;
    }
    let b = batches[kept[1u + k]];
    if (li > (b.node_count >> 24u)) {
        return job;
    }
    let node = nodes[b.node_count & 0xffffffu];
    let inst = instances[node.row];
    let local = b.first + li;
    let p = vec3<f32>(positions[3u * local], positions[3u * local + 1u], positions[3u * local + 2u]);
    let c = dot_clip(inst, node.row, p);
    if (c.w == 0.0) {
        return job;
    }
    job.splat = cloud_splat(inst, c, node.radius);
    job.gid = rp.base + local;
    job.zb = bitcast<u32>(job.splat.z);
    job.ok = job.splat.ok;
    return job;
}

// Pixel index of footprint offset `d`, or `-1` outside the disc, the viewport or the scene depth.
// Reverse-Z keeps a point when its depth is at least the stored depth, like `GreaterEqual`.
fn footprint_pixel(job: PointJob, d: vec2<i32>) -> i32 {
    if (f32(d.x * d.x + d.y * d.y) > job.splat.rr) {
        return -1;
    }
    let q = job.splat.center + d;
    if (any(q < vec2<i32>(0)) || q.x >= i32(rp.size.x) || q.y >= i32(rp.size.y)) {
        return -1;
    }
    if ((rp.flags & RASTER_DEPTH_TEST) != 0u && job.splat.z < textureLoad(scene_depth, q, 0)) {
        return -1;
    }
    return q.y * i32(rp.size.x) + q.x;
}
