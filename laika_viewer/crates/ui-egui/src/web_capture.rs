//! Offscreen `RGBA8` -> `PNG` (`encode_rgba_png`) viewport screenshot capture for both
//! browser WebGPU (`laika-viewport.png` Blob download) and native desktop (`view.screenshot`).

use crate::workbench::LaikaWorkbench;

impl LaikaWorkbench {
    pub(crate) fn capture_viewport_png(&mut self, name: &str) {
        #[cfg(target_arch = "wasm32")]
        if let Some(vp) = &self.viewport {
            wasm_shot::screenshot_viewport(&vp.rd, vp.size_px, &self.doc, name.to_owned());
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.save_native_screenshot(name);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_native_screenshot(&mut self, name: &str) {
        use laika_viewer_model::Error;
        use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_with_options};
        let [w, h] = self.viewport.as_ref().map_or([1_280, 720], |v| v.size_px);
        let opts = self.doc.display.to_render_options();
        let res = RenderDevice::open_headless()
            .and_then(|rd| {
                let (pkt, _, _) = self.doc.build_scene_packet()?;
                render_scene_with_options(
                    &rd,
                    &pkt,
                    &self.doc.camera,
                    &self.doc.cplane,
                    w,
                    h,
                    self.doc.theme.viewport_bg,
                    &opts,
                    None,
                )
            })
            .and_then(|rgba| encode_rgba_png(w, h, &rgba))
            .and_then(|png| std::fs::write(name, png).map_err(|e| Error::io(e.to_string())));
        match res {
            Ok(()) => self.ui_state.push_log(format!("Saved `{name}` ({w}x{h})")),
            Err(e) => self.ui_state.push_log(format!("Screenshot failed: {e}")),
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm_shot {
    use crate::web_io::wasm::download_bytes;
    use laika_viewer_doc::Document;
    use laika_viewer_render::{
        DEPTH_FORMAT, DisplayStyle, RenderDevice, SceneGpu, SectionPass, SsaoPass, begin_cad_pass,
        encode_rgba_png,
    };
    use wasm_bindgen::JsValue;
    use wasm_bindgen_futures::JsFuture;

    pub(super) fn screenshot_viewport(
        rd: &RenderDevice,
        size: [u32; 2],
        doc: &Document,
        filename: String,
    ) {
        let Ok((pkt, _, _)) = doc.build_scene_packet() else {
            return;
        };
        let (w, h) = (size[0].clamp(64, 4_096), size[1].clamp(64, 4_096));
        let (fmt, rd) = (wgpu::TextureFormat::Rgba8Unorm, rd.clone());
        let opts = doc.display.to_render_options();
        let mut gpu = SceneGpu::new(&rd, fmt);
        gpu.upload(&rd, &pkt, doc.camera.target_mm());
        gpu.prepare_frame_opts(&rd, &doc.camera, &doc.cplane, [w, h], &opts, None);
        let mut section = SectionPass::new(&rd, fmt, gpu.bind_group_layout());
        let color = make_tex(
            &rd.device,
            w,
            h,
            fmt,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = make_tex(
            &rd.device,
            w,
            h,
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let (cv, dv) = (
            color.create_view(&Default::default()),
            depth.create_view(&Default::default()),
        );
        let bpr = (w * 4).div_ceil(256) * 256;
        let buf = rd.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shot-readback"),
            size: u64::from(bpr) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let bg = if opts.style == DisplayStyle::Arctic {
            [0.949, 0.949, 0.941, 1.0]
        } else {
            doc.theme.viewport_bg.to_f32_array()
        };
        let clear = wgpu::Color {
            r: f64::from(bg[0]),
            g: f64::from(bg[1]),
            b: f64::from(bg[2]),
            a: 1.0,
        };
        let mut enc = rd.device.create_command_encoder(&Default::default());
        {
            let mut p = begin_cad_pass(&mut enc, &cv, &dv, Some(clear));
            gpu.draw_base_pass(&mut p, opts.style, opts.opacity, opts.show_grid);
        }
        section.encode_caps(&rd, &mut enc, &gpu, &cv, &dv, &doc.camera, [w, h], &opts);
        if opts.uses_post_pass() {
            let mut ao = SsaoPass::new(&rd, fmt);
            ao.ambient = if opts.uses_ao() {
                pkt.ambient()
            } else {
                [0.0; 3]
            };
            ao.outline_px = if opts.outlines { opts.outline_px } else { 0.0 };
            ao.ground = opts.uses_ao() && opts.ground_shadow;
            ao.encode(
                &rd,
                &mut enc,
                &dv,
                &cv,
                &doc.camera,
                &doc.cplane,
                gpu.rebase.anchor_mm,
                [w, h],
            );
        }
        section.encode_points_edl(
            &rd,
            &mut enc,
            &gpu,
            &cv,
            &dv,
            &doc.camera,
            [w, h],
            opts.edl_strength,
        );
        {
            let mut p = begin_cad_pass(&mut enc, &cv, &dv, None);
            gpu.draw_overlay_pass(&mut p, opts.style);
        }
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bpr),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        rd.queue.submit(Some(enc.finish()));
        wasm_bindgen_futures::spawn_local(async move {
            let slice = buf.slice(..);
            let promise = js_sys::Promise::new(&mut |resolve, reject| {
                slice.map_async(wgpu::MapMode::Read, move |r| {
                    let cb = if r.is_ok() { &resolve } else { &reject };
                    let _ = cb.call0(&JsValue::NULL);
                });
            });
            let _ = rd.device.poll(wgpu::PollType::Poll);
            if JsFuture::from(promise).await.is_ok() {
                let raw = buf.slice(..).get_mapped_range();
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for row in 0..h as usize {
                    let s = row * bpr as usize;
                    if let Some(sl) = raw.get(s..s + (w * 4) as usize) {
                        rgba.extend_from_slice(sl);
                    }
                }
                drop(raw);
                buf.unmap();
                if let Ok(png) = encode_rgba_png(w, h, &rgba) {
                    download_bytes(&filename, &png);
                }
            }
        });
    }

    fn make_tex(
        dev: &wgpu::Device,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
        usage: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        dev.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::state::UiState;
    use crate::web_io::import_dropped_files;
    use eframe::egui;
    use laika_viewer_doc::Document;
    use std::sync::Arc;

    #[test]
    fn dropped_files_import_into_active_layer_with_single_undo_step() {
        let mut doc = Document::new();
        let mut state = UiState::default();
        let drop = |n: &str, b: &[u8]| egui::DroppedFile {
            name: n.into(),
            bytes: Some(Arc::from(b)),
            ..Default::default()
        };
        let files = [
            drop("tri.obj", b"v 0 0 0\nv 100 0 0\nv 0 100 0\nf 1 2 3\n"),
            drop("pts.xyz", b"0 0 0\n50 50 50\n"),
        ];
        assert!(import_dropped_files(&mut doc, &mut state, &files) && doc.records.len() == 2);
        assert!(state.status_line.contains("2 object(s)"));
        assert!(doc.undo().unwrap() && doc.records.is_empty());
    }

    #[test]
    fn dropped_potree2_trio_decodes_octree_and_fits_camera() {
        let (mut doc, mut state, mut hier, mut oct) =
            (Document::new(), UiState::default(), [0_u8; 22], [0_u8; 12]);
        let meta = br#"{"version":"2.0","name":"dome","points":1,"hierarchy":{"firstChunkSize":22},"offset":[0,0,0],"scale":[0.001,0.001,0.001],"spacing":0.5,"boundingBox":{"min":[0,0,0],"max":[1,1,1]},"attributes":[{"name":"position","size":12,"numElements":3,"elementSize":4,"type":"int32"}]}"#;
        (hier[0], hier[2], hier[14], oct[0], oct[4], oct[8]) = (1, 1, 12, 100, 200, 250);
        let d = |n: &str, b: &[u8]| egui::DroppedFile {
            name: n.into(),
            bytes: Some(Arc::from(b)),
            ..Default::default()
        };
        let files = [
            d("metadata.json", meta),
            d("hierarchy.bin", &hier),
            d("octree.bin", &oct),
        ];
        assert!(import_dropped_files(&mut doc, &mut state, &files) && doc.records.len() == 1);
        assert!(doc.undo().unwrap() && doc.records.is_empty());
    }
}
