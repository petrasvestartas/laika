fn actual_feature_point_disc_uses_original_owner_and_production_physical_diameter() {
    let mut scene = Scene::empty();
    let mut element = laika_rs::Element::new("feature dot");
    element.set_geometry(laika_rs::Mesh::create_box(0.2, 0.2, 0.2));
    let mut dot = laika_rs::Polyline::new(vec![laika_rs::Point::new(0.5, 0.4, 0.2), laika_rs::Point::new(0.5, 0.4, 0.2)]);
    dot.linecolor = laika_rs::Color::new(0.9, 0.1, 0.1, 1.);
    element.add_feature(laika_rs::element::ElementFeature::new("drill", -1, vec![dot], "dot"));
    let original = Rc::new(element);
    let owner = crate::element_original::insert(&mut scene, original.clone()).unwrap();
    crate::feature_display::append(&mut scene, owner, &laika_rs::Session::new("dot"), &original).unwrap();
    assert_eq!(scene.points().len(), 1);
    let mut renderer = renderer(&scene);
    for density in [1., 2.] {
        renderer.resize(Viewport {width: 320, height: 240});
        renderer.set_density(density);
        let image = colour_pixels(&mut renderer);
        let pixels: Vec<_> = image.chunks_exact(4).enumerate().filter_map(|(index, pixel)| {
            let (x, y) = (index % 320, index / 320);
            (x > 210 && (40..105).contains(&y) && u16::from(pixel[0]) > 2 * u16::from(pixel[1])
                && u16::from(pixel[0]) > 2 * u16::from(pixel[2])).then_some((x, y))
        }).collect();
        assert!(!pixels.is_empty());
        for axis in [0, 1] {
            let values: Vec<_> = pixels.iter().map(|&(x, y)| if axis == 0 { x } else { y }).collect();
            let span = values.iter().max().unwrap() - values.iter().min().unwrap() + 1;
            assert!((span as f32 - 12.).abs() <= 1., "DPR {density}, axis {axis}, physical span {span}");
        }
        // Picking searches the already-taught six-CSS-pixel neighbourhood around the disc.
        for (offset, expected) in [(0., Some([owner.value(), crate::sub_id::OBJECT_INK])), (5., Some([owner.value(), crate::sub_id::OBJECT_INK])), (13., None)] {
            renderer.request_pick([0.5 + 2. * offset * density / 320., 0.4], identity()).unwrap();
            let pixel=finish(&mut renderer);
            assert_eq!(pixel, expected, "DPR {density}, CSS offset {offset}");
            if let Some(pixel)=pixel {assert_eq!(renderer.resolve_pick(&scene,pixel),Some(crate::pick_sources::Target{owner,part:crate::pick_sources::Part::Object}));}
        }
    }
}
