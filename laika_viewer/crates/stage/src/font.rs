//! Embedded `NewCM` OpenType `MATH` font loader and cached glyph/variant queries.

pub use crate::font_types::{
    BOLD, Constants, Construction, FILES, FontId, MATH, MONO, Metrics, Part, TEXT,
};
use std::cell::RefCell;
use std::collections::HashMap;
use ttf_parser::{Face, GlyphId};

/// Embedded New Computer Modern 8.1.1 subsets on native targets (`GUST Font License`, `ATTRIBUTION.md`).
#[cfg(not(target_arch = "wasm32"))]
pub const EMBEDDED_FONTS: [&[u8]; 4] = [
    include_bytes!("../../../assets/stage/NewCMMath-Book.otf"),
    include_bytes!("../../../assets/stage/NewCM10-Book.otf"),
    include_bytes!("../../../assets/stage/NewCM10-Bold.otf"),
    include_bytes!("../../../assets/stage/NewCMMono10-Book.otf"),
];

#[cfg(target_arch = "wasm32")]
thread_local! {
    static WEB_FONTS: RefCell<Option<[&'static [u8]; 4]>> = const { RefCell::new(None) };
}

/// One parsed OpenType face backed by `'static` font bytes.
pub struct Font {
    pub data: &'static [u8],
    face: Face<'static>,
    upem: f32,
}

/// Parsed four-face font family (`MATH`, `TEXT`, `BOLD`, `MONO`) and `MATH` constants.
pub struct Fonts {
    pub faces: Vec<Font>,
    pub c: Constants,
    pub overlap: f32,
    metrics: RefCell<HashMap<(FontId, u16), Metrics>>,
}

impl Font {
    pub fn from_static(data: &'static [u8]) -> Result<Self, String> {
        let face = Face::parse(data, 0).map_err(|err| format!("font: {err}"))?;
        let upem = f32::from(face.units_per_em()).max(1.0);
        Ok(Self { data, face, upem })
    }

    fn from_owned(bytes: Vec<u8>) -> Result<Self, String> {
        Self::from_static(Box::leak(bytes.into_boxed_slice()))
    }
}

impl Fonts {
    /// True once `NewCM` faces are in memory (`true` natively; `true` on `wasm32` once cached).
    pub fn is_available() -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return true;
        #[cfg(target_arch = "wasm32")]
        WEB_FONTS.with(|slot| slot.borrow().is_some())
    }

    /// Validate and cache lazy-fetched `NewCM` `.otf` byte buffers in `FILES` order on `wasm32`.
    #[cfg(target_arch = "wasm32")]
    pub fn install_web_fonts(files: [Vec<u8>; 4]) -> Result<Self, String> {
        if let Some(s) = WEB_FONTS.with(|slot| *slot.borrow()) {
            return Self::from_slices(&s);
        }
        for b in &files {
            Face::parse(b, 0).map_err(|err| format!("font: {err}"))?;
        }
        let slices: [&'static [u8]; 4] = files.map(|b| &*Box::leak(b.into_boxed_slice()));
        let parsed = Self::from_slices(&slices)?;
        WEB_FONTS.with(|slot| *slot.borrow_mut() = Some(slices));
        Ok(parsed)
    }

    /// Parse the `NewCM` font family (`EMBEDDED_FONTS` natively; cached `WEB_FONTS` on `wasm32`).
    pub fn embedded() -> Result<Self, String> {
        #[cfg(not(target_arch = "wasm32"))]
        return Self::from_slices(&EMBEDDED_FONTS);
        #[cfg(target_arch = "wasm32")]
        Self::from_slices(
            &WEB_FONTS
                .with(|slot| *slot.borrow())
                .ok_or_else(|| "Stage NewCM fonts not yet fetched".to_owned())?,
        )
    }

    /// Parse faces from static byte slices in `FILES` order (`MATH` first).
    pub fn from_slices(slices: &[&'static [u8]]) -> Result<Self, String> {
        let faces = slices
            .iter()
            .copied()
            .map(Font::from_static)
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_faces(faces)
    }

    /// Parse faces from owned byte buffers in `FILES` order (`MATH` first).
    pub fn new(files: Vec<Vec<u8>>) -> Result<Self, String> {
        let faces = files
            .into_iter()
            .map(Font::from_owned)
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_faces(faces)
    }

    fn from_faces(faces: Vec<Font>) -> Result<Self, String> {
        let math = faces.first().ok_or("no math font")?;
        let table = math
            .face
            .tables()
            .math
            .ok_or("the math font has no MATH table")?;
        let consts = table.constants.ok_or("the MATH table has no constants")?;
        let upem = math.upem;
        let em = |v: ttf_parser::math::MathValue| f32::from(v.value) / upem;
        let c = Constants {
            script: f32::from(consts.script_percent_scale_down()) / 100.0,
            script_script: f32::from(consts.script_script_percent_scale_down()) / 100.0,
            delimited_min: f32::from(consts.delimited_sub_formula_min_height()) / upem,
            display_op_min: f32::from(consts.display_operator_min_height()) / upem,
            axis: em(consts.axis_height()),
            accent_base: em(consts.accent_base_height()),
            sub_down: em(consts.subscript_shift_down()),
            sub_top_max: em(consts.subscript_top_max()),
            sub_drop_min: em(consts.subscript_baseline_drop_min()),
            sup_up: em(consts.superscript_shift_up()),
            sup_up_cramped: em(consts.superscript_shift_up_cramped()),
            sup_bottom_min: em(consts.superscript_bottom_min()),
            sup_drop_max: em(consts.superscript_baseline_drop_max()),
            sub_sup_gap: em(consts.sub_superscript_gap_min()),
            sup_bottom_max_with_sub: em(consts.superscript_bottom_max_with_subscript()),
            space_after_script: em(consts.space_after_script()),
            upper_gap: em(consts.upper_limit_gap_min()),
            upper_rise: em(consts.upper_limit_baseline_rise_min()),
            lower_gap: em(consts.lower_limit_gap_min()),
            lower_drop: em(consts.lower_limit_baseline_drop_min()),
            num_up: em(consts.fraction_numerator_shift_up()),
            num_up_display: em(consts.fraction_numerator_display_style_shift_up()),
            den_down: em(consts.fraction_denominator_shift_down()),
            den_down_display: em(consts.fraction_denominator_display_style_shift_down()),
            num_gap: em(consts.fraction_numerator_gap_min()),
            num_gap_display: em(consts.fraction_num_display_style_gap_min()),
            rule: em(consts.fraction_rule_thickness()),
            den_gap: em(consts.fraction_denominator_gap_min()),
            den_gap_display: em(consts.fraction_denom_display_style_gap_min()),
            overbar_gap: em(consts.overbar_vertical_gap()),
            overbar_rule: em(consts.overbar_rule_thickness()),
            overbar_extra: em(consts.overbar_extra_ascender()),
            underbar_gap: em(consts.underbar_vertical_gap()),
            underbar_rule: em(consts.underbar_rule_thickness()),
            underbar_extra: em(consts.underbar_extra_descender()),
            radical_gap: em(consts.radical_vertical_gap()),
            radical_gap_display: em(consts.radical_display_style_vertical_gap()),
            radical_rule: em(consts.radical_rule_thickness()),
            radical_extra: em(consts.radical_extra_ascender()),
            stretch_gap_above: em(consts.stretch_stack_gap_above_min()),
            stretch_gap_below: em(consts.stretch_stack_gap_below_min()),
        };
        let overlap = table
            .variants
            .map_or(0.0, |v| f32::from(v.min_connector_overlap) / upem);
        Ok(Self {
            faces,
            c,
            overlap,
            metrics: RefCell::default(),
        })
    }

    /// Resolve `c` in `font`, falling back to `MATH`.
    pub fn glyph(&self, font: FontId, c: char) -> Option<(FontId, u16)> {
        if let Some(face) = self.faces.get(usize::from(font))
            && let Some(id) = face.face.glyph_index(c)
        {
            return Some((font, id.0));
        }
        self.faces
            .get(usize::from(MATH))
            .and_then(|f| f.face.glyph_index(c))
            .map(|id| (MATH, id.0))
    }

    /// Cached advance, ink bounding box, and italic correction of a glyph in `em`.
    pub fn metrics(&self, font: FontId, gid: u16) -> Metrics {
        if let Some(m) = self.metrics.borrow().get(&(font, gid)) {
            return *m;
        }
        let Some(f) = self.faces.get(usize::from(font)) else {
            return Metrics::default();
        };
        let id = GlyphId(gid);
        let u = f.upem;
        let advance = f32::from(f.face.glyph_hor_advance(id).unwrap_or(0)) / u;
        let ink = f.face.glyph_bounding_box(id);
        let italic = if font == MATH {
            f.face
                .tables()
                .math
                .and_then(|t| t.glyph_info)
                .and_then(|g| g.italic_corrections)
                .and_then(|i| i.get(id))
                .map_or(0.0, |v| f32::from(v.value) / u)
        } else {
            0.0
        };
        let m = match ink {
            Some(b) => Metrics {
                advance,
                left: f32::from(b.x_min) / u,
                right: f32::from(b.x_max) / u,
                height: f32::from(b.y_max) / u,
                depth: -f32::from(b.y_min) / u,
                italic,
            },
            None => Metrics {
                advance,
                italic,
                ..Metrics::default()
            },
        };
        self.metrics.borrow_mut().insert((font, gid), m);
        m
    }

    /// Top accent attachment point of a `MATH` glyph in `em`.
    pub fn accent_attach(&self, gid: u16) -> Option<f32> {
        let f = self.faces.get(usize::from(MATH))?;
        f.face
            .tables()
            .math
            .and_then(|t| t.glyph_info)
            .and_then(|g| g.top_accent_attachments)
            .and_then(|a| a.get(GlyphId(gid)))
            .map(|v| f32::from(v.value) / f.upem)
    }

    /// Size variants and connector assembly of a `MATH` glyph (`horizontal` or vertical).
    pub fn construction(&self, gid: u16, horizontal: bool) -> Construction {
        let Some(f) = self.faces.get(usize::from(MATH)) else {
            return Construction::default();
        };
        let u = f.upem;
        let Some(variants) = f.face.tables().math.and_then(|t| t.variants) else {
            return Construction::default();
        };
        let set = if horizontal {
            variants.horizontal_constructions
        } else {
            variants.vertical_constructions
        };
        let Some(c) = set.get(GlyphId(gid)) else {
            return Construction::default();
        };
        Construction {
            variants: c
                .variants
                .into_iter()
                .map(|v| (v.variant_glyph.0, f32::from(v.advance_measurement) / u))
                .collect(),
            parts: c
                .assembly
                .map(|a| {
                    a.parts
                        .into_iter()
                        .map(|p| Part {
                            gid: p.glyph_id.0,
                            start: f32::from(p.start_connector_length) / u,
                            end: f32::from(p.end_connector_length) / u,
                            advance: f32::from(p.full_advance) / u,
                            extender: p.part_flags.extender(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}
