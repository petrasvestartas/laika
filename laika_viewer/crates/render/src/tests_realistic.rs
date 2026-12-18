use crate::composer::FrameComposer;
use crate::device::{DisplayStyle, RenderDevice, RenderOptions};
use crate::packet::ScenePacket;
use crate::pick::map_buffer_sync;
use crate::shadow_map::{KEY_LIGHT_DIR, fit_light_frustum};
use crate::snapshot::{create_depth_texture, create_tex_2d, render_scene_with_options};
use laika_viewer_geometry::laika_rs::{BRep, Geometry};
use laika_viewer_geometry::{CPlane, OrbitCamera, StandardView};
use laika_viewer_mesh::{ExtractLimits, InstanceRow, extract_geometry};
use laika_viewer_model::{Rgba8, ThemeTokens};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

const W: u32 = 640;
const H: u32 = 360;

/// One opaque solid row placed at `at` (`mm`).
fn solid(brep: BRep, rgba: [f32; 4], at: [f64; 3]) -> ScenePacket {
    let g = Geometry::BRep(Rc::new(brep));
    let b = extract_geometry(&g, 0, rgba, [0.1; 4], ExtractLimits::default()).unwrap();
    ScenePacket {
        revision: 1,
        geom_revision: 1,
        vertices: b.vertices,
        indices: b.indices,
        instances: vec![InstanceRow::default()],
        world_translations_mm: vec![at],
        ..ScenePacket::default()
    }
}

fn cube(side: f64) -> ScenePacket {
    let brep = BRep::create_box(side, side, side);
    solid(brep, [0.84, 0.72, 0.56, 1.0], [0.0, 0.0, 0.5 * side])
}

/// Orthographic camera on `target` (`mm`); returns it with its millimetres per pixel.
fn ortho(view: StandardView, yaw_rad: Option<f64>, target: [f64; 3]) -> (OrbitCamera, f64) {
    let mut cam = OrbitCamera::default();
    cam.set_standard_view(view);
    cam.yaw_rad = yaw_rad.unwrap_or(cam.yaw_rad);
    (cam.target_m, cam.distance_m, cam.orthographic) = (target.map(|c| c * 1.0e-3), 3.0, true);
    let mm_per_px = cam.ortho_half_height_mm() / f64::from(H / 2);
    (cam, mm_per_px)
}

fn options(style: DisplayStyle) -> RenderOptions {
    RenderOptions {
        style,
        show_grid: false,
        ground_shadow: false,
        ..RenderOptions::default()
    }
}

/// One device shared by these tests, one test at a time, on an instance without debug labels: the
/// loader's object-naming path can crash while another test's new instance re-enumerates drivers.
fn gpu() -> Option<MutexGuard<'static, RenderDevice>> {
    static DEV: OnceLock<Option<Mutex<RenderDevice>>> = OnceLock::new();
    let dev = DEV.get_or_init(|| {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.flags = wgpu::InstanceFlags::empty();
        let opts = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = pollster::block_on(wgpu::Instance::new(desc).request_adapter(&opts)).ok()?;
        let (d, q) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        Some(Mutex::new(RenderDevice::from_parts(d, q)))
    });
    let lock = |m: &'static Mutex<RenderDevice>| m.lock().unwrap_or_else(PoisonError::into_inner);
    dev.as_ref().map(lock)
}

fn bg() -> Rgba8 {
    ThemeTokens::wood_light().viewport_bg
}

fn render(
    rd: &RenderDevice,
    pkt: &ScenePacket,
    cam: &OrbitCamera,
    opts: &RenderOptions,
) -> Vec<u8> {
    let cp = CPlane::world_xy();
    render_scene_with_options(rd, pkt, cam, &cp, W, H, bg(), opts, None).unwrap()
}

/// RGB at a screen offset (`mm`, right / up) from the image centre.
fn rgb_at(rgba: &[u8], mm_per_px: f64, [r_mm, u_mm]: [f64; 2]) -> [u8; 3] {
    let x = (f64::from(W / 2) + r_mm / mm_per_px) as usize;
    let y = (f64::from(H / 2) - u_mm / mm_per_px) as usize;
    let i = (y * W as usize + x) * 4;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

fn luma(c: [u8; 3]) -> u32 {
    u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])
}

#[test]
fn reverse_z_light_frustum_encloses_the_scene_with_the_light_side_near_one() {
    let lo = [-300.0, 100.0, 0.0];
    let hi = [500.0, 900.0, 650.0];
    let anc = [40.0, 20.0, 5.0];
    let (m, texel_mm) = fit_light_frustum([lo, hi], anc, KEY_LIGHT_DIR);
    let clip = |p: [f64; 3]| -> [f64; 3] {
        let q = [p[0] - anc[0], p[1] - anc[1], p[2] - anc[2]];
        core::array::from_fn(|r| {
            (0..3).map(|c| f64::from(m[c * 4 + r]) * q[c]).sum::<f64>() + f64::from(m[12 + r])
        })
    };
    let mut depths = Vec::new();
    for i in 0..8 {
        let p = [0, 1, 2].map(|k| if i & (1 << k) == 0 { lo[k] } else { hi[k] });
        let c = clip(p);
        assert!(c.iter().all(|v| v.abs() <= 1.0 && v.is_finite()), "{c:?}");
        assert!(c[2] > 0.0);
        depths.push((c[2], p));
    }
    let toward = |p: [f64; 3]| (0..3).map(|k| p[k] * KEY_LIGHT_DIR[k]).sum::<f64>();
    let nearest = depths.iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
    let farthest = depths.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
    assert!(toward(nearest) > toward(farthest));
    assert!(texel_mm > 0.0 && texel_mm < 1.0);
}

#[test]
fn realistic_box_shadow_darkens_only_the_catcher_behind_it() {
    let Some(rd) = gpu() else {
        return;
    };
    let pkt = cube(400.0);
    let (cam, mm) = ortho(StandardView::Top, None, [0.0; 3]);
    let scope = rd.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let opts = options(DisplayStyle::Realistic);
    let rgba = render(&rd, &pkt, &cam, &opts);
    assert!(pollster::block_on(scope.pop()).is_none());
    let bg_rgb = [bg().r, bg().g, bg().b];
    // The key light is up and to -x/-y, so the shadow falls along +x/+y off the box's far side.
    let shade = rgb_at(&rgba, mm, [330.0, 90.0]);
    let lit = rgb_at(&rgba, mm, [-330.0, -90.0]);
    assert!(luma(shade) + 60 < luma(lit), "{shade:?} vs {lit:?}");
    assert_eq!(lit, bg_rgb, "lit ground keeps the background");
    assert_eq!(rgb_at(&rgba, mm, [0.0, -1_200.0]), bg_rgb, "past the rim");
    assert_ne!(rgb_at(&rgba, mm, [0.0, 0.0]), bg_rgb, "the box top");
}

#[test]
fn ibl_lights_a_sphere_brighter_on_its_sky_side_away_from_the_key() {
    let Some(rd) = gpu() else {
        return;
    };
    let pkt = solid(
        BRep::create_sphere(300.0),
        [0.7, 0.7, 0.7, 1.0],
        [0.0, 0.0, 600.0],
    );
    // Look from the side the key light does not reach, so only the environment lights both points.
    let yaw = (-KEY_LIGHT_DIR[1]).atan2(-KEY_LIGHT_DIR[0]);
    let (cam, mm) = ortho(StandardView::Front, Some(yaw), [0.0, 0.0, 600.0]);
    let opts = options(DisplayStyle::Realistic);
    let rgba = render(&rd, &pkt, &cam, &opts);
    let up = rgb_at(&rgba, mm, [0.0, 120.0]);
    let down = rgb_at(&rgba, mm, [0.0, -120.0]);
    assert!(luma(up) > luma(down) + 30, "sky {up:?} vs floor {down:?}");
}

