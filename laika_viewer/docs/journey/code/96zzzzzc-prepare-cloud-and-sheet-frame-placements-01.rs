pub fn placed(place:&laika_rs::Xform,anchor:[f64;3])->laika_rs::Xform {
 let mut local=place.clone();for i in 0..3 {local.m[12+i]-=anchor[i];}local
}
#[derive(Default)]