//! Instance-array benchmark: `LAIKA_BENCH_COPIES` thousand one-triangle copies as plain session
//! instances or as one array (load, packet build, resident memory, select and move one copy),
//! and a layer toggle at `LAIKA_BENCH_ROWS` thousand rows with and without the layer row index.
//! Run each test in its own process so the memory numbers stay apart:
//! `CARGO_PROFILE_DEV_OPT_LEVEL=2 LAIKA_BENCH_COPIES=100,1000 cargo xtest -p laika-viewer-doc --
//! --ignored --nocapture --exact array_bench::plain_copies_benchmark` (then `array_copies_…`,
//! `layer_toggle_benchmark`).

use crate::Document;
use crate::dirty_bench::scene as layered_scene;
use laika_rs::{Geometry, InstanceRef, Mesh, Point, Session, Xform};
use laika_viewer_model::{CopyRef, EntityId, LayerId};
use std::rc::Rc;
use std::time::Instant;

const FRAMES: usize = 30;

fn triangle() -> Geometry {
    let p = |x, y, z| Point::new(x, y, z);
    let pts = vec![p(0.0, 0.0, 0.0), p(30.0, 0.0, 0.0), p(0.0, 30.0, 20.0)];
    Geometry::Mesh(Rc::new(Mesh::from_vertices_and_faces(
        pts,
        vec![vec![0, 1, 2]],
    )))
}

fn grid(n: usize) -> impl Iterator<Item = Xform> {
    let side = (n as f64).sqrt().ceil() as usize;
    (0..n).map(move |i| Xform::translation((i % side) as f64 * 50.0, (i / side) as f64 * 50.0, 0.0))
}

fn plain(n: usize) -> Document {
    let mut s = Session::new("bench");
    let def = s.add_definition(triangle());
    for at in grid(n) {
        let _ = s.add_instance(InstanceRef::new(&def, Xform::identity()), at, None);
    }
    let mut doc = Document::new();
    doc.load_session(s, LayerId::DEFAULT);
    doc
}

fn array(n: usize) -> Document {
    let mut doc = Document::new();
    let copies = grid(n).map(|x| x.m).collect();
    let _ = doc.add_instance_array_from(triangle(), copies, "bench", LayerId::DEFAULT);
    doc
}

/// Resident set size in MiB (`/proc/self/statm`, 4 KiB pages).
fn rss_mib() -> f64 {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let resident = statm.split_whitespace().nth(1).unwrap_or_default();
    let pages: f64 = resident.parse().unwrap_or(0.0);
    pages * 4096.0 / (1024.0 * 1024.0)
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn sizes(var: &str) -> Vec<usize> {
    let raw = std::env::var(var).unwrap_or_else(|_| "100".into());
    let mut counts = Vec::new();
    for word in raw.split(',') {
        if let Ok(thousands) = word.trim().parse::<usize>() {
            counts.push(thousands * 1_000);
        }
    }
    counts
}

/// Median milliseconds of `edit` plus the packet refresh it needs, over `FRAMES` edits.
fn timed(doc: &mut Document, mut edit: impl FnMut(&mut Document, usize)) -> f64 {
    let mut pkt = doc.build_scene_packet().map(|p| p.0).unwrap_or_default();
    let mut out = Vec::new();
    for f in 0..FRAMES {
        let t = Instant::now();
        edit(doc, f);
        if !doc.refresh_packet_instances(&mut pkt) {
            pkt = doc.build_scene_packet().map(|p| p.0).unwrap_or_default();
        }
        out.push(ms(t));
    }
    median(out)
}

type Edit = fn(&mut Document, usize);

fn run(kind: &str, build: fn(usize) -> Document, select: Edit, mv: Edit) {
    println!(
        "| {kind} | copies | load ms | packet ms | doc MiB | packet MiB | select ms | move ms |"
    );
    for n in sizes("LAIKA_BENCH_COPIES") {
        let (r0, t) = (rss_mib(), Instant::now());
        let mut doc = build(n);
        let (load, r1, t) = (ms(t), rss_mib(), Instant::now());
        let pkt = doc.build_scene_packet().map(|p| p.0).unwrap_or_default();
        let (sync, r2) = (ms(t), rss_mib());
        drop(pkt);
        let (sel, mov) = (timed(&mut doc, select), timed(&mut doc, mv));
        let (dm, pm) = (r1 - r0, r2 - r1);
        println!(
            "| {kind} | {n} | {load:.0} | {sync:.0} | {dm:.0} | {pm:.0} | {sel:.3} | {mov:.3} |"
        );
    }
}

fn copy(doc: &Document) -> CopyRef {
    let (entity, a) = doc
        .instance_arrays()
        .next()
        .map_or((EntityId(0), 0), |(id, a)| (id, a.len()));
    CopyRef {
        entity,
        index: (a / 3) as u32,
    }
}

#[test]
#[ignore = "benchmark: run with --ignored --nocapture"]
fn plain_copies_benchmark() {
    let select: Edit = |d, _| {
        let id = d.records[d.records.len() / 3].id;
        d.selection.toggle(id);
        d.touch_flags();
    };
    let mv: Edit = |d, f| {
        let rec = &d.records[d.records.len() / 3];
        let (id, base) = (rec.id, d.session.xform(&rec.guid));
        let delta = Xform::translation(if f % 2 == 0 { 7.0 } else { -7.0 }, 0.0, 0.0);
        d.place_xforms(&delta, [(id, &base)], false);
    };
    run("plain", plain, select, mv);
}

#[test]
#[ignore = "benchmark: run with --ignored --nocapture"]
fn array_copies_benchmark() {
    let select: Edit = |d, _| {
        let c = copy(d);
        d.selection.toggle_copy(c);
        d.touch_flags();
    };
    let mv: Edit = |d, f| {
        let c = copy(d);
        let _ = d.set_copy_xform(c, Xform::translation(f as f64 * 7.0, 0.0, 0.0).m);
    };
    run("array", array, select, mv);
}

#[test]
#[ignore = "benchmark: run with --ignored --nocapture"]
fn layer_toggle_benchmark() {
    println!("| rows | layer toggle, record scan ms | layer toggle, layer index ms |");
    for n in sizes("LAIKA_BENCH_ROWS") {
        let (mut doc, _) = layered_scene(n);
        let toggle: Edit = |d, _| {
            let layer = d.records[d.records.len() / 2].layer;
            if let Some(l) = d.layer_mut(layer) {
                l.visible = !l.visible;
            }
            d.touch_flags();
        };
        doc.arrays.layer_rows.borrow_mut().off = true;
        let scan = timed(&mut doc, toggle);
        doc.arrays.layer_rows.borrow_mut().off = false;
        let index = timed(&mut doc, toggle);
        println!("| {n} | {scan:.3} | {index:.3} |");
    }
}
