// GPU scene v2 culling passes (`scene2_cull.wgsl`), composed after `scene2.wgsl`: rows, then the
// clusters of the rows that pass, then one `u32` per triangle of the clusters that pass, each
// compacted in draw order by a scan inside `256`-element blocks and a scan of the block sums.

// Rows: `ALL` keeps every drawable row, `FRUSTUM` the rows whose box meets the view.
@compute @workgroup_size(256)
fn cs_rows(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let mode = uniform_arg(t, A_MODE);
    let b = flat_id(wid, nwg);
    let r = b * BLOCK + t;
    var v = 0u;
    if (r < sp.rows) {
        let ic = inst_cull[r];
        if (ic.mesh != NO_MESH && (mode == M_ALL || in_frustum(row_box(r, ic)))) {
            v = meshes[ic.mesh].cluster_count;
        }
    }
    keep_block(0u, sp.rows, b, t, r, v);
}

@compute @workgroup_size(256)
fn cs_row_scan(@builtin(local_invocation_index) t: u32) {
    let n = scan_blocks(sp.rows, row_blocks(), t);
    if (t == 0u) {
        atomicStore(&args[A_N], n);
        store_dispatch(A_ITEMS, (n + BLOCK - 1u) / BLOCK);
    }
}

// Items: the `k`-th cluster of each kept row; `FRUSTUM` tests the clusters of multi-cluster meshes.
@compute @workgroup_size(256)
fn cs_items(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let mode = uniform_arg(t, A_MODE);
    let b = flat_id(wid, nwg);
    let j = b * BLOCK + t;
    var v = 0u;
    if (j < atomicLoad(&args[A_N])) {
        let r = find_row(j);
        let m = meshes[inst_cull[r].mesh];
        let ci = m.first_cluster + j - row_off(r);
        let c = clusters[ci];
        work[sp.list + 2u * j] = r;
        work[sp.list + 2u * j + 1u] = ci;
        v = c.counts & 255u;
        if (mode == M_FRUSTUM && m.cluster_count > 1u && !in_frustum(cluster_box(r, c))) {
            v = 0u;
        }
    }
    keep_block(items_at(), sp.pairs, b, t, j, v);
}

// Phase 1 draws only while drawing it and its pyramid costs less than it can cull:
// `2 p + f / 16 < f` for `p` phase-1 and `f` frustum triangles (`occlusion.wgsl`).
fn pays(p: u32, f: u32) -> bool {
    return p > 0u && 2u * p + f / 16u < f;
}

@compute @workgroup_size(256)
fn cs_item_scan(@builtin(local_invocation_index) t: u32) {
    let mode = uniform_arg(t, A_MODE);
    if (t == 0u) {
        wg_count = atomicLoad(&args[A_N]);
    }
    let n = workgroupUniformLoad(&wg_count);
    let total = scan_blocks(items_at() + sp.pairs, (n + BLOCK - 1u) / BLOCK, t);
    if (t == 0u) {
        atomicStore(&args[A_T], total);
        var k = 1u;
        if (mode == M_P1) {
            k = select(0u, 1u, pays(total, atomicLoad(&args[A_FRUSTUM])));
            atomicStore(&args[A_ON], k);
        }
        // `DrawIndexedIndirect` of the expanded indices, `DrawIndirect` of the pick entries.
        for (var i = 0u; i < 5u; i++) {
            atomicStore(&args[A_DRAW + i], select(0u, select(k, 3u * total * k, i == 0u), i < 2u));
        }
        for (var i = 0u; i < 4u; i++) {
            atomicStore(&args[A_PICK_DRAW + i], atomicLoad(&args[A_DRAW + i]));
        }
        store_dispatch(A_EXPAND, k * ((n + BLOCK - 1u) / BLOCK));
    }
}

// `BLOCK` items per workgroup, their triangles spread over all invocations: three indices per
// triangle, `item << 8 | cluster vertex`, or in `PICK` mode one entry `item << 7 | triangle`.
@compute @workgroup_size(256)
fn cs_expand(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let mode = uniform_arg(t, A_MODE);
    let n = atomicLoad(&args[A_N]);
    let first = flat_id(wid, nwg) * BLOCK;
    let j = first + t;
    var count = 0u;
    if (j < n) {
        let at = item_off(j);
        var next = atomicLoad(&args[A_T]);
        if (j + 1u < n) {
            next = item_off(j + 1u);
        }
        count = next - at;
        seg_dst[t] = at;
        if (count > 0u) {
            seg_tri[t] = clusters[work[sp.list + 2u * j + 1u]].tri_base;
        }
    }
    partial[t] = count;
    scan_partial(t);
    let total = partial[BLOCK - 1u];
    let entries = sp.list + 2u * sp.pairs;
    var e = 0u;
    var base = 0u;
    for (var k = t; k < total; k += BLOCK) {
        while (k >= partial[e]) {
            base = partial[e];
            e++;
        }
        let tri = k - base;
        let item = first + e;
        let dst = seg_dst[e] + tri;
        if (mode == M_PICK) {
            work[entries + dst] = (item << 7u) | tri;
        } else {
            let w = words[seg_tri[e] + tri];
            let i = entries + 3u * dst;
            work[i] = (item << 8u) | (w & 255u);
            work[i + 1u] = (item << 8u) | ((w >> 8u) & 255u);
            work[i + 2u] = (item << 8u) | ((w >> 16u) & 255u);
        }
    }
}
