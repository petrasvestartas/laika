//! TeX tokenizer (`O(1)` incremental `{{part}}` depth tracking), key normalizer, and
//! `#rrggbb[aa]` colour parser.

use crate::tex_types::{Rgba, Tok};

/// Commands whose braced argument is preserved verbatim as raw text.
const RAW: [&str; 5] = ["text", "textrm", "textbf", "mbox", "operatorname"];

/// Split TeX source into tokens, preserving raw `\text{...}` payloads and `{{...}}` part spans.
pub(crate) fn lex(src: &str) -> Vec<Tok> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut part_depth = 0_i32;
    let mut braces: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let Some(c) = src[i..].chars().next() else {
            break;
        };
        match c {
            '\\' => {
                i += 1;
                if i >= bytes.len() {
                    break;
                }
                if bytes[i].is_ascii_alphabetic() {
                    let start = i;
                    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let name = &src[start..i];
                    let raw = RAW.contains(&name);
                    out.push(Tok::Cmd(name.to_owned()));
                    if raw {
                        let mut j = i;
                        while j < bytes.len() && bytes[j] == b' ' {
                            j += 1;
                        }
                        if bytes.get(j) == Some(&b'{') {
                            let mut depth = 0_i32;
                            let mut k = j;
                            while k < bytes.len() {
                                if bytes[k] == b'{' {
                                    depth += 1;
                                } else if bytes[k] == b'}' {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                k += src[k..].chars().next().map_or(1, char::len_utf8);
                            }
                            out.push(Tok::Raw(src[j + 1..k.min(bytes.len())].to_owned()));
                            i = (k + 1).min(bytes.len());
                        }
                    }
                    continue;
                }
                if let Some(ch) = src[i..].chars().next() {
                    out.push(Tok::Cmd(ch.to_string()));
                    i += ch.len_utf8();
                    continue;
                }
            }
            '{' if bytes.get(i + 1) == Some(&b'{') => {
                part_depth += 1;
                braces.push(true);
                out.push(Tok::PartOpen);
                i += 2;
                continue;
            }
            '}' if bytes.get(i + 1) == Some(&b'}')
                && part_depth > 0
                && braces.last() != Some(&false) =>
            {
                part_depth -= 1;
                braces.pop();
                out.push(Tok::PartClose);
                i += 2;
                continue;
            }
            '{' => {
                braces.push(false);
                out.push(Tok::Open);
            }
            '}' => {
                braces.pop();
                out.push(Tok::Close);
            }
            '^' => out.push(Tok::Sup),
            '_' => out.push(Tok::Sub),
            '&' => out.push(Tok::Amp),
            '%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                i += 1;
                continue;
            }
            ch if ch.is_whitespace() => {}
            ch => out.push(Tok::Ch(ch)),
        }
        i += c.len_utf8();
    }
    out
}

/// Canonical whitespace-normalized key string of a token slice.
pub(crate) fn key_of(toks: &[Tok]) -> String {
    let mut s = String::new();
    for t in toks {
        match t {
            Tok::Cmd(c) => {
                s.push('\\');
                s.push_str(c);
                if c.chars().all(|ch| ch.is_ascii_alphabetic()) {
                    s.push(' ');
                }
            }
            Tok::Ch(c) => s.push(*c),
            Tok::Open => s.push('{'),
            Tok::Close => s.push('}'),
            Tok::Sup => s.push('^'),
            Tok::Sub => s.push('_'),
            Tok::PartOpen => s.push_str("{{"),
            Tok::PartClose => s.push_str("}}"),
            Tok::Amp => s.push('&'),
            Tok::Raw(r) => {
                s.push('{');
                s.push_str(r);
                s.push('}');
            }
        }
    }
    s.trim().to_owned()
}

/// Normalize TeX source so authors can reference `{{...}}` parts regardless of spacing.
pub fn normalize_key(src: &str) -> String {
    key_of(&lex(src))
}

/// Parse a `#rrggbb` or `#rrggbbaa` hex colour string into `0..=1` `Rgba`.
pub fn hex(text: &str) -> Option<Rgba> {
    let t = text.trim().trim_start_matches('#');
    let byte = |i: usize| {
        u8::from_str_radix(t.get(i..i + 2)?, 16)
            .ok()
            .map(|b| f32::from(b) / 255.0)
    };
    match t.len() {
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 1.0]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}
