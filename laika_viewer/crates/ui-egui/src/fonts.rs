//! Bundled SIL OFL 1.1 `Noto Sans` + `Noto Sans Symbols` UI font installation for `egui`.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// Primary Latin / Lithuanian / German / CAD label subset (`51 KB`).
pub const NOTO_SANS_SUBSET: &[u8] =
    include_bytes!("../../../assets/text/NotoSans-Regular.subset.ttf");

/// Geometric symbol fallback (`■`, `⏵`, `◻`, `⏳`, `⌘`).
pub const NOTO_SYMBOLS2_SUBSET: &[u8] =
    include_bytes!("../../../assets/text/NotoSansSymbols2-Regular.subset.ttf");

/// Technical arrow & gear symbol fallback (`→`, `⚙`).
pub const NOTO_SYMBOLS_SUBSET: &[u8] =
    include_bytes!("../../../assets/text/NotoSansSymbols-Regular.subset.ttf");

/// Build `FontDefinitions` placing `Noto Sans` and its symbol subsets first in both
/// `Proportional` and `Monospace` font families while retaining fallback glyphs at the tail.
pub fn font_definitions() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let bundled = [
        ("Noto Sans", NOTO_SANS_SUBSET),
        ("Noto Sans Symbols 2", NOTO_SYMBOLS2_SUBSET),
        ("Noto Sans Symbols", NOTO_SYMBOLS_SUBSET),
    ];

    for (idx, (name, bytes)) in bundled.into_iter().enumerate() {
        defs.font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            let list = defs.families.entry(family).or_default();
            list.retain(|existing| existing != name);
            let pos = idx.min(list.len());
            list.insert(pos, name.to_owned());
        }
    }
    defs
}

/// Install `Noto Sans` typography onto `ctx`.
pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_noto_sans_subsets_have_valid_sfnt_headers_and_lead_families() {
        for bytes in [NOTO_SANS_SUBSET, NOTO_SYMBOLS2_SUBSET, NOTO_SYMBOLS_SUBSET] {
            assert!(bytes.len() > 1_000);
            assert_eq!(&bytes[0..4], &[0x00, 0x01, 0x00, 0x00]);
        }
        let defs = font_definitions();
        let prop = defs.families.get(&FontFamily::Proportional).unwrap();
        assert_eq!(prop.first().map(String::as_str), Some("Noto Sans"));
    }
}
