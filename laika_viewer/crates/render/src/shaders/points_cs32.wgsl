// WebGPU fallback with `u32` atomics only, composed after `points_raster.wgsl`. Each pixel keeps
// two words laid out like the native `u64` (`id`, then depth). Pass A keeps the nearest depth;
// pass B lets every point at exactly that depth offer its index, and the largest wins.

@group(1) @binding(1) var<storage, read_write> pix: array<atomic<u32>>;

@compute @workgroup_size(128)
fn cs_depth32(
    @builtin(workgroup_id) wg: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) li: u32,
) {
    let job = point_job(wg, nwg, li);
    if (!job.ok) {
        return;
    }
    let r = job.splat.ir;
    for (var dy = -r; dy <= r; dy++) {
        for (var dx = -r; dx <= r; dx++) {
            let i = footprint_pixel(job, vec2<i32>(dx, dy));
            if (i < 0 || atomicLoad(&pix[2 * i + 1]) >= job.zb) {
                continue;
            }
            atomicMax(&pix[2 * i + 1], job.zb);
        }
    }
}

@compute @workgroup_size(128)
fn cs_id32(
    @builtin(workgroup_id) wg: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) li: u32,
) {
    let job = point_job(wg, nwg, li);
    if (!job.ok) {
        return;
    }
    let r = job.splat.ir;
    for (var dy = -r; dy <= r; dy++) {
        for (var dx = -r; dx <= r; dx++) {
            let i = footprint_pixel(job, vec2<i32>(dx, dy));
            if (i < 0 || atomicLoad(&pix[2 * i + 1]) != job.zb) {
                continue;
            }
            atomicMax(&pix[2 * i], job.gid);
        }
    }
}
