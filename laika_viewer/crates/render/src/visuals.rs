//! Vector figure drawings (`draw_visual`) for all 16 `DiagramVisual` technical cards.

use crate::canvas::{Canvas, Painter};
use crate::diagram::DiagramVisual;
use ab_glyph::FontRef;
use laika_viewer_model::{Rgba8, ThemeTokens};

pub(crate) fn draw_visual(
    c: &mut Canvas,
    font: &FontRef<'_>,
    t: &ThemeTokens,
    [vx, vy, vw, vh]: [u32; 4],
    kind: DiagramVisual,
) {
    let grid_col = Rgba8::rgb(245, 245, 243);
    for gx in (24..vw).step_by(24) {
        c.fill_rect(vx + gx, vy + 1, 1, vh - 2, grid_col);
    }
    for gy in (24..vh).step_by(24) {
        c.fill_rect(vx + 1, vy + gy, vw - 2, 1, grid_col);
    }
    let (w, h) = (vw as f32, vh as f32);
    let gold = Rgba8::rgb(214, 134, 32);
    let mut p = Painter { c, font, vx, vy };

    match kind {
        DiagramVisual::LayeredStack => {
            let rows = [
                ("apps · desktop / cli / web", gold),
                ("L6 · ui-egui + mcp", t.accent_primary),
                ("L5 · engine (<area>.<thing>)", t.accent_primary),
                ("L3-L4 · doc + io (.laika / .pb)", t.hover_cyan),
                ("L0-L1 · model + geometry + mesh + render", t.ink_primary),
            ];
            for (i, (lbl, col)) in rows.iter().enumerate() {
                let ry = 12 + (i as u32) * 35;
                p.framed(24, ry, vw - 48, 28, Some(t.cell_bg), *col);
                p.txt(36.0, ry as f32 + 5.0, 13.0, t.ink_primary, lbl);
            }
        }
        DiagramVisual::UnitScaleAndBounds => {
            p.seg(30.0, h * 0.62, w - 30.0, h * 0.62, 2.0, t.ink_primary);
            let ticks = ["0.001 m (1 mm)", "1.0 m (1000 mm)", "10^4 km cap"];
            for (i, lbl) in ticks.iter().enumerate() {
                let tx = 52.0 + (i as f32) * 142.0;
                p.seg(tx, h * 0.55, tx, h * 0.69, 2.0, t.accent_primary);
                p.txt(tx - 28.0, h * 0.72, 12.5, t.ink_primary, lbl);
            }
            p.framed(80, 24, 250, 56, None, gold);
            p.txt(
                96.0,
                42.0,
                14.0,
                t.ink_primary,
                "SI Metres <-> CAD Millimetres (Z up)",
            );
        }
        DiagramVisual::ReverseZFrustum => {
            p.seg(38.0, h * 0.52, w - 36.0, 26.0, 1.6, t.ink_muted);
            p.seg(38.0, h * 0.52, w - 36.0, h - 26.0, 1.6, t.ink_muted);
            p.seg(115.0, 62.0, 115.0, h - 62.0, 2.5, t.accent_primary);
            p.seg(250.0, 42.0, 250.0, h - 42.0, 2.0, gold);
            p.seg(w - 42.0, 28.0, w - 42.0, h - 28.0, 2.0, t.axis_z);
            p.txt(92.0, 22.0, 12.5, t.accent_primary, "z_ndc = 1.0");
            p.txt(220.0, 18.0, 12.5, gold, "target h=d*tan");
            p.txt(w - 104.0, 10.0, 12.5, t.axis_z, "z_ndc -> 0.0");
        }
        DiagramVisual::SkewRayGizmo => {
            p.arrow(145.0, 138.0, 295.0, 138.0, 2.6, t.axis_x);
            p.arrow(145.0, 138.0, 201.0, 70.0, 2.6, t.axis_y);
            p.arrow(145.0, 138.0, 145.0, 36.0, 2.6, t.axis_z);
            p.arrow(260.0, 22.0, 228.0, 174.0, 1.8, t.hover_cyan);
            p.framed(233, 134, 8, 8, Some(gold), gold);
            p.txt(301.0, 128.0, 13.0, t.axis_x, "+X (s*)");
            p.txt(266.0, 22.0, 12.5, t.hover_cyan, "cursor ray Q(t)");
        }
        DiagramVisual::OctahedralSphere => {
            let (cx, cy, r) = (w * 0.34, h * 0.50, 68.0);
            let diamond = [
                (cx, cy - r),
                (cx + r, cy),
                (cx, cy + r),
                (cx - r, cy),
                (cx, cy - r),
            ];
            p.poly(&diamond, 2.0, t.accent_primary);
            p.seg(cx - r, cy, cx + r, cy, 1.2, t.border_hairline);
            p.seg(cx, cy - r, cx, cy + r, 1.2, t.border_hairline);
            p.framed(238, 46, 142, 104, None, t.ink_primary);
            p.seg(238.0, 98.0, 380.0, 98.0, 1.2, gold);
            p.txt(250.0, 62.0, 13.0, t.ink_primary, "qx: i16 (lo 16b)");
            p.txt(250.0, 114.0, 13.0, t.ink_primary, "qy: i16 (hi 16b)");
        }
        DiagramVisual::AnchorRebasePrecision => {
            p.arrow(28.0, 148.0, 174.0, 65.0, 2.0, t.ink_muted);
            p.arrow(186.0, 63.0, 326.0, 87.0, 2.4, t.accent_primary);
            p.framed(175, 57, 10, 10, Some(gold), gold);
            p.framed(327, 83, 10, 10, Some(t.accent_primary), t.accent_primary);
            p.txt(34.0, 154.0, 12.5, t.ink_muted, "World origin (0,0,0)");
            p.txt(150.0, 32.0, 13.0, gold, "anchor_mm (f64)");
            p.txt(248.0, 106.0, 13.0, t.accent_primary, "f32(T - anchor)");
        }
        DiagramVisual::NurbsAndBrepPatch => {
            for row in 0..3 {
                let dy = (row as f32) * 26.0;
                let pts: Vec<(f32, f32)> = (0..=16)
                    .map(|k| {
                        let u = (k as f32) / 16.0;
                        (
                            26.0 + u * 165.0,
                            122.0 + dy - 46.0 * (u * core::f32::consts::PI).sin(),
                        )
                    })
                    .collect();
                let col = if row == 1 {
                    t.hover_cyan
                } else {
                    t.accent_primary
                };
                p.poly(&pts, if row == 1 { 1.4 } else { 2.2 }, col);
            }
            p.arrow(108.0, 76.0, 108.0, 26.0, 2.2, t.axis_z);
            p.txt(62.0, 10.0, 12.5, t.axis_z, "N = normal_at(u,v)");
            p.framed(228, 46, 152, 114, None, t.ink_primary);
            let hole: Vec<(f32, f32)> = (0..=24)
                .map(|k| {
                    let a = (k as f32 / 24.0) * core::f32::consts::TAU;
                    (304.0 + 32.0 * a.cos(), 103.0 + 32.0 * a.sin())
                })
                .collect();
            p.poly(&hole, 2.2, gold);
            p.txt(236.0, 22.0, 12.5, t.ink_primary, "m_edges + hole loop");
        }
        DiagramVisual::StudioShadingLobes => {
            p.framed(130, 126, 150, 16, Some(t.surface_clay), t.ink_primary);
            p.arrow(205.0, 126.0, 205.0, 40.0, 2.2, t.axis_z);
            p.arrow(205.0, 126.0, 283.0, 52.0, 2.2, gold);
            p.arrow(205.0, 126.0, 123.0, 70.0, 2.0, t.hover_cyan);
            p.txt(211.0, 32.0, 12.5, t.axis_z, "N (cofactor)");
            p.txt(269.0, 34.0, 12.5, gold, "L_key");
            p.txt(87.0, 50.0, 12.5, t.hover_cyan, "V_eye");
        }
        DiagramVisual::CroppedPickWindow => {
            p.framed(34, 22, 196, 150, None, t.ink_muted);
            p.framed(
                104,
                68,
                54,
                54,
                Some(Rgba8::rgb(225, 244, 236)),
                t.accent_primary,
            );
            p.txt(44.0, 30.0, 12.0, t.ink_muted, "Full viewport");
            p.txt(108.0, 86.0, 12.5, t.accent_primary, "19x19");
            p.framed(252, 48, 132, 98, None, t.ink_primary);
            p.txt(264.0, 68.0, 13.0, t.ink_primary, "Rg32Uint ID");
            p.txt(264.0, 96.0, 12.5, gold, "r = entity_slot");
            p.txt(264.0, 118.0, 12.5, t.hover_cyan, "g = sub_id");
        }
        DiagramVisual::UndoSnapshotRing => {
            for i in 0..4 {
                let bx = 26 + i * 94;
                let border = if i == 2 {
                    t.accent_primary
                } else {
                    t.border_hairline
                };
                p.framed(bx, 62, 78, 72, Some(t.cell_bg), border);
                p.txt(
                    (bx + 12) as f32,
                    86.0,
                    13.0,
                    t.ink_primary,
                    &format!("Rev #{i}"),
                );
                if i < 3 {
                    p.arrow(
                        (bx + 78) as f32,
                        98.0,
                        (bx + 94) as f32,
                        98.0,
                        1.8,
                        t.accent_primary,
                    );
                }
            }
        }
        DiagramVisual::WireEnvelopeGuard => {
            p.framed(28, 36, 152, 124, None, t.accent_primary);
            p.txt(42.0, 54.0, 13.0, t.accent_primary, "Hostile File Gate");
            p.txt(42.0, 82.0, 12.5, t.ink_primary, "<= 128 MiB bytes");
            p.txt(42.0, 106.0, 12.5, t.ink_primary, "<= 500k objects");
            p.txt(42.0, 130.0, 12.5, t.ink_primary, "is_finite() XYZ");
            p.arrow(180.0, 98.0, 226.0, 98.0, 2.2, gold);
            p.framed(226, 52, 154, 92, None, t.ink_primary);
            p.txt(242.0, 86.0, 13.5, t.ink_primary, "laika_rs::Session");
        }
        DiagramVisual::DottedCommandBus => {
            for (i, caller) in ["egui UI", "CLI exec", "MCP JSON-RPC"].iter().enumerate() {
                let by = 24 + (i as u32) * 52;
                p.framed(24, by, 122, 36, Some(t.cell_bg), t.ink_primary);
                p.txt(36.0, (by + 9) as f32, 13.0, t.ink_primary, caller);
                p.arrow(146.0, (by + 18) as f32, 220.0, 98.0, 1.8, t.accent_primary);
            }
            p.framed(220, 58, 166, 80, Some(t.cell_bg), t.accent_primary);
            p.txt(234.0, 76.0, 13.5, t.accent_primary, "engine::run_by_id");
            p.txt(234.0, 102.0, 12.5, t.ink_primary, "COMMANDS[114]");
        }
        DiagramVisual::McpJsonRpcSchema => {
            p.framed(22, 64, 114, 68, Some(t.cell_bg), t.ink_primary);
            p.txt(32.0, 78.0, 13.0, t.ink_primary, "MCP Client");
            p.txt(32.0, 102.0, 12.0, t.ink_muted, "stdio JSON-RPC");
            p.arrow(136.0, 84.0, 206.0, 54.0, 2.0, t.accent_primary);
            p.arrow(136.0, 110.0, 206.0, 140.0, 2.0, gold);
            p.framed(206, 24, 182, 62, None, t.accent_primary);
            p.txt(218.0, 36.0, 13.0, t.accent_primary, "tools/list & call");
            p.txt(218.0, 58.0, 12.0, t.ink_primary, "114 CommandSpec schemas");
            p.framed(206, 108, 182, 62, None, gold);
            p.txt(218.0, 120.0, 13.0, gold, "resources/read");
            p.txt(218.0, 142.0, 12.0, t.ink_primary, "laika://document & ui");
        }
        DiagramVisual::WebAndDesktopParity => {
            p.framed(124, 20, 164, 46, Some(t.cell_bg), t.accent_primary);
            p.txt(140.0, 34.0, 13.5, t.ink_primary, "ui-egui + wgpu 29");
            p.arrow(175.0, 66.0, 105.0, 118.0, 2.0, gold);
            p.arrow(235.0, 66.0, 305.0, 118.0, 2.0, t.hover_cyan);
            p.framed(30, 118, 156, 54, None, gold);
            p.txt(44.0, 136.0, 13.0, t.ink_primary, "Native Desktop");
            p.framed(224, 118, 156, 54, None, t.hover_cyan);
            p.txt(238.0, 136.0, 13.0, t.ink_primary, "Browser WASM");
        }
        DiagramVisual::CPlaneGrid => {
            p.framed(48, 28, 314, 140, None, t.ink_muted);
            for k in 1..6 {
                let gx = 48.0 + (k as f32) * 52.3;
                let gy = 28.0 + (k as f32) * 23.3;
                p.seg(gx, 28.0, gx, 168.0, 1.0, t.border_hairline);
                p.seg(48.0, gy, 362.0, gy, 1.0, t.border_hairline);
            }
            p.seg(205.0, 28.0, 205.0, 168.0, 2.2, t.axis_y);
            p.seg(48.0, 98.0, 362.0, 98.0, 2.2, t.axis_x);
            p.txt(322.0, 104.0, 12.5, t.axis_x, "+X");
            p.txt(212.0, 32.0, 12.5, t.axis_y, "+Y (123 AA lines)");
        }
        DiagramVisual::PotreeOctreeEdl => {
            p.framed(34, 30, 136, 136, None, t.ink_primary);
            p.seg(102.0, 30.0, 102.0, 166.0, 1.4, t.accent_primary);
            p.seg(34.0, 98.0, 170.0, 98.0, 1.4, t.accent_primary);
            p.framed(102, 30, 68, 68, Some(Rgba8::rgb(228, 244, 237)), gold);
            p.txt(42.0, 144.0, 12.0, t.ink_muted, "22B hierarchy.bin");
            p.arrow(176.0, 98.0, 224.0, 98.0, 2.0, t.accent_primary);
            p.framed(226, 42, 160, 112, Some(t.cell_bg), t.accent_primary);
            p.txt(240.0, 60.0, 13.0, t.accent_primary, "Splat + EDL Pass");
            p.txt(240.0, 88.0, 12.5, t.ink_primary, "r_px = world_r / w");
            p.txt(240.0, 114.0, 12.5, gold, "exp(-75 * edl * dlog2)");
        }
    }
}
