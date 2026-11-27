(matches!(source.document.lookup.get(guid), Some(laika_rs::Geometry::Element(_)))
            || candidate.instances.contains_key(id)).then_some(*id))