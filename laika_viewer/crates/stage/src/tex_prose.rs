//! Top-level TeX entry points: display/inline `typeset`, wrapped `prose` with inline
//! `$math$` and `**bold**`, and monospace `code` blocks with dimmed `#` comments.

use crate::font::{Fonts, MONO, TEXT};
use crate::tex_box::{Ctx, MBox, finish};
use crate::tex_parse::parse;
use crate::tex_types::{Expr, Rgba, Style};
use std::collections::HashMap;

/// Lay out a TeX formula in display style (`inline == false`) or text style (`inline == true`).
pub fn typeset(f: &Fonts, src: &str, palette: &HashMap<String, Rgba>, inline: bool) -> Expr {
    let (nodes, parts, unknown) = parse(src, palette);
    let ctx = Ctx { f };
    let st = if inline { Style::TEXT } else { Style::DISPLAY };
    let mut e = finish(ctx.list(&nodes, st), parts);
    e.unknown = unknown;
    e
}

/// Lay out running prose with inline `$math$` and `**bold**`, wrapped at `width` `em`.
pub fn prose(
    f: &Fonts,
    src: &str,
    palette: &HashMap<String, Rgba>,
    width: f32,
    center: bool,
) -> Expr {
    let mut unknown: Vec<String> = Vec::new();
    let ctx = Ctx { f };
    let mut words: Vec<(MBox, bool)> = Vec::new();
    let (mut bold, mut space) = (false, false);
    let mut parts: Vec<String> = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut word = String::new();
    let flush = |word: &mut String, words: &mut Vec<(MBox, bool)>, space: &mut bool, bold: bool| {
        if !word.is_empty() {
            words.push((ctx.text_box(word, bold, Style::TEXT), *space));
            word.clear();
            *space = false;
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '$' {
            flush(&mut word, &mut words, &mut space, bold);
            let mut end = i + 1;
            while end < chars.len() && chars[end] != '$' {
                end += 1;
            }
            let tex_src: String = chars[i + 1..end].iter().collect();
            let (nodes, tex_parts, tex_unknown) = parse(&tex_src, palette);
            let offset = parts.len() as u16;
            unknown.extend(tex_unknown);
            parts.extend(tex_parts);
            let mut b = ctx.list(&nodes, Style::TEXT);
            for prim in &mut b.items {
                prim.part = prim.part.map(|id| id + offset);
            }
            words.push((b, space));
            space = false;
            i = end + 1;
            continue;
        }
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            flush(&mut word, &mut words, &mut space, bold);
            bold = !bold;
            i += 2;
            continue;
        }
        if c.is_whitespace() {
            flush(&mut word, &mut words, &mut space, bold);
            space = true;
            i += 1;
            continue;
        }
        word.push(c);
        i += 1;
    }
    flush(&mut word, &mut words, &mut space, bold);

    let gap = f
        .glyph(TEXT, ' ')
        .map_or(0.333, |(fo, g)| f.metrics(fo, g).advance);
    let mut lines: Vec<Vec<(MBox, f32)>> = vec![Vec::new()];
    let mut x = 0.0;
    for (b, sp) in words {
        let lead = if sp && x > 0.0 { gap } else { 0.0 };
        if x > 0.0 && x + lead + b.w > width {
            lines.push(Vec::new());
            x = 0.0;
        }
        let lead = if x > 0.0 && sp { gap } else { 0.0 };
        let w = b.w;
        if let Some(last_line) = lines.last_mut() {
            last_line.push((b, x + lead));
        }
        x += lead + w;
    }
    let mut widths: Vec<f32> = Vec::with_capacity(lines.len());
    let mut full = 0.0_f32;
    for line in &lines {
        // A line ends where its last word ends.
        let width = match line.last() {
            Some((b, at)) => at + b.w,
            None => 0.0,
        };
        widths.push(width);
        full = full.max(width);
    }
    let mut out = MBox {
        w: full,
        ..MBox::default()
    };
    let (mut baseline, mut prev_d) = (0.0_f32, 0.0_f32);
    for (li, line) in lines.into_iter().enumerate() {
        let (mut h, mut d) = (0.70_f32, 0.22_f32);
        for (b, _) in &line {
            h = h.max(b.h);
            d = d.max(b.d);
        }
        if li == 0 {
            out.h = h;
        } else {
            baseline += (prev_d + h + 0.28).max(1.3);
        }
        let dx = if center {
            (full - widths[li]) / 2.0
        } else {
            0.0
        };
        for (b, at) in line {
            out.put(b, dx + at, -baseline);
        }
        out.d = baseline + d;
        prev_d = d;
    }
    let mut e = finish(out, parts);
    e.unknown = unknown;
    e.align = None;
    e
}

/// Lay out program source in `NewCMMono10-Book`, dimming `#` comments.
pub fn code(f: &Fonts, src: &str, palette: &HashMap<String, Rgba>) -> Expr {
    let ctx = Ctx { f };
    let glyph = |c: char| f.glyph(MONO, c);
    let advance = glyph('m').map_or(0.5, |(font, gid)| f.metrics(font, gid).advance);
    let line_height = 1.3_f32;
    let mut out = MBox {
        h: 0.75,
        ..MBox::default()
    };
    let lines: Vec<&str> = src.trim_end().lines().collect();
    for (row, line) in lines.iter().enumerate() {
        let comment = line.find('#').unwrap_or(line.len());
        let comment_cols = line[..comment].chars().count();
        for (col, c) in line.chars().enumerate() {
            if c == ' ' {
                continue;
            }
            let Some((font, gid)) = glyph(c) else {
                continue;
            };
            let mut cell = ctx.glyph(font, gid, 1.0);
            if col >= comment_cols {
                cell.tag(palette.get("dim").copied(), None);
            }
            out.put(cell, col as f32 * advance, -(row as f32) * line_height);
        }
        out.w = out.w.max(line.chars().count() as f32 * advance);
    }
    out.d = lines.len().saturating_sub(1) as f32 * line_height + 0.25;
    let mut e = finish(out, Vec::new());
    e.align = None;
    e
}
