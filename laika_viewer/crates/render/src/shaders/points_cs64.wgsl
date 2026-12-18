// Native `u64` pass, composed after `points_raster.wgsl`: one `atomicMax((depth << 32) | id)` per
// covered pixel. Reverse-Z makes the larger depth the nearer one, positive `f32` bit patterns
// order like the floats, and equal depths keep the larger marker index, as the splat draw does.

@group(1) @binding(1) var<storage, read_write> pix: array<atomic<u64>>;

@compute @workgroup_size(128)
fn cs_raster64(
    @builtin(workgroup_id) wg: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) li: u32,
) {
    let job = point_job(wg, nwg, li);
    if (!job.ok) {
        return;
    }
    let key = (u64(job.zb) << 32u) | u64(job.gid);
    let r = job.splat.ir;
    for (var dy = -r; dy <= r; dy++) {
        for (var dx = -r; dx <= r; dx++) {
            let i = footprint_pixel(job, vec2<i32>(dx, dy));
            // Early depth: a plain load skips the atomic when a nearer point already won.
            if (i < 0 || atomicLoad(&pix[i]) >= key) {
                continue;
            }
            atomicMax(&pix[i], key);
        }
    }
}
