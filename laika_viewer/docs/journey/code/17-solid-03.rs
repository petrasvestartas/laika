    pub fn add_box(&mut self) -> Result<ObjectId, &'static str> {
        let mut source = laika_rs::Mesh::create_box(0.8, 0.8, 0.8);
        source.transform(&laika_rs::Xform::translation(0.9, 0.0, 0.4));
        source.set_objectcolor(laika_rs::Color::new(0.65, 0.65, 0.65, 1.0));
        self.insert(Mesh::from_kernel(&source)?)
    }

    pub fn toggle_extra(&mut self) {
