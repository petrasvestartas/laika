//! `Viewer` geometry builders, layer management, transforms, and camera/display setters.

use crate::prelude::ViewPreset;
use crate::viewer::Viewer;
use laika_rs::{
    BRep, Line, Mesh, NurbsCurve, NurbsSurface, Point, PointCloud, Polyline, Vector, Xform,
};
use laika_viewer_doc::{
    CLIPPING_PLANE_NAME, ClipMode, MAX_CLIP_PLANES, clip_plane_from_mode, is_clipping_plane_name,
};
use laika_viewer_geometry::{Gizmo, StandardView};
use laika_viewer_model::{EntityId, Error, Result, Rgba8, ensure_bounded_mm as bmm, ensure_finite};
use laika_viewer_render::DisplayStyle;

fn pos_mm(v: f64, name: &str) -> Result<f64> {
    ensure_finite(v, name)?;
    if v <= 0.0 || v > 1.0e8 {
        return Err(Error::out_of_bounds(format!(
            "`{name}` must be in (0, 1e8] mm"
        )));
    }
    Ok(v)
}

impl Viewer {
    fn place_brep(&mut self, brep: BRep, name: &str, xyz: [f64; 3]) -> Result<EntityId> {
        self.doc.run_atomic(|doc| {
            let id = doc.add_brep(brep, name)?;
            if xyz != [0.0; 3] {
                doc.transform_entities(&[id], &Xform::translation(xyz[0], xyz[1], xyz[2]));
            }
            Ok(id)
        })
    }

    pub fn add_box(&mut self, origin_mm: [f64; 3], size_mm: [f64; 3]) -> Result<EntityId> {
        let o = bmm(origin_mm, "origin_mm")?;
        let (dx, dy, dz) = (
            pos_mm(size_mm[0], "dx")?,
            pos_mm(size_mm[1], "dy")?,
            pos_mm(size_mm[2], "dz")?,
        );
        self.place_brep(
            BRep::create_box(dx, dy, dz),
            "Box",
            [o[0], o[1], o[2] + dz * 0.5],
        )
    }

    pub fn add_sphere(&mut self, center_mm: [f64; 3], radius_mm: f64) -> Result<EntityId> {
        let (c, r) = (bmm(center_mm, "center_mm")?, pos_mm(radius_mm, "radius")?);
        self.place_brep(BRep::create_sphere(r), "Sphere", c)
    }

    pub fn add_cylinder(
        &mut self,
        origin_mm: [f64; 3],
        radius_mm: f64,
        height_mm: f64,
    ) -> Result<EntityId> {
        let (o, r, h) = (
            bmm(origin_mm, "origin_mm")?,
            pos_mm(radius_mm, "radius")?,
            pos_mm(height_mm, "height")?,
        );
        self.place_brep(BRep::create_cylinder(r, h), "Cylinder", o)
    }

    pub fn add_line(&mut self, p0_mm: [f64; 3], p1_mm: [f64; 3]) -> Result<EntityId> {
        let (a, b) = (bmm(p0_mm, "p0_mm")?, bmm(p1_mm, "p1_mm")?);
        self.doc.snapshot_for_undo();
        Ok(self
            .doc
            .add_line(Line::new(a[0], a[1], a[2], b[0], b[1], b[2]), "Line"))
    }

    pub fn add_polyline(&mut self, pts_mm: &[[f64; 3]]) -> Result<EntityId> {
        if pts_mm.len() < 2 {
            return Err(Error::invalid("polyline requires >= 2 points"));
        }
        let mut coords = Vec::with_capacity(pts_mm.len() * 3);
        for &p in pts_mm {
            coords.extend_from_slice(&bmm(p, "polyline_pt")?);
        }
        self.doc
            .run_atomic(|doc| doc.add_polyline(Polyline::from_coords(coords), "Polyline"))
    }

