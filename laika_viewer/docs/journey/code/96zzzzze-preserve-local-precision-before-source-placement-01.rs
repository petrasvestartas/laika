    pub fn endpoints(&self)->[laika_rs::Point;2] {self.endpoints_at([0.;3])}
    pub fn endpoints_at(&self,anchor:[f64;3])->[laika_rs::Point;2] {