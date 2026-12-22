//! Single-undo / `Esc`-cancellable 3D Gumball drag session (`GizmoDragSession`) with
//! register `[f64; 3]` affine math (`0` `Point::new` allocations).

use laika_viewer_doc::Document;
use laika_viewer_geometry::{Gizmo, GizmoDrag, GizmoHandle, RayMm, laika_rs::Xform};
use laika_viewer_model::{CopyRef, EntityId};

#[inline]
pub(crate) fn xform_point3(xf: &Xform, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let m = &xf.m;
    [
        m[0] * x + m[4] * y + m[8] * z + m[12],
        m[1] * x + m[5] * y + m[9] * z + m[13],
        m[2] * x + m[6] * y + m[10] * z + m[14],
    ]
}

/// Active Gumball drag from pre-drag transforms: the first and final poses are undo-recorded, the
/// frames between are undo-free previews, so one undo step replays a whole drag.
pub struct GizmoDragSession {
    pub drag: GizmoDrag,
    pub initial_xforms: Vec<(EntityId, Xform)>,
    /// Selected instance-array copies and their pre-drag transforms.
    pub initial_copies: Vec<(CopyRef, [f64; 16])>,
    pub last_delta: Option<Xform>,
    pub initial_custom_pivot: Option<[f64; 3]>,
    pub undo_pushed: bool,
}

impl GizmoDragSession {
    pub fn begin(
        doc: &Document,
        gizmo: &Gizmo,
        handle: GizmoHandle,
        ray: RayMm,
        vh: f64,
    ) -> Option<Self> {
        let drag = gizmo.begin_drag(handle, ray, gizmo.mm_per_px(&doc.camera, vh))?;
        let mut initial_xforms = Vec::new();
        for &id in &doc.selection.selected {
            if let Some(rec) = doc.record(id)
                && !doc.is_layer_locked(rec.layer)
            {
                initial_xforms.push((rec.id, doc.session.xform(&rec.guid)));
            }
        }
        let mut initial_copies = Vec::new();
        for &copy in &doc.selection.copies {
            if let Some(array) = doc.instance_array(copy.entity)
                && let Some(xform) = array.xform(copy.index as usize)
            {
                initial_copies.push((copy, *xform));
            }
        }
        if initial_xforms.is_empty() && initial_copies.is_empty() {
            return None;
        }
        Some(Self {
            drag,
            initial_xforms,
            initial_copies,
            last_delta: None,
            initial_custom_pivot: doc.gizmo.custom_pivot_mm,
            undo_pushed: false,
        })
    }

    pub fn update(&mut self, doc: &mut Document, ray: RayMm, snap_shift: bool) -> bool {
        let Some(delta) = self.drag.update_delta(ray, snap_shift) else {
            return false;
        };
        if !self.undo_pushed {
            doc.snapshot_for_undo();
        }
        self.place(doc, &delta, !self.undo_pushed);
        self.undo_pushed = true;
        self.last_delta = Some(delta.clone());
        if let Some(p) = self.initial_custom_pivot
            && matches!(
                self.drag.handle,
                GizmoHandle::Translate(_) | GizmoHandle::TranslatePlane(_)
            )
        {
            doc.gizmo.custom_pivot_mm = Some(xform_point3(&delta, p));
        }
        true
    }

    fn place(&self, doc: &mut Document, delta: &Xform, record: bool) {
        let bases = self.initial_xforms.iter().map(|(id, xf)| (*id, xf));
        doc.place_xforms(delta, bases, record);
        doc.place_copies(delta, &self.initial_copies);
    }

    /// Record the final pose so redo replays the whole drag, not only its first frame.
    pub fn finish(self, doc: &mut Document) {
        if let Some(delta) = &self.last_delta {
            self.place(doc, delta, true);
        }
    }

    pub fn cancel(self, doc: &mut Document) {
        if self.undo_pushed {
            let _ = doc.cancel_last_undo();
        } else {
            self.place(doc, &Xform::identity(), false);
            doc.gizmo.custom_pivot_mm = self.initial_custom_pivot;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::{GizmoAxis, laika_rs::BRep};

    #[test]
    fn multi_step_gizmo_drag_records_one_undo_and_esc_cancel_restores_cleanly() {
        let mut doc = Document::new();
        let id = doc
            .add_brep(BRep::create_box(100.0, 100.0, 100.0), "Blk")
            .unwrap();
        doc.selection.select_single(id, None);
        doc.camera.orthographic = true;
        let (g, dn, tx) = (
            doc.active_gizmo().unwrap(),
            [0.0, 0.0, -1.0],
            GizmoHandle::Translate(GizmoAxis::X),
        );
        let mut s = GizmoDragSession::begin(&doc, &g, tx, ([40.0, 0.0, 500.0], dn), 720.0).unwrap();
        for step in 1..=10 {
            assert!(s.update(
                &mut doc,
                ([40.0 + f64::from(step) * 5.0, 0.0, 500.0], dn),
                false
            ));
        }
        assert!((doc.active_gizmo().unwrap().origin_mm[0] - 50.0).abs() < 1e-6);
        s.finish(&mut doc);
        assert!(doc.undo().unwrap() && doc.active_gizmo().unwrap().origin_mm[0].abs() < 1e-6);
        assert!(
            doc.redo().unwrap() && (doc.active_gizmo().unwrap().origin_mm[0] - 50.0).abs() < 1e-6
        );
        assert!(doc.undo().unwrap());
        assert!(!doc.undo().unwrap());
        let (g2, ty) = (
            doc.active_gizmo().unwrap(),
            GizmoHandle::Translate(GizmoAxis::Y),
        );
        let mut esc =
            GizmoDragSession::begin(&doc, &g2, ty, ([0.0, 40.0, 500.0], dn), 720.0).unwrap();
        esc.update(&mut doc, ([0.0, 125.0, 500.0], dn), false);
        esc.cancel(&mut doc);
        assert!(doc.active_gizmo().unwrap().origin_mm[1].abs() < 1e-6 && !doc.undo().unwrap());
    }
}