    pub fn add_mesh(&mut self, mesh: Mesh, name: &str) -> Result<EntityId> {
        self.doc.run_atomic(|doc| doc.add_mesh(mesh, name))
    }
    pub fn add_brep(&mut self, brep: BRep, name: &str) -> Result<EntityId> {
        self.doc.run_atomic(|doc| doc.add_brep(brep, name))
    }
    pub fn add_nurbs_curve(&mut self, curve: NurbsCurve, name: &str) -> Result<EntityId> {
        self.doc.run_atomic(|doc| doc.add_nurbs_curve(curve, name))
    }
    pub fn add_nurbs_surface(&mut self, srf: NurbsSurface, name: &str) -> Result<EntityId> {
        self.doc.run_atomic(|doc| doc.add_nurbs_surface(srf, name))
    }
    pub fn add_point_cloud(&mut self, cloud: PointCloud, name: &str) -> Result<EntityId> {
        self.doc.run_atomic(|doc| doc.add_point_cloud(cloud, name))
    }

    pub fn add_text(&mut self, origin_mm: [f64; 3], text: &str, size_pt: f32) -> Result<EntityId> {
        let (o, trimmed) = (bmm(origin_mm, "origin_mm")?, text.trim());
        if trimmed.is_empty() || trimmed.len() > 2_048 {
            return Err(Error::invalid("text must be 1..=2048 non-whitespace bytes"));
        }
        self.doc.snapshot_for_undo();
        let id = self.doc.add_point(Point::new(o[0], o[1], o[2]), "Text");
        if let Some(rec) = self.doc.record_mut(id) {
            (rec.text, rec.text_size_pt) =
                (Some(trimmed.to_owned()), Some(size_pt.clamp(6.0, 96.0)));
        }
        self.doc.bump_revision();
        Ok(id)
    }

    pub fn transform(&mut self, ids: &[EntityId], xform: &Xform) -> usize {
        self.doc.snapshot_for_undo();
        self.doc.transform_entities(ids, xform)
    }

    pub fn translate(&mut self, ids: &[EntityId], delta_mm: [f64; 3]) -> Result<usize> {
        let d = bmm(delta_mm, "delta_mm")?;
        Ok(self.transform(ids, &Xform::translation(d[0], d[1], d[2])))
    }

    pub fn rotate_axis_deg(
        &mut self,
        ids: &[EntityId],
        axis: [f64; 3],
        angle_deg: f64,
    ) -> Result<usize> {
        ensure_finite(angle_deg, "angle_deg")?;
        let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        if !len.is_finite() || len <= 1.0e-9 {
            return Err(Error::invalid("rotation `axis` cannot be zero"));
        }
        let unit = Vector::new(axis[0] / len, axis[1] / len, axis[2] / len);
        let rot = Xform::rotation(&unit, angle_deg.to_radians(), false);
        Ok(self.transform(ids, &Gizmo::centred_about(&rot, &self.ids_pivot(ids))))
    }

    pub fn scale_uniform(&mut self, ids: &[EntityId], factor: f64) -> Result<usize> {
        ensure_finite(factor, "factor")?;
        if !(1.0e-4..=1.0e4).contains(&factor) {
            return Err(Error::out_of_bounds("scale `factor` in [1e-4, 1e4]"));
        }
        let s = Xform::scale_xyz(factor, factor, factor);
        Ok(self.transform(ids, &Gizmo::centred_about(&s, &self.ids_pivot(ids))))
    }

    fn ids_pivot(&self, ids: &[EntityId]) -> Point {
        for &id in ids {
            if let Some(bounds) = self.doc.entity_world_bounds(id) {
                return bounds.center();
            }
        }
        Point::new(0.0, 0.0, 0.0)
    }

    pub fn set_color(&mut self, ids: &[EntityId], rgba: Rgba8) -> usize {
        self.doc.snapshot_for_undo();
        let mut done = Vec::new();
        for &id in ids {
            if !self.doc.is_entity_locked(id)
                && let Some(rec) = self.doc.record_mut(id)
            {
                rec.face_color = Some([rgba.r, rgba.g, rgba.b, rgba.a]);
                done.push(id);
            }
        }
        if !done.is_empty() {
            self.doc
                .touch_entities(laika_viewer_doc::RowChange::Colour, &done);
        }
        done.len()
    }

