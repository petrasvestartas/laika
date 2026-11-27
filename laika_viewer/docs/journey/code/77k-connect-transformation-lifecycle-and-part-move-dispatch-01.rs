pub enum Action {
    StreamRefresh,
    BeginTransformation(crate::transform_draft::Kind),
    Transformation {kind:crate::transform_draft::Kind,delta:laika_rs::Xform},
    PrimitiveBegin {shape:&'static crate::primitive_shape::Shape,option:usize,text:String},
    ToolSides(usize),
