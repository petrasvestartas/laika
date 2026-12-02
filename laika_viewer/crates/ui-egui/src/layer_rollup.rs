//! `O(N)` precomputed `LayerRollup` index for the hierarchical `Layers` panel so
//! rendering `10,000+` objects requires zero `EntityRecord` clones or `O(N²)` scans.

use laika_viewer_doc::Document;
use laika_viewer_model::{EntityId, LayerId};
use std::collections::{HashMap, HashSet};

pub(crate) struct LayerRollup {
    pub roots: Vec<LayerId>,
    pub children: HashMap<LayerId, Vec<LayerId>>,
    pub direct_rows: HashMap<LayerId, Vec<usize>>,
    pub vis_map: HashMap<LayerId, bool>,
    pub lock_map: HashMap<LayerId, bool>,
    pub sel_set: HashSet<EntityId>,
    sub_counts: HashMap<LayerId, (usize, usize, usize)>,
}

impl LayerRollup {
    pub fn build(doc: &Document) -> Self {
        let (vis_map, lock_map) = (doc.layer_visibility_map(), doc.layer_lock_map());
        let sel_set: HashSet<EntityId> = doc.selection.selected.iter().copied().collect();
        let mut children: HashMap<LayerId, Vec<LayerId>> = HashMap::with_capacity(doc.layers.len());
        let mut roots = Vec::new();
        for l in &doc.layers {
            if let Some(p) = l.parent.filter(|&pid| doc.layer(pid).is_some()) {
                children.entry(p).or_default().push(l.id);
            } else {
                roots.push(l.id);
            }
        }
        let mut direct_rows: HashMap<LayerId, Vec<usize>> =
            HashMap::with_capacity(doc.layers.len());
        let mut direct_stats: HashMap<LayerId, (usize, usize, usize)> =
            HashMap::with_capacity(doc.layers.len());
        for (idx, r) in doc.records.iter().enumerate() {
            direct_rows.entry(r.layer).or_default().push(idx);
            let e = direct_stats.entry(r.layer).or_insert((0, 0, 0));
            e.0 += 1;
            let l_lock = lock_map.get(&r.layer).copied().unwrap_or(false);
            if r.visible && !r.locked && !l_lock {
                e.1 += 1;
                if sel_set.contains(&r.id) {
                    e.2 += 1;
                }
            }
        }
        let mut sub_counts = HashMap::with_capacity(doc.layers.len());
        fn accum(
            lid: LayerId,
            depth: usize,
            children: &HashMap<LayerId, Vec<LayerId>>,
            direct: &HashMap<LayerId, (usize, usize, usize)>,
            out: &mut HashMap<LayerId, (usize, usize, usize)>,
        ) -> (usize, usize, usize) {
            if depth > 16 {
                return (0, 0, 0);
            }
            if let Some(&c) = out.get(&lid) {
                return c;
            }
            let mut s = direct.get(&lid).copied().unwrap_or((0, 0, 0));
            if let Some(ch) = children.get(&lid) {
                for &cid in ch {
                    let cs = accum(cid, depth + 1, children, direct, out);
                    s = (s.0 + cs.0, s.1 + cs.1, s.2 + cs.2);
                }
            }
            out.insert(lid, s);
            s
        }
        for &r in &roots {
            let _ = accum(r, 0, &children, &direct_stats, &mut sub_counts);
        }
        Self {
            roots,
            children,
            direct_rows,
            vis_map,
            lock_map,
            sel_set,
            sub_counts,
        }
    }

    pub fn stats(&self, lid: LayerId) -> (usize, usize, usize) {
        self.sub_counts.get(&lid).copied().unwrap_or((0, 0, 0))
    }
}
