#[derive(Clone)]
pub struct PathObject { pub id: ObjectId, pub guid: String, pub prepared: crate::chain::PreparedChain, pub model: laika_rs::Xform }

impl PathObject {
    pub fn points(&self) -> Vec<laika_rs::Point> {
        self.prepared.source.coordinates().into_iter().map(|p| self.model.transform_point(&laika_rs::Point::new(p[0], p[1], p[2]))).collect()
    }


}

#[derive(Clone)]
pub struct Scene {
    paths: Vec<PathObject>,