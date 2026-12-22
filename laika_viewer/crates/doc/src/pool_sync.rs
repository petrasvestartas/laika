//! GPU scene v2 packet assembly: `PoolSync` puts each opaque row's triangles into the packet's
//! `MeshPool` once per shared `DisplayBatch` (the tessellation cache entry), so instanced rows add
//! a `row_mesh` id instead of vertices; packets past the WebGPU binding limits fall back to v1,
//! and in `SceneV2::Auto` so do packets whose GPU culling would not pay.

use laika_viewer_mesh::{DisplayBatch, GpuVertex, NO_MESH};
use laika_viewer_render::packet_pool::{
    chain_pays, pool_fits, pool_pairs_tris, repack, unpool_in_place,
};
use laika_viewer_render::{GpuPath, ScenePacket};
use std::collections::HashMap;
use std::rc::Rc;

/// When `build_scene_packet` pools opaque rows (GPU scene v2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SceneV2 {
    /// Never: every row keeps its vertices and indices (v1).
    Off,
    /// When per-frame GPU culling pays (`chain_pays`): large scenes of meshes with enough
    /// triangles per cluster. Elsewhere v1 measured as fast or faster.
    #[default]
    Auto,
    /// Whenever the pool fits.
    On,
}

/// `LAIKA_SCENE_V2=0` turns GPU scene v2 off, `1` on; otherwise `SceneV2::Auto`. The plain GPU
/// path draws from vertex buffers, so it never pools.
pub fn scene_v2_default() -> SceneV2 {
    if GpuPath::current() == GpuPath::Plain {
        return SceneV2::Off;
    }
    match std::env::var("LAIKA_SCENE_V2").as_deref() {
        Ok("0") => SceneV2::Off,
        Ok("1") => SceneV2::On,
        _ => SceneV2::Auto,
    }
}

/// One `build_scene_packet` pass's batch-to-mesh map; it keeps each batch alive, so a pointer is
/// never reused for another batch while the pass runs. `Auto` first builds a v1 packet and
/// records the opaque rows' batches, then pools them in `finish` only if culling can pay.
pub(crate) struct PoolSync {
    mode: SceneV2,
    meshes: HashMap<*const DisplayBatch, (Rc<DisplayBatch>, u32)>,
    deferred: Vec<(usize, Rc<DisplayBatch>)>,
    /// Triangles and a lower bound of `(row, cluster)` pairs of the deferred rows.
    totals: [u64; 2],
}

impl PoolSync {
    pub fn new(mode: SceneV2) -> Self {
        Self {
            mode,
            meshes: HashMap::new(),
            deferred: Vec::new(),
            totals: [0; 2],
        }
    }

    /// Append `row`'s vertices, if it keeps them, and return their first index and the row's
    /// mesh-local triangles that still go to the index buffer.
    pub fn append_row<'b>(
        &mut self,
        packet: &mut ScenePacket,
        batch: &'b Rc<DisplayBatch>,
        row: usize,
        translucent: bool,
    ) -> (u32, &'b [u32]) {
        let (verts, tris) = self.row_geometry(packet, batch, row, translucent);
        let v0 = packet.vertices.len() as u32;
        let object_row = row as u32;
        packet
            .vertices
            .extend(verts.iter().map(|v| GpuVertex { object_row, ..*v }));
        (v0, tris)
    }

    /// The vertices and indices `row` still appends to the packet: none once `batch` is in the
    /// pool, all of them for a shown translucent row, with GPU scene v2 off and in `Auto`.
    fn row_geometry<'b>(
        &mut self,
        packet: &mut ScenePacket,
        batch: &'b Rc<DisplayBatch>,
        row: usize,
        translucent: bool,
    ) -> (&'b [GpuVertex], &'b [u32]) {
        let all = (&batch.vertices[..], &batch.indices[..]);
        if translucent || self.mode == SceneV2::Off || batch.indices.is_empty() {
            return all;
        }
        if self.mode == SceneV2::Auto {
            let tris = (batch.indices.len() / 3) as u64;
            self.totals[0] += tris;
            self.totals[1] += tris.div_ceil(128);
            self.deferred.push((row, Rc::clone(batch)));
            return all;
        }
        match self.mesh(packet, batch) {
            Some(id) => {
                packet.row_mesh.resize(row, NO_MESH);
                packet.row_mesh.push(id);
                (&[], &[])
            }
            None => all,
        }
    }

    fn mesh(&mut self, packet: &mut ScenePacket, batch: &Rc<DisplayBatch>) -> Option<u32> {
        if let Some(&(_, id)) = self.meshes.get(&Rc::as_ptr(batch)) {
            return Some(id);
        }
        let id = packet.pool.insert(&batch.vertices, &batch.indices)?;
        self.meshes
            .insert(Rc::as_ptr(batch), (Rc::clone(batch), id));
        Some(id)
    }

    /// Give every row a `row_mesh` entry, pool `Auto`'s rows when culling can pay, and turn the
    /// packet back into v1 when the pool would not fit one storage binding or, in `Auto`, when
    /// GPU culling would not pay.
    pub fn finish(mut self, packet: &mut ScenePacket) {
        let [tris, pairs] = self.totals;
        if self.mode == SceneV2::Auto && chain_pays(pairs, tris) {
            let mut row_mesh = vec![NO_MESH; packet.instances.len()];
            for (row, batch) in std::mem::take(&mut self.deferred) {
                if let (Some(id), Some(m)) = (self.mesh(packet, &batch), row_mesh.get_mut(row)) {
                    *m = id;
                }
            }
            let pool = std::mem::take(&mut packet.pool);
            repack(packet, row_mesh, pool);
        }
        if packet.pool.meshes.is_empty() {
            packet.row_mesh.clear();
            return;
        }
        packet.row_mesh.resize(packet.instances.len(), NO_MESH);
        let (pairs, tris) = pool_pairs_tris(packet);
        if !pool_fits(packet) || (self.mode == SceneV2::Auto && !chain_pays(pairs, tris)) {
            unpool_in_place(packet);
        }
    }
}
