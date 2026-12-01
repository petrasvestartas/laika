//! TeX tokenizer, `{{part}}` key normalizer, and `#rrggbb[aa]` colour parser.

use crate::tex_types::{Rgba, Tok};

/// Commands whose braced argument is preserved verbatim as raw text.
const RAW: [&str; 5] = ["text", "textrm", "textbf", "mbox", "operatorname"];

/// Split TeX source into tokens, preserving raw `\text{...}` payloads and `{{...}}` part spans.
pub(crate) fn lex(src: &str) -> Vec<Tok> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                if chars[i].is_ascii_alphabetic() {
                    let start = i;
                    while i < chars.len() && chars[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let name: String = chars[start..i].iter().collect();
                    let raw = RAW.contains(&name.as_str());
                    out.push(Tok::Cmd(name));
                    if raw {
                        let mut j = i;
                        while j < chars.len() && chars[j] == ' ' {
                            j += 1;
                        }
                        if chars.get(j) == Some(&'{') {
                            let mut depth = 0_i32;
                            let mut k = j;
                            while k < chars.len() {
                                if chars[k] == '{' {
                                    depth += 1;
                                } else if chars[k] == '}' {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                k += 1;
                            }
                            out.push(Tok::Raw(chars[j + 1..k.min(chars.len())].iter().collect()));
                            i = k + 1;
                        }
                    }
                    continue;
                }
                out.push(Tok::Cmd(chars[i].to_string()));
            }
            '{' if chars.get(i + 1) == Some(&'{') => {
                out.push(Tok::PartOpen);
                i += 1;
            }
            '}' if chars.get(i + 1) == Some(&'}') && part_depth(&out) > 0 => {
                out.push(Tok::PartClose);
                i += 1;
            }
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '^' => out.push(Tok::Sup),
            '_' => out.push(Tok::Sub),
            '&' => out.push(Tok::Amp),
            '%' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            c if c.is_whitespace() => {}
            c => out.push(Tok::Ch(c)),
        }
        i += 1;
    }
    out
}

/// Count unclosed `{{` part markers, ensuring `}}` closes inner `{...}` groups first.
fn part_depth(toks: &[Tok]) -> i32 {
    let mut depth = 0;
    let mut braces: Vec<bool> = Vec::new();
    for t in toks {
        match t {
            Tok::PartOpen => {
                depth += 1;
                braces.push(true);
            }
            Tok::PartClose => {
                depth -= 1;
                braces.pop();
            }
            Tok::Open => braces.push(false),
            Tok::Close => {
                braces.pop();
            }
            _ => {}
        }
    }
    if braces.last() == Some(&false) {
        0
    } else {
        depth
    }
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
