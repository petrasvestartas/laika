//! Pure-Rust Wood-style 3-panel technical diagram rasterizer (`ab_glyph` + `png`),
//! styled exclusively from `ThemeTokens` (`#ffffff` ground, `#f4f4f2` matte cells,
//! `1 px` `#d4d4d0` rules, `#16181a` ink, `#007c55` wood green).

use crate::canvas::{Canvas, Painter};
use crate::snapshot::encode_rgba_png;
use ab_glyph::FontRef;
use laika_viewer_model::{Error, Result, Rgba8, ThemeTokens};

/// Single column card inside a 3-panel architectural technical sheet.
#[derive(Clone, Debug)]
pub struct DiagramCard {
    pub badge: String,
    pub title: String,
    pub formula: String,
    pub bullets: Vec<String>,
    pub kind: DiagramVisual,
}

/// Crisp geometric vector figure drawn inside the upper visual box of a `DiagramCard`.
#[derive(Clone, Copy, Debug)]
pub enum DiagramVisual {
    LayeredStack,
    UnitScaleAndBounds,
    ReverseZFrustum,
    SkewRayGizmo,
    OctahedralSphere,
    AnchorRebasePrecision,
    NurbsAndBrepPatch,
    StudioShadingLobes,
    CroppedPickWindow,
    UndoSnapshotRing,
    WireEnvelopeGuard,
    DottedCommandBus,
    McpJsonRpcSchema,
    WebAndDesktopParity,
}

/// Complete 3-column Wood-style technical sheet (`1440 x 560` default).
#[derive(Clone, Debug)]
pub struct TechnicalSheet {
    pub kicker: String,
    pub heading: String,
    pub subtitle: String,
    pub cards: [DiagramCard; 3],
}

/// Render a `TechnicalSheet` into anti-aliased `PNG` bytes using `font_bytes` (`NotoSans`).
pub fn render_technical_sheet_png(
    sheet: &TechnicalSheet,
    tokens: &ThemeTokens,
    font_bytes: &[u8],
) -> Result<Vec<u8>> {
    let font = FontRef::try_from_slice(font_bytes)
        .map_err(|e| Error::io(format!("invalid TrueType font data: {e}")))?;
    let (w, h) = (1_440_u32, 560_u32);
    let mut canvas = Canvas::new(w, h, tokens.panel_bg);

    canvas.stroke_rect(16, 16, w - 32, h - 32, tokens.border_hairline);
    canvas.draw_text(
        &font,
        38.0,
        34.0,
        14.0,
        tokens.accent_primary,
        &sheet.kicker,
    );
    canvas.draw_text(&font, 38.0, 56.0, 25.0, tokens.ink_primary, &sheet.heading);
    canvas.draw_text(&font, 38.0, 88.0, 15.0, tokens.ink_muted, &sheet.subtitle);
    canvas.fill_rect(38, 116, w - 76, 1, tokens.border_hairline);

    let (card_w, card_h, gap) = (438_u32, 404_u32, 24_u32);
    for (idx, card) in sheet.cards.iter().enumerate() {
        let (cx, cy) = (38 + (idx as u32) * (card_w + gap), 132_u32);
        canvas.fill_rect(cx, cy, card_w, card_h, tokens.cell_bg);
        canvas.stroke_rect(cx, cy, card_w, card_h, tokens.border_hairline);
        canvas.fill_rect(cx + 14, cy + 14, 58, 22, tokens.accent_primary);
        canvas.draw_text(
            &font,
            (cx + 22) as f32,
            (cy + 17) as f32,
            13.0,
            tokens.panel_bg,
            &card.badge,
        );
        canvas.draw_text(
            &font,
            (cx + 82) as f32,
            (cy + 15) as f32,
            17.0,
            tokens.ink_primary,
            &card.title,
        );

        let (vx, vy, vw, vh) = (cx + 14, cy + 46, card_w - 28, 196_u32);
        canvas.fill_rect(vx, vy, vw, vh, tokens.panel_bg);
        canvas.stroke_rect(vx, vy, vw, vh, tokens.border_hairline);
        draw_visual(&mut canvas, &font, tokens, [vx, vy, vw, vh], card.kind);

        let fy = vy + vh + 12;
        canvas.fill_rect(vx, fy, vw, 30, tokens.panel_bg);
        canvas.stroke_rect(vx, fy, vw, 30, tokens.border_hairline);
        canvas.draw_text(
            &font,
            (vx + 10) as f32,
            (fy + 6) as f32,
            14.0,
            tokens.accent_primary,
            &card.formula,
        );

        for (bi, b) in card.bullets.iter().take(4).enumerate() {
            let by = fy + 42 + (bi as u32) * 24;
            canvas.fill_rect(vx + 2, by + 7, 5, 5, tokens.selection_gold);
            canvas.draw_text(
                &font,
                (vx + 14) as f32,
                by as f32,
                13.5,
                tokens.ink_primary,
                b,
            );
        }
    }
    encode_rgba_png(w, h, &canvas.rgba)
}

