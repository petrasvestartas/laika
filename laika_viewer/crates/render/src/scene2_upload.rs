//! `Scene2` uploads: the pool and every row's `InstanceCull` after a geometry change, the
//! `InstanceCull`s of dirty rows (`O(changed rows)`, never vertices), and the compute and pull
//! bind groups.

use crate::device::RenderDevice;
use crate::packet::ScenePacket;
use crate::pass_util::{bind, write_or_grow_buf};
use crate::pipelines::empty_buf;
use crate::scene2::{ARGS_BYTES, InstanceCull, SCRATCH, STORE, Scene2, instance_cull};
use laika_viewer_mesh::InstanceRow;
use std::cell::Cell;
use wgpu::BufferUsages as U;

impl Scene2 {
    /// Upload the pool and every row's `InstanceCull`; `frame` = frame, instances, translations.
    pub(crate) fn upload(
        &mut self,
        rd: &RenderDevice,
        pkt: &ScenePacket,
        frame: [&wgpu::Buffer; 3],
        frame_bgl: &wgpu::BindGroupLayout,
    ) {
        let n = pkt.instances.len();
        let pooled = pkt.row_mesh.len() == n && !pkt.pool.meshes.is_empty();
        self.live = n > 0 && pooled && crate::packet_pool::pool_fits(pkt);
        (self.bgs, self.pull_bg) = (None, None);
        if !self.live {
            (
                self.rows,
                self.pairs,
                self.tri_cap,
                self.pool_bytes,
                self.cull_bytes,
            ) = (0, 0, 0, 0, 0);
            return;
        }
        let pool = &pkt.pool;
        let (mut pairs, mut tris) = (0_u32, 0_u32);
        self.pair_base.clear();
        for &m in &pkt.row_mesh {
            self.pair_base.push(pairs);
            if let (Some(gm), Some(&t)) =
                (pool.meshes.get(m as usize), pool.tri_totals.get(m as usize))
            {
                pairs = pairs.saturating_add(gm.cluster_count);
                tris = tris.saturating_add(t);
            }
        }
        (self.rows, self.pairs, self.tri_cap) = (n as u32, pairs, tris);
        self.row_mesh.clone_from(&pkt.row_mesh);
        self.meshes.clone_from(&pool.meshes);
        let b = &mut self.bufs;
        write_or_grow_buf(
            rd,
            &mut b.vertices,
            "pool-vertices",
            &pool.vertices,
            STORE,
            16,
        );
        write_or_grow_buf(rd, &mut b.words, "pool-words", &pool.words, STORE, 16);
        write_or_grow_buf(
            rd,
            &mut b.clusters,
            "pool-clusters",
            &pool.clusters,
            STORE,
            48,
        );
        write_or_grow_buf(rd, &mut b.meshes, "pool-meshes", &pool.meshes, STORE, 32);
        let blocks = |k: u32| u64::from(k.div_ceil(256));
        let (rows, p) = (u64::from(self.rows), u64::from(pairs));
        let list = rows + blocks(self.rows) + 2 * p + blocks(pairs);
        self.list_at = list as u32;
        let work = 4 * (list + 2 * p + 3 * u64::from(tris));
        if b.work.size() < work {
            b.work = empty_buf(&rd.device, "scene2-work", SCRATCH, work.next_power_of_two());
        }
        let params = [self.rows, pairs, tris, 0, 1, 1, 1, self.list_at];
        rd.queue
            .write_buffer(&b.params, 0, bytemuck::cast_slice(&params));
        let pull = [self.list_at + 2 * pairs, self.list_at, 0, 0];
        rd.queue
            .write_buffer(&b.pull_params, 0, bytemuck::cast_slice(&pull));
        (self.pool_bytes, self.stale) = (pool.gpu_bytes(), Cell::new(true));
        self.cull = Vec::new();
        self.write_rows(rd, &pkt.instances, &[[0, self.rows]]);
        self.rebind(&rd.device, frame, frame_bgl);
    }

    /// Recompute and write the `InstanceCull`s of the rows in `ranges` from `instances`.
    pub(crate) fn write_rows(
        &mut self,
        rd: &RenderDevice,
        instances: &[InstanceRow],
        ranges: &[[u32; 2]],
    ) -> u64 {
        if !self.live || instances.len() != self.rows as usize {
            return 0;
        }
        let n = self.rows as usize;
        self.cull.resize(n, InstanceCull::default());
        let grew = self.bufs.cull.size() < 32 * n as u64;
        if grew {
            let size = (32 * n as u64).next_power_of_two();
            self.bufs.cull = empty_buf(&rd.device, "instance-cull", STORE | U::COPY_SRC, size);
        }
        let mut bytes = 0;
        self.stale.set(true);
        for &[a, b] in ranges {
            let (a, b) = (a as usize, (b as usize).min(n));
            if a >= b {
                continue;
            }
            let src = instances[a..b].iter().zip(&self.row_mesh[a..b]);
            let src = src.zip(&self.pair_base[a..b]);
            for (c, ((inst, &mesh), &base)) in self.cull[a..b].iter_mut().zip(src) {
                *c = instance_cull(inst, mesh, &self.meshes, base);
            }
            if !grew {
                let data: &[u8] = bytemuck::cast_slice(&self.cull[a..b]);
                rd.queue
                    .write_buffer(&self.bufs.cull, (32 * a) as u64, data);
                bytes += data.len() as u64;
            }
        }
        if grew {
            rd.queue
                .write_buffer(&self.bufs.cull, 0, bytemuck::cast_slice(&self.cull));
            bytes = 32 * n as u64;
        }
        self.cull_bytes = 32 * n as u64;
        bytes
    }

    /// Point the compute and pull bind groups at the current buffers.
    pub(crate) fn rebind(
        &mut self,
        dev: &wgpu::Device,
        [frame, inst, trans]: [&wgpu::Buffer; 3],
        frame_bgl: &wgpu::BindGroupLayout,
    ) {
        if !self.live {
            return;
        }
        let b = &self.bufs;
        let whole = |x: &wgpu::Buffer| x.size().min(dev.limits().max_storage_buffer_binding_size);
        let mk = |label, layout, entries: &[wgpu::BindGroupEntry<'_>]| {
            dev.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries,
            })
        };
        let fbg = mk(
            "scene2-frame-bg",
            frame_bgl,
            &[
                bind(0, frame, frame.size()),
                bind(1, inst, whole(inst)),
                bind(2, trans, whole(trans)),
            ],
        );
        let all = [&b.cull, &b.meshes, &b.clusters, &b.work, &b.words];
        let mut entries = vec![bind(0, &b.params, 32), bind(6, &b.args, ARGS_BYTES)];
        entries.extend(
            all.iter()
                .enumerate()
                .map(|(i, x)| bind(i as u32 + 1, x, whole(x))),
        );
        let bg = mk("scene2-bg", &self.bgl, &entries);
        self.bgs = Some((fbg, bg));
        let pull = [&b.vertices, &b.words, &b.clusters, &b.work];
        let mut entries: Vec<_> = pull
            .iter()
            .enumerate()
            .map(|(i, x)| bind(i as u32, x, whole(x)))
            .collect();
        entries.push(bind(4, &b.pull_params, 16));
        self.pull_bg = Some(mk("pull-bg", &self.pull_bgl, &entries));
    }
}