/// Render `frames` with one composer, returning the last frame's pixels.
fn render_frames(
    rd: &RenderDevice,
    comp: &mut FrameComposer,
    pkt: &ScenePacket,
    cams: &[OrbitCamera],
    opts: &RenderOptions,
) -> Vec<u8> {
    let fmt = wgpu::TextureFormat::Rgba8Unorm;
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let color = create_tex_2d(&rd.device, "frames", W, H, fmt, usage);
    let depth = create_depth_texture(&rd.device, W, H);
    let cv = color.create_view(&Default::default());
    let dv = depth.create_view(&Default::default());
    let readback = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(W * 4 * H),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for (i, cam) in cams.iter().enumerate() {
        let mut enc = rd.device.create_command_encoder(&Default::default());
        comp.encode_cad_frame(
            rd,
            &mut enc,
            pkt,
            &cv,
            &dv,
            cam,
            &CPlane::world_xy(),
            [W, H],
            1.0,
            bg(),
            opts,
            None,
        );
        if i + 1 == cams.len() {
            enc.copy_texture_to_buffer(
                color.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(W * 4),
                        rows_per_image: Some(H),
                    },
                },
                color.size(),
            );
        }
        rd.queue.submit(Some(enc.finish()));
    }
    map_buffer_sync(&rd.device, &readback).unwrap()
}

#[test]
fn camera_orbit_reuses_the_cached_shadow_map_and_scene_edits_redraw_it() {
    let Some(rd) = gpu() else {
        return;
    };
    let mut pkt = cube(300.0);
    let mut comp = FrameComposer::new(&rd, wgpu::TextureFormat::Rgba8Unorm);
    let (mut cam, mut orbit) = (OrbitCamera::default(), Vec::new());
    for _ in 0..5 {
        cam.orbit(0.3, 0.0).unwrap();
        orbit.push(cam.clone());
    }
    let opts = options(DisplayStyle::Realistic);
    render_frames(&rd, &mut comp, &pkt, &orbit, &opts);
    let draws = |c: &FrameComposer| c.realistic.as_ref().map(|r| r.shadow.draws());
    assert_eq!(draws(&comp), Some(1), "five orbit frames, one shadow pass");
    pkt.revision = 2;
    pkt.world_translations_mm[0][0] = 250.0;
    render_frames(&rd, &mut comp, &pkt, &orbit[..2], &opts);
    assert_eq!(draws(&comp), Some(2), "a moved row redraws the map once");
    let clipped = RenderOptions {
        clip_planes: [[0.0, 0.0, -1.0, 200.0]; 6],
        clip_count: 1,
        ..opts
    };
    render_frames(&rd, &mut comp, &pkt, &orbit[..2], &clipped);
    assert_eq!(draws(&comp), Some(3), "a clip plane changes the casters");
}

#[test]
fn other_styles_render_identically_after_a_realistic_frame() {
    let Some(rd) = gpu() else {
        return;
    };
    let pkt = cube(250.0);
    let mut cam = OrbitCamera::default();
    (cam.target_m, cam.distance_m) = ([0.0, 0.0, 0.12], 1.4);
    let real = options(DisplayStyle::Realistic);
    for style in [
        DisplayStyle::ShadedEdges,
        DisplayStyle::Shaded,
        DisplayStyle::Wireframe,
        DisplayStyle::Arctic,
        DisplayStyle::XRay,
    ] {
        let opts = RenderOptions {
            style,
            ..RenderOptions::default()
        };
        let mut fresh = FrameComposer::new(&rd, wgpu::TextureFormat::Rgba8Unorm);
        let expected = render_frames(&rd, &mut fresh, &pkt, &[cam.clone()], &opts);
        let mut comp = FrameComposer::new(&rd, wgpu::TextureFormat::Rgba8Unorm);
        render_frames(&rd, &mut comp, &pkt, &[cam.clone()], &real);
        let after = render_frames(&rd, &mut comp, &pkt, &[cam.clone()], &opts);
        assert!(expected == after, "{style:?} changed");
    }
}
