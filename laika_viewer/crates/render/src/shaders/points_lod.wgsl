// GPU octree LOD, composed after `common.wgsl` and `points_box.wgsl`. One workgroup walks the
// level-ordered nodes level by level. A node draws when its parent refined, its row is shown,
// its box is in the frustum (and not Hi-Z occluded) and the point budget still has room;
// `node_flags` bit 0 = draw, bit 1 = refine (children may draw).

struct LodParams {
    budget: u32,
    spacing_px: f32,
    node_count: u32,
    flags: u32,
    level_start: array<vec4<u32>, 9>,
};

const LOD_ENABLED: u32 = 1u;
const LOD_STATS: u32 = 2u;
// `stats` slots written once per frame: selected points and selected nodes.
const STAT_LOD_POINTS: u32 = 5u;
const STAT_LOD_NODES: u32 = 6u;

@group(1) @binding(0) var<uniform> lp: LodParams;
@group(1) @binding(1) var<storage, read> nodes: array<CloudNode>;
@group(1) @binding(2) var<storage, read_write> node_flags: array<u32>;
@group(1) @binding(3) var<storage, read_write> stats: array<atomic<u32>>;

var<workgroup> scan: array<u32, 256>;
var<workgroup> taken_points: atomic<u32>;
var<workgroup> taken_nodes: atomic<u32>;

fn level_start(l: u32) -> u32 {
    return lp.level_start[l / 4u][l % 4u];
}

// Budget order is level, then node index: an inclusive prefix sum over this block's candidate
// counts decides which still fit, so the selection never depends on thread timing.
@compute @workgroup_size(256)
fn cs_lod(@builtin(local_invocation_index) li: u32) {
    let lod_on = (lp.flags & LOD_ENABLED) != 0u;
    var used = 0u;
    if (li == 0u) {
        atomicStore(&taken_nodes, 0u);
    }
    for (var l = 0u; l < 32u; l++) {
        let e = level_start(l + 1u);
        for (var base = level_start(l); base < e; base += 256u) {
            let i = base + li;
            var cand = false;
            var root = false;
            var refine = false;
            var cnt = 0u;
            if (i < e) {
                let n = nodes[i];
                root = n.parent == NO_PARENT;
                let parent_ok = root || (node_flags[n.parent] & 2u) != 0u;
                let wb = world_box(n.lo, n.hi, n.row);
                let shown = (instances[n.row].flags & FLAG_HIDDEN) == 0u;
                cand = parent_ok && shown && !box_outside(wb) && !box_occluded(wb);
                refine = !lod_on || spacing_px(n) > lp.spacing_px;
                cnt = n.count;
            }
            scan[li] = select(0u, cnt, cand && !root);
            if (li == 0u) {
                atomicStore(&taken_points, 0u);
            }
            workgroupBarrier();
            for (var off = 1u; off < 256u; off = off << 1u) {
                let add = select(0u, scan[max(li, off) - off], li >= off);
                workgroupBarrier();
                scan[li] += add;
                workgroupBarrier();
            }
            let fits = !lod_on || (used <= lp.budget && scan[li] <= lp.budget - used);
            let ok = cand && (root || fits);
            if (i < e) {
                node_flags[i] = select(0u, 1u, ok) | select(0u, 2u, ok && refine);
            }
            if (ok) {
                atomicAdd(&taken_points, cnt);
                atomicAdd(&taken_nodes, 1u);
            }
            storageBarrier();
            workgroupBarrier();
            used += atomicLoad(&taken_points);
            workgroupBarrier();
        }
    }
    if (li == 0u && (lp.flags & LOD_STATS) != 0u) {
        atomicStore(&stats[STAT_LOD_POINTS], used);
        atomicStore(&stats[STAT_LOD_NODES], atomicLoad(&taken_nodes));
    }
}