    pub fn set_view(&mut self, preset: impl Into<ViewPreset>) -> Result<()> {
        let sv = match preset.into() {
            ViewPreset::Standard(v) => v,
            ViewPreset::Named(raw) => match raw.trim().to_ascii_lowercase().as_str() {
                "iso" | "isometric" => StandardView::Isometric,
                "top" => StandardView::Top,
                "front" => StandardView::Front,
                "right" | "side" => StandardView::Right,
                "back" => StandardView::Back,
                "left" => StandardView::Left,
                "bottom" => {
                    self.doc.camera.set_standard_view(StandardView::Top);
                    (self.doc.camera.yaw_rad, self.doc.camera.pitch_rad) =
                        (-core::f64::consts::FRAC_PI_2, -1.560);
                    return Ok(());
                }
                other => return Err(Error::invalid(format!("unknown view preset `{other}`"))),
            },
        };
        self.doc.camera.set_standard_view(sv);
        Ok(())
    }

    pub fn fit_view(&mut self, aspect: f64) -> Result<()> {
        ensure_finite(aspect, "aspect")?;
        let b = self
            .bounds()
            .ok_or_else(|| Error::invalid("cannot fit an empty scene"))?;
        self.doc.camera.fit_bounds(&b, aspect.max(0.1))
    }

    pub fn set_orthographic(&mut self, enabled: bool) {
        self.doc.camera.orthographic = enabled;
    }
    pub fn set_style(&mut self, style: DisplayStyle) {
        self.doc.display.style = style;
    }
    pub fn set_arctic(&mut self, enabled: bool) {
        self.doc.display.style = if enabled {
            DisplayStyle::Arctic
        } else {
            DisplayStyle::ShadedEdges
        };
    }
    pub fn set_edl(&mut self, strength: f32) -> Result<()> {
        ensure_finite(f64::from(strength), "edl_strength")?;
        self.doc.display.edl_strength = strength.clamp(0.0, 2.0);
        Ok(())
    }
    pub fn set_section_z(&mut self, z_mm: Option<f64>) -> Result<()> {
        if let Some(z) = z_mm {
            ensure_finite(z, "z_mm")?;
        }
        self.doc.display.section_plane = z_mm.map(|z| [0.0, 0.0, -1.0, z]);
        Ok(())
    }

    pub fn add_clip_plane(&mut self, origin_mm: [f64; 3], normal: [f64; 3]) -> Result<EntityId> {
        if self.doc.display.clip_count >= MAX_CLIP_PLANES {
            return Err(Error::out_of_bounds("at most 6 clipping planes active"));
        }
        let (o, n) = (bmm(origin_mm, "origin_mm")?, bmm(normal, "normal")?);
        let half = self
            .bounds()
            .map_or(300.0, |b| (b.diagonal() * 0.325).max(300.0));
        let (pl, _) = clip_plane_from_mode(
            ClipMode::Normal,
            &[o, [o[0] - n[0], o[1] - n[1], o[2] - n[2]]],
            half,
        )?;
        self.doc.snapshot_for_undo();
        let id = self.doc.add_plane(pl, CLIPPING_PLANE_NAME);
        self.doc.display.clip_enabled = true;
        Ok(id)
    }

    pub fn clear_clip_planes(&mut self) -> usize {
        let mut ids: Vec<EntityId> = Vec::new();
        for rec in &self.doc.records {
            if is_clipping_plane_name(&rec.name) {
                ids.push(rec.id);
            }
        }
        if ids.is_empty() {
            return 0;
        }
        self.doc.snapshot_for_undo();
        let n = self.doc.delete_entities(&ids);
        self.doc.sync_clipping_planes();
        n
    }
}