fn draw_visual(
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
    let mut p = Painter { c, font, vx, vy };

    match kind {
        DiagramVisual::LayeredStack => {
            let rows = [
                ("apps · desktop / cli / web", t.selection_gold),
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
            for (i, lbl) in ["0.001 m (1 mm)", "1.0 m (1000 mm)", "10^4 km cap"]
                .iter()
                .enumerate()
            {
                let tx = 52.0 + (i as f32) * 142.0;
                p.seg(tx, h * 0.55, tx, h * 0.69, 2.0, t.accent_primary);
                p.txt(tx - 28.0, h * 0.72, 12.5, t.ink_primary, lbl);
            }
            p.framed(80, 24, 250, 56, None, t.selection_gold);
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
            p.seg(250.0, 42.0, 250.0, h - 42.0, 2.0, t.selection_gold);
            p.seg(w - 42.0, 28.0, w - 42.0, h - 28.0, 2.0, t.axis_z);
            p.txt(92.0, 22.0, 12.5, t.accent_primary, "z_ndc = 1.0");
            p.txt(220.0, 18.0, 12.5, t.selection_gold, "target h=d*tan");
            p.txt(w - 104.0, 10.0, 12.5, t.axis_z, "z_ndc -> 0.0");
        }
        DiagramVisual::SkewRayGizmo => {
            p.seg(145.0, 138.0, 295.0, 138.0, 3.0, t.axis_x);
            p.seg(145.0, 138.0, 201.0, 70.0, 3.0, t.axis_y);
            p.seg(145.0, 138.0, 145.0, 36.0, 3.0, t.axis_z);
            p.seg(260.0, 22.0, 228.0, 174.0, 1.8, t.hover_cyan);
            p.seg(237.0, 138.0, 237.0, 138.0, 1.8, t.selection_gold);
            p.txt(301.0, 128.0, 13.0, t.axis_x, "+X (s*)");
            p.txt(266.0, 22.0, 12.5, t.hover_cyan, "cursor ray Q(t)");
        }
        DiagramVisual::OctahedralSphere => {
            let (cx, cy, r) = (w * 0.34, h * 0.50, 68.0);
            p.poly(
                &[
                    (cx, cy - r),
                    (cx + r, cy),
                    (cx, cy + r),
                    (cx - r, cy),
                    (cx, cy - r),
                ],
                2.0,
                t.accent_primary,
            );
            p.seg(cx - r, cy, cx + r, cy, 1.2, t.border_hairline);
            p.seg(cx, cy - r, cx, cy + r, 1.2, t.border_hairline);
            p.framed(238, 46, 142, 104, None, t.ink_primary);
            p.seg(238.0, 98.0, 380.0, 98.0, 1.2, t.selection_gold);
            p.txt(250.0, 62.0, 13.0, t.ink_primary, "qx: i16 (lo 16b)");
            p.txt(250.0, 114.0, 13.0, t.ink_primary, "qy: i16 (hi 16b)");
        }
        DiagramVisual::AnchorRebasePrecision => {
            p.seg(28.0, 148.0, 180.0, 62.0, 2.0, t.ink_muted);
            p.seg(180.0, 62.0, 332.0, 88.0, 2.8, t.accent_primary);
            p.framed(175, 57, 10, 10, Some(t.selection_gold), t.selection_gold);
            p.framed(327, 83, 10, 10, Some(t.accent_primary), t.accent_primary);
            p.txt(34.0, 154.0, 12.5, t.ink_muted, "World origin (0,0,0)");
            p.txt(150.0, 32.0, 13.0, t.selection_gold, "anchor_mm (f64)");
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
            p.seg(108.0, 76.0, 108.0, 26.0, 2.2, t.axis_z);
            p.txt(62.0, 10.0, 12.5, t.axis_z, "N = normal_at(u,v)");
            p.framed(228, 46, 152, 114, None, t.ink_primary);
            let hole: Vec<(f32, f32)> = (0..=24)
                .map(|k| {
                    let a = (k as f32 / 24.0) * core::f32::consts::TAU;
                    (304.0 + 32.0 * a.cos(), 103.0 + 32.0 * a.sin())
                })
                .collect();
            p.poly(&hole, 2.2, t.selection_gold);
            p.txt(236.0, 22.0, 12.5, t.ink_primary, "m_edges + hole loop");
        }
        DiagramVisual::StudioShadingLobes => {
            p.framed(130, 126, 150, 16, Some(t.surface_clay), t.ink_primary);
            p.seg(205.0, 126.0, 205.0, 40.0, 2.2, t.axis_z);
            p.seg(205.0, 126.0, 283.0, 52.0, 2.2, t.selection_gold);
            p.seg(205.0, 126.0, 123.0, 70.0, 2.0, t.hover_cyan);
            p.txt(211.0, 32.0, 12.5, t.axis_z, "N (cofactor)");
            p.txt(269.0, 34.0, 12.5, t.selection_gold, "L_key");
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
            p.txt(264.0, 96.0, 12.5, t.selection_gold, "r = entity_slot");
            p.txt(264.0, 118.0, 12.5, t.hover_cyan, "g = sub_id");
        }
        DiagramVisual::UndoSnapshotRing => {
            for i in 0..4 {
                let bx = 26 + i * 94;
                p.framed(
                    bx,
                    62,
                    78,
                    72,
                    Some(t.cell_bg),
                    if i == 2 {
                        t.accent_primary
                    } else {
                        t.border_hairline
                    },
                );
                p.txt(
                    (bx + 12) as f32,
                    86.0,
                    13.0,
                    t.ink_primary,
                    &format!("Rev #{i}"),
                );
                if i < 3 {
                    p.seg(
                        (bx + 78) as f32,
                        98.0,
                        (bx + 94) as f32,
                        98.0,
                        2.0,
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
            p.seg(180.0, 98.0, 226.0, 98.0, 2.4, t.selection_gold);
            p.framed(226, 52, 154, 92, None, t.ink_primary);
            p.txt(242.0, 86.0, 13.5, t.ink_primary, "laika_rs::Session");
        }
        DiagramVisual::DottedCommandBus => {
            for (i, caller) in ["egui UI", "CLI exec", "MCP JSON-RPC"].iter().enumerate() {
                let by = 24 + (i as u32) * 52;
                p.framed(24, by, 122, 36, Some(t.cell_bg), t.ink_primary);
                p.txt(36.0, (by + 9) as f32, 13.0, t.ink_primary, caller);
                p.seg(146.0, (by + 18) as f32, 220.0, 98.0, 1.8, t.accent_primary);
            }
            p.framed(220, 58, 166, 80, Some(t.cell_bg), t.accent_primary);
            p.txt(234.0, 76.0, 13.5, t.accent_primary, "engine::run_by_id");
            p.txt(234.0, 102.0, 12.5, t.ink_primary, "COMMANDS[38]");
        }
        DiagramVisual::McpJsonRpcSchema => {
            p.framed(22, 64, 114, 68, Some(t.cell_bg), t.ink_primary);
            p.txt(32.0, 78.0, 13.0, t.ink_primary, "MCP Client");
            p.txt(32.0, 102.0, 12.0, t.ink_muted, "stdio JSON-RPC");
            p.seg(136.0, 84.0, 206.0, 54.0, 2.0, t.accent_primary);
            p.seg(136.0, 110.0, 206.0, 140.0, 2.0, t.selection_gold);
            p.framed(206, 24, 182, 62, None, t.accent_primary);
            p.txt(218.0, 36.0, 13.0, t.accent_primary, "tools/list & call");
            p.txt(218.0, 58.0, 12.0, t.ink_primary, "38 CommandSpec schemas");
            p.framed(206, 108, 182, 62, None, t.selection_gold);
            p.txt(218.0, 120.0, 13.0, t.selection_gold, "resources/read");
            p.txt(218.0, 142.0, 12.0, t.ink_primary, "laika://document & ui");
        }
        DiagramVisual::WebAndDesktopParity => {
            p.framed(124, 20, 164, 46, Some(t.cell_bg), t.accent_primary);
            p.txt(140.0, 34.0, 13.5, t.ink_primary, "ui-egui + wgpu 29");
            p.seg(175.0, 66.0, 105.0, 118.0, 2.0, t.selection_gold);
            p.seg(235.0, 66.0, 305.0, 118.0, 2.0, t.hover_cyan);
            p.framed(30, 118, 156, 54, None, t.selection_gold);
            p.txt(44.0, 136.0, 13.0, t.ink_primary, "Native Desktop");
            p.framed(224, 118, 156, 54, None, t.hover_cyan);
            p.txt(238.0, 136.0, 13.0, t.ink_primary, "Browser WASM");
        }
    }
}
