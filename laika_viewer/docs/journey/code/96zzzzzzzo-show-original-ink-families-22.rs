fn original_documents(scene: &Scene) -> Vec<laika_rs::proto::Session> {
    use prost::Message;
    crate::archive::Bundle::decode(&crate::scene_archive::save(scene).unwrap())
        .unwrap()
        .documents.into_iter()
        .map(|bytes| laika_rs::proto::Session::decode(bytes.as_slice()).unwrap())
        .collect()
}
