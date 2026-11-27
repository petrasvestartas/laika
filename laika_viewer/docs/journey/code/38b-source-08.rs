    pub fn bounds_points(&self) -> Vec<laika_rs::Point> {
        self.prepared.source.bounds_coordinates().into_iter().map(|p|
            self.model.transform_point(&laika_rs::Point::new(p[0], p[1], p[2]))).collect()
    }

    pub fn points(&self) -> Vec<laika_rs::Point> {