            let ink_start=sources.mesh_ink.len()as u32;
            let line_frame=matches!(&row.original,Some(laika_rs::Geometry::Plane(_)|laika_rs::Geometry::OBB(_)));
            let derived=scene.forest.derived(row.id);