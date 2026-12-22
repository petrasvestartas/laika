//! Ink bounding-box computation and block/label overlap verification (`Stage::overlaps`).

use crate::run_types::{DPrim, Stage};
use crate::tex::Shape;

impl Stage {
    /// Ink bounding box `[min_x, min_y, max_x, max_y]` of one `DPrim` in slide pixels.
    pub fn bounds(&self, p: &DPrim) -> [f32; 4] {
        match p.shape {
            Shape::Glyph { font, gid, size } => {
                let m = self.fonts.metrics(font, gid);
                [
                    p.x + m.left * size,
                    p.y - m.height * size,
                    p.x + m.right * size,
                    p.y + m.depth * size,
                ]
            }
            Shape::Rect { w, h, .. } | Shape::Image { w, h, .. } => [p.x, p.y, p.x + w, p.y + h],
            Shape::Stroke { dx, dy, .. } => [
                p.x.min(p.x + dx),
                p.y.min(p.y + dy),
                p.x.max(p.x + dx),
                p.y.max(p.y + dy),
            ],
        }
    }

    pub(crate) fn bbox(&self, prims: &[DPrim], subset: Option<&[usize]>) -> Option<[f32; 4]> {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut any = false;
        let mut take = |p: &DPrim| {
            if p.color[3] <= 0.001 && subset.is_none() {
                return;
            }
            let q = self.bounds(p);
            if q[2] - q[0] <= 0.0 && q[3] - q[1] <= 0.0 {
                return;
            }
            b = [
                b[0].min(q[0]),
                b[1].min(q[1]),
                b[2].max(q[2]),
                b[3].max(q[3]),
            ];
            any = true;
        };
        match subset {
            Some(indices) => {
                for &i in indices {
                    if let Some(prim) = prims.get(i) {
                        take(prim);
                    }
                }
            }
            None => {
                for prim in prims {
                    take(prim);
                }
            }
        }
        if any { Some(b) } else { None }
    }

    /// Pairs of overlapping 2D blocks or 3D labels (`> 1 px` intersection on both axes).
    pub fn overlaps(&self) -> Vec<(String, String)> {
        let boxes = self.item_boxes();
        let mut out = Vec::new();
        for a in 0..boxes.len() {
            for b in a + 1..boxes.len() {
                let (p, q) = (boxes[a].1, boxes[b].1);
                let ix = p[2].min(q[2]) - p[0].max(q[0]);
                let iy = p[3].min(q[3]) - p[1].max(q[1]);
                if ix > 1.0 && iy > 1.0 {
                    out.push((boxes[a].0.clone(), boxes[b].0.clone()));
                }
            }
        }
        out
    }

    /// Ink boxes of all visible 2D column blocks and 3D spatial labels.
    pub fn item_boxes(&self) -> Vec<(String, [f32; 4])> {
        let now = self.now;
        let mut boxes = Vec::new();
        for (i, o) in self.objs.iter().enumerate() {
            if !(o.block() || o.label()) {
                continue;
            }
            let prims = self.prims_of(i, now);
            if let Some(b) = self.bbox(&prims, None) {
                boxes.push((o.id.clone(), b));
            }
        }
        boxes
    }
}
