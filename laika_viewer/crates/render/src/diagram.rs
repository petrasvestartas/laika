//! Pure-Rust Wood-style 3-panel technical diagram rasterizer (`ab_glyph` + `png`),
//! styled exclusively from `ThemeTokens` (`#ffffff` ground, `#f4f4f2` matte cells,
//! `1 px` `#d4d4d0` rules, `#16181a` ink, `#007c55` wood green).

use crate::canvas::Canvas;
use crate::snapshot::encode_rgba_png;
use crate::visuals::draw_visual;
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
    CPlaneGrid,
    PotreeOctreeEdl,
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

/// Composite a `1280 x 720` 3D-Left (`640 x 720` WebGPU RGBA8) + 2D-Right Stage slide preview.
pub fn compose_stage_split_png(
    left_rgba: &[u8],
    tokens: &ThemeTokens,
    font_bytes: &[u8],
) -> Result<Vec<u8>> {
    let font = FontRef::try_from_slice(font_bytes)
        .map_err(|e| Error::io(format!("invalid TrueType font data: {e}")))?;
    let (w, h, half) = (1_280_u32, 720_u32, 640_u32);
    let mut c = Canvas::new(w, h, tokens.panel_bg);
    for y in 0..h {
        let dst = ((y * w) * 4) as usize;
        let src = ((y * half) * 4) as usize;
        if let (Some(d), Some(s)) = (
            c.rgba.get_mut(dst..dst + (half * 4) as usize),
            left_rgba.get(src..src + (half * 4) as usize),
        ) {
            d.copy_from_slice(s);
        }
    }
    c.fill_rect(half, 0, 2, h, tokens.border_hairline);
    let (rx, blue, pink, gold) = (
        676.0_f32,
        Rgba8::rgb(48, 87, 177),
        Rgba8::rgb(219, 39, 119),
        Rgba8::rgb(202, 138, 4),
    );
    c.draw_text(
        &font,
        rx,
        34.0,
        13.5,
        blue,
        "STAGE · 3D-LEFT / 2D-RIGHT PRESENTATION",
    );
    c.draw_text(
        &font,
        rx,
        58.0,
        22.0,
        tokens.ink_primary,
        "Force Density & Thrust Network Equilibrium",
    );
    c.fill_rect(676, 94, 566, 1, tokens.border_hairline);
    c.fill_rect(676, 114, 566, 62, tokens.cell_bg);
    c.stroke_rect(676, 114, 566, 62, tokens.border_hairline);
    c.draw_text(
        &font,
        rx + 16.0,
        126.0,
        16.0,
        tokens.ink_primary,
        "(C_N^T Q C_N) x_N  =  p_N - (C_N^T Q C_F) x_F",
    );
    c.draw_text(
        &font,
        rx + 16.0,
        150.0,
        13.0,
        tokens.ink_muted,
        "Linear nodal equilibrium (Schek 1974) + TNA reciprocal polygon Gamma*",
    );

    let mats = [
        (
            "C_N (free)",
            Rgba8::rgb(252, 231, 243),
            pink,
            ["+1  0 -1", "-1 +1  0", " 0 -1 +1"],
        ),
        (
            "Q = diag(q)",
            Rgba8::rgb(254, 249, 195),
            gold,
            ["q_1  0   0", " 0  q_2  0", " 0   0  q_3"],
        ),
        (
            "C_F (fixed)",
            Rgba8::rgb(219, 234, 254),
            blue,
            ["-1  0  0", " 0 -1  0", " 0  0 -1"],
        ),
    ];
    for (i, (title, bg, brd, rows)) in mats.iter().enumerate() {
        let mx = 676 + (i as u32) * 194;
        c.draw_text(&font, mx as f32, 198.0, 13.5, *brd, title);
        c.fill_rect(mx, 222, 178, 116, *bg);
        c.stroke_rect(mx, 222, 178, 116, *brd);
        for (ri, rtxt) in rows.iter().enumerate() {
            c.draw_text(
                &font,
                (mx + 22) as f32,
                (238 + ri * 30) as f32,
                14.5,
                tokens.ink_primary,
                rtxt,
            );
        }
    }
    c.fill_rect(676, 364, 566, 298, tokens.cell_bg);
    c.stroke_rect(676, 364, 566, 298, tokens.border_hairline);
    c.draw_text(
        &font,
        rx + 16.0,
        380.0,
        14.0,
        blue,
        "Reciprocal Force Polygon Gamma* (closed -> Sigma F_xy = 0)",
    );
    let (ax, ay, bx, by, cxp, cyp) = (810.0, 610.0, 1_110.0, 610.0, 960.0, 430.0);
    c.draw_arrow(ax, ay, bx, by, 2.6, blue);
    c.draw_arrow(bx, by, cxp, cyp, 2.6, pink);
    c.draw_arrow(cxp, cyp, ax, ay, 2.6, tokens.accent_primary);
    c.draw_text(&font, 938.0, 622.0, 13.5, blue, "f_1 = q_1 * l_1");
    c.draw_text(&font, 1_050.0, 508.0, 13.5, pink, "f_2 = q_2 * l_2");
    c.draw_text(
        &font,
        796.0,
        508.0,
        13.5,
        tokens.accent_primary,
        "f_3 = q_3 * l_3",
    );
    encode_rgba_png(w, h, &c.rgba)
}
