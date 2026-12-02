//! Single-undo / `Esc`-cancellable 3D Gumball drag session (`GizmoDragSession`) with
//! register `[f64; 3]` affine math (`0` `Point::new` allocations).

use laika_viewer_doc::Document;
use laika_viewer_geometry::{Gizmo, GizmoDrag, GizmoHandle, RayMm, laika_rs::Xform};

#[inline]
pub(crate) fn xform_point3(xf: &Xform, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let m = &xf.m;
    [
        m[0] * x + m[4] * y + m[8] * z + m[12],
        m[1] * x + m[5] * y + m[9] * z + m[13],
        m[2] * x + m[6] * y + m[10] * z + m[14],
    ]
}

/// Active Gumball drag capturing pre-drag entity transforms so N frames record 1 undo step without drift.
pub struct GizmoDragSession {
    pub drag: GizmoDrag,
    pub initial_xforms: Vec<(String, Xform)>,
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
        let initial_xforms: Vec<(String, Xform)> = doc
            .selection
            .selected
            .iter()
            .filter_map(|&id| doc.record(id))
            .filter(|rec| !doc.is_layer_locked(rec.layer))
            .map(|rec| (rec.guid.clone(), doc.session.xform(&rec.guid)))
            .collect();
        (!initial_xforms.is_empty()).then_some(Self {
            drag,
            initial_xforms,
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
            self.undo_pushed = true;
        }
        for (guid, base_xf) in &self.initial_xforms {
            doc.session.set_xform(guid, &delta * base_xf);
        }
        if let Some(p) = self.initial_custom_pivot
            && matches!(
                self.drag.handle,
                GizmoHandle::Translate(_) | GizmoHandle::TranslatePlane(_)
            )
        {
            doc.gizmo.custom_pivot_mm = Some(xform_point3(&delta, p));
        }
        doc.bump_instance_revision();
        true
    }

    pub fn cancel(self, doc: &mut Document) {
        if self.undo_pushed {
            let _ = doc.cancel_last_undo();
        } else {
            for (guid, base_xf) in self.initial_xforms {
                doc.session.set_xform(&guid, base_xf);
            }
            doc.gizmo.custom_pivot_mm = self.initial_custom_pivot;
            doc.bump_instance_revision();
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
        assert!(doc.undo().unwrap() && doc.active_gizmo().unwrap().origin_mm[0].abs() < 1e-6);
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
