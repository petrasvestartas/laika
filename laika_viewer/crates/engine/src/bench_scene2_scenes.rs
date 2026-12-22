//! Benchmark scenes and device for `bench_scene2`: `240k` running-bond bricks and `10⁶`
//! one-triangle rows as instances of one definition, the timber floor, and a device with
//! timestamp queries on the adapter whose name contains `LAIKA_BENCH_ADAPTER`.

use laika_rs::{BRep, Geometry, InstanceRef, Mesh, Point, Session, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::LayerId;
use laika_viewer_render::RenderDevice;
use std::rc::Rc;

pub(crate) fn open(name: &str) -> Option<RenderDevice> {
    let inst = &laika_viewer_render::device::HEADLESS_INSTANCE;
    let adapters = pollster::block_on(inst.enumerate_adapters(wgpu::Backends::all()));
    let adapter = adapters
        .into_iter()
        .find(|a| a.get_info().name.to_lowercase().contains(name))?;
    println!("adapter: {}", adapter.get_info().name);
    let ts = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    let mut limits = wgpu::Limits::default().using_resolution(adapter.limits());
    let cap = laika_viewer_render::device::MAX_GPU_BUFFER_BYTES;
    limits.max_buffer_size = adapter.limits().max_buffer_size.min(cap);
    limits.max_storage_buffer_binding_size =
        adapter.limits().max_storage_buffer_binding_size.min(cap);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: ts,
        required_limits: limits,
        ..Default::default()
    }))
    .ok()?;
    Some(RenderDevice::from_parts(device, queue))
}

/// `groups` of instances of `def` at `places`, `10k` per group like a large import.
fn instanced(def: Geometry, places: impl Iterator<Item = [f64; 3]>) -> Document {
    let mut s = Session::new("bench");
    let def = s.add_definition(def);
    let mut group = None;
    for (i, [x, y, z]) in places.enumerate() {
        if i % 10_000 == 0 {
            group = Some(s.add_group(&format!("G{}", i / 10_000)));
        }
        let inst = InstanceRef::new(&def, Xform::identity());
        s.add_instance(inst, Xform::translation(x, y, z), group.as_ref())
            .unwrap();
    }
    let mut doc = Document::new();
    doc.load_session(s, LayerId::DEFAULT);
    doc
}

/// `20` parallel walls of `200` bricks by `60` courses in running bond, `1 m` apart.
pub(crate) fn bricks() -> Document {
    let brick = Geometry::BRep(Rc::new(BRep::create_box(215.0, 102.5, 65.0)));
    let at = (0..20 * 60 * 200).map(|i| {
        let (b, c, w) = (i % 200, (i / 200) % 60, i / 12_000);
        let shift = if c % 2 == 1 { 112.5 } else { 0.0 };
        [225.0 * b as f64 + shift, 1000.0 * w as f64, 75.0 * c as f64]
    });
    instanced(brick, at)
}

pub(crate) fn million_rows() -> Document {
    let p = |x, y, z| Point::new(x, y, z);
    let pts = vec![p(0.0, 0.0, 0.0), p(30.0, 0.0, 0.0), p(0.0, 30.0, 20.0)];
    let tri = Geometry::Mesh(Rc::new(Mesh::from_vertices_and_faces(
        pts,
        vec![vec![0, 1, 2]],
    )));
    instanced(
        tri,
        (0..1_000_000).map(|i| [50.0 * (i % 1000) as f64, 50.0 * (i / 1000) as f64, 0.0]),
    )
}

pub(crate) fn floor() -> Document {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/scenes/view_floor.pb"
    );
    let bytes = std::fs::read(path).unwrap();
    let mut doc = Document::new();
    doc.load_session(
        laika_viewer_io::decode_session_pb(&bytes).unwrap(),
        LayerId::DEFAULT,
    );
    doc
}
