//! Ergonomic end-user prelude re-exporting `Viewer`, `ViewPreset`, `Document`,
//! `CommandOutput`, camera/display types, IDs, errors, and `laika_rs` geometry types.

pub use crate::viewer::Viewer;
pub use laika_rs::{
    AABB, BRep, Element, Geometry, Line, Mesh, NurbsCurve, NurbsSurface, Plane, Point, PointCloud,
    Polyline, Session, Vector, Xform,
};
pub use laika_viewer_doc::{Document, EntityRecord, Layer, SelectionMode};
pub use laika_viewer_engine::CommandOutput;
pub use laika_viewer_geometry::{CPlane, OrbitCamera, StandardView};
pub use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8, ThemeTokens};
pub use laika_viewer_render::{DisplayStyle, PickHit};

/// Camera orientation preset accepted by [`Viewer::set_view`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewPreset {
    Standard(StandardView),
    Named(String),
}

impl From<StandardView> for ViewPreset {
    fn from(v: StandardView) -> Self {
        Self::Standard(v)
    }
}

impl From<&str> for ViewPreset {
    fn from(s: &str) -> Self {
        Self::Named(s.to_owned())
    }
}

impl From<String> for ViewPreset {
    fn from(s: String) -> Self {
        Self::Named(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewer_workflow_roundtrips_laika_obj_undo_clipping_and_ray_pick() {
        let mut v = Viewer::new();
        let lid = v.add_layer("Solids", Rgba8::rgb(200, 170, 130), None);
        v.set_active_layer(lid).unwrap();
        let b = v.add_box([0.0, 0.0, 0.0], [200.0, 160.0, 120.0]).unwrap();
        assert_eq!(v.set_color(&[b], Rgba8::rgb(180, 90, 60)), 1);
        v.set_view(StandardView::Isometric).unwrap();
        v.fit_view(16.0 / 9.0).unwrap();
        assert_eq!(v.pick_screen(640.0, 360.0, [1280, 720]).unwrap(), Some(b));
        assert!(v.to_obj().contains("v "));
        let archive = v.to_laika_bytes().unwrap();
        let reopened = Viewer::from_bytes("beam.laika", &archive).unwrap();
        assert_eq!(reopened.entities().len(), 1);
        let cp = v
            .add_clip_plane([0.0, 0.0, 60.0], [0.0, 0.0, -1.0])
            .unwrap();
        assert!(v.geometry(cp).is_some());
        assert_eq!(v.clear_clip_planes(), 1);
        assert!(v.undo().unwrap() && v.redo().unwrap());
    }
}
