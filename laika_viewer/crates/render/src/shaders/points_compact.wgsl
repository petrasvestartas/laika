// Batch compaction, composed after `common.wgsl` and `points_box.wgsl`: one thread per batch
// keeps it when its node was selected, its row is shown and its box survives the frustum (and
// Hi-Z hook). The raster then dispatches only kept batches, indirectly.

// `stats` slots: batches seen, skipped because their node was not selected (LOD, or the node's
// own frustum test), culled (hidden row, batch frustum, Hi-Z), kept.
const STAT_SEEN: u32 = 0u;
const STAT_LOD: u32 = 1u;
const STAT_CULLED: u32 = 2u;
const STAT_KEPT: u32 = 3u;
// Workgroups along x of the raster dispatch; y covers the rest.
const RASTER_ROW: u32 = 32768u;

@group(1) @binding(0) var<uniform> rp: RasterParams;
@group(1) @binding(1) var<storage, read> batches: array<PointBatch>;
@group(1) @binding(2) var<storage, read> nodes: array<CloudNode>;
@group(1) @binding(3) var<storage, read> node_flags: array<u32>;
@group(1) @binding(4) var<storage, read_write> kept: array<atomic<u32>>;
@group(1) @binding(5) var<storage, read_write> args: array<u32>;
@group(1) @binding(6) var<storage, read_write> stats: array<atomic<u32>>;

fn count_stat(slot: u32) {
    if ((rp.flags & RASTER_STATS) != 0u) {
        atomicAdd(&stats[slot], 1u);
    }
}

@compute @workgroup_size(128)
fn cs_compact(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let bi = gid.y * nwg.x * 128u + gid.x;
    if (bi >= rp.batch_count) {
        return;
    }
    count_stat(STAT_SEEN);
    let b = batches[bi];
    let ni = b.node_count & 0xffffffu;
    if ((node_flags[ni] & 1u) == 0u) {
        count_stat(STAT_LOD);
        return;
    }
    let row = nodes[ni].row;
    let wb = world_box(b.lo, b.hi, row);
    if ((instances[row].flags & FLAG_HIDDEN) != 0u || box_outside(wb) || box_occluded(wb)) {
        count_stat(STAT_CULLED);
        return;
    }
    count_stat(STAT_KEPT);
    let slot = atomicAdd(&kept[0], 1u);
    atomicStore(&kept[1u + slot], bi);
}

// Turn the kept count into indirect workgroup counts `(x, y, 1)` with `x <= RASTER_ROW`.
@compute @workgroup_size(1)
fn cs_args() {
    let n = atomicLoad(&kept[0]);
    let x = clamp(n, 1u, RASTER_ROW);
    args[0] = select(0u, x, n > 0u);
    args[1] = select(0u, (n + x - 1u) / x, n > 0u);
    args[2] = 1u;
}
