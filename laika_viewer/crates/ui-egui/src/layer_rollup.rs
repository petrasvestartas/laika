//! `O(N)` precomputed `LayerRollup` index and `LayerStats` counters for the hierarchical
//! `Layers` panel so rendering `10,000+` objects requires zero `EntityRecord` clones.

use laika_viewer_doc::Document;
use laika_viewer_geometry::laika_rs::Geometry;
use laika_viewer_model::{EntityId, LayerId};
use std::collections::{HashMap, HashSet};

/// Subtree entity counts (`total`, `selectable`, `selected`) for a `LayerId`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LayerStats {
    pub total: usize,
    pub selectable: usize,
    pub selected: usize,
}

pub(crate) struct LayerRollup {
    pub roots: Vec<LayerId>,
    pub children: HashMap<LayerId, Vec<LayerId>>,
    pub direct_rows: HashMap<LayerId, Vec<usize>>,
    pub vis_map: HashMap<LayerId, bool>,
    pub lock_map: HashMap<LayerId, bool>,
    pub sel_set: HashSet<EntityId>,
    pub has_element_features: bool,
    sub_counts: HashMap<LayerId, LayerStats>,
}

/// Whether any `Element` carries feature outlines, so the panel offers the switch only then.
fn has_element_features(doc: &Document) -> bool {
    for record in &doc.records {
        if let Some(Geometry::Element(element)) = doc.session.get_object(&record.guid)
            && !element.features.is_empty()
        {
            return true;
        }
    }
    false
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
        let mut direct_stats: HashMap<LayerId, LayerStats> =
            HashMap::with_capacity(doc.layers.len());
        for (idx, r) in doc.records.iter().enumerate() {
            direct_rows.entry(r.layer).or_default().push(idx);
            let st = direct_stats.entry(r.layer).or_default();
            st.total += 1;
            let l_lock = lock_map.get(&r.layer).copied().unwrap_or(false);
            if r.visible && !r.locked && !l_lock {
                st.selectable += 1;
                if sel_set.contains(&r.id) {
                    st.selected += 1;
                }
            }
        }
        let mut sub_counts = HashMap::with_capacity(doc.layers.len());
        fn accum(
            lid: LayerId,
            depth: usize,
            children: &HashMap<LayerId, Vec<LayerId>>,
            direct: &HashMap<LayerId, LayerStats>,
            out: &mut HashMap<LayerId, LayerStats>,
        ) -> LayerStats {
            if depth > 16 {
                return LayerStats::default();
            }
            if let Some(&c) = out.get(&lid) {
                return c;
            }
            let mut s = direct.get(&lid).copied().unwrap_or_default();
            if let Some(ch) = children.get(&lid) {
                for &cid in ch {
                    let cs = accum(cid, depth + 1, children, direct, out);
                    s.total += cs.total;
                    s.selectable += cs.selectable;
                    s.selected += cs.selected;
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
            has_element_features: has_element_features(doc),
            sub_counts,
        }
    }

    pub fn stats(&self, lid: LayerId) -> LayerStats {
        self.sub_counts.get(&lid).copied().unwrap_or_default()
    }
}
