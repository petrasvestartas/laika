//! TeX `\command` dispatch (`\frac`, `\sqrt`, `\left..\right`, `\mathbf`, accents,
//! braces, `\boxed`, `\cancel`, `\xrightarrow`, `\textcolor`, and unknown-command reporting).

use crate::tex_lexer::hex;
use crate::tex_parse::Parser;
use crate::tex_symbols::{big, space, symbol};
use crate::tex_types::{Node, Rgba, Style, Tok, Variant};

impl Parser<'_> {
    pub(crate) fn color_arg(&mut self) -> Rgba {
        let name = self.raw_arg();
        self.palette
            .get(name.trim())
            .copied()
            .or_else(|| hex(&name))
            .unwrap_or([1.0, 1.0, 1.0, 1.0])
    }

    fn raw_arg(&mut self) -> String {
        match self.next() {
            Some(Tok::Raw(s)) => s,
            Some(Tok::Open) => {
                let (mut depth, mut s) = (1_i32, String::new());
                while let Some(t) = self.next() {
                    match t {
                        Tok::Open => {
                            depth += 1;
                            s.push('{');
                        }
                        Tok::Close if depth == 1 => break,
                        Tok::Close => {
                            depth -= 1;
                            s.push('}');
                        }
                        Tok::Ch(c) => s.push(c),
                        Tok::Cmd(c) => s.push_str(&format!("\\{c}")),
                        Tok::Sup => s.push('^'),
                        Tok::Sub => s.push('_'),
                        Tok::Amp => s.push('&'),
                        Tok::PartOpen => s.push_str("{{"),
                        Tok::PartClose => s.push_str("}}"),
                        Tok::Raw(r) => s.push_str(&format!("{{{r}}}")),
                    }
                }
                s
            }
            Some(Tok::Ch(c)) => c.to_string(),
            Some(Tok::Cmd(c)) => c,
            _ => String::new(),
        }
    }

    /// Parse a `\name` control sequence into an AST `Node`, recording unknown commands.
    pub(crate) fn command(&mut self, name: &str, variant: Variant) -> Option<Node> {
        if let Some(c) = symbol(name) {
            let v = if c.is_ascii() {
                Variant::Upright
            } else {
                variant
            };
            return Some(Node::Char(c, v));
        }
        if let Some(s) = space(name) {
            return Some(Node::Space(s));
        }
        if let Some((size, class)) = big(name) {
            let c = self.delim()?;
            return Some(Node::Big(c, size, class));
        }
        Some(match name {
            "frac" | "dfrac" | "tfrac" => {
                let num = self.arg_list(variant);
                let den = self.arg_list(variant);
                let style = match name {
                    "dfrac" => Some(Style::DISPLAY),
                    "tfrac" => Some(Style::TEXT),
                    _ => None,
                };
                Node::Frac { num, den, style }
            }
            "sqrt" => Node::Sqrt(self.arg_list(variant)),
            "left" => {
                let left = self.delim();
                let body = self.list(variant);
                let right = if self.peek() == Some(&Tok::Cmd("right".into())) {
                    self.pos += 1;
                    self.delim()
                } else {
                    None
                };
                Node::Delim { left, right, body }
            }
            "mathbf" => Node::Group(self.arg_list(Variant::Bold)),
            "boldsymbol" | "bm" => Node::Group(self.arg_list(Variant::BoldItalic)),
            "mathrm" | "mathup" => Node::Group(self.arg_list(Variant::Upright)),
            "mathit" => Node::Group(self.arg_list(Variant::Italic)),
            "text" | "textrm" | "mbox" => Node::Text(self.raw_arg(), false),
            "textbf" => Node::Text(self.raw_arg(), true),
            "operatorname" => Node::OpWord(self.raw_arg(), false),
            "sum" => Node::OpGlyph('∑', true),
            "prod" => Node::OpGlyph('∏', true),
            "int" => Node::OpGlyph('∫', false),
            "lim" | "max" | "min" | "sup" | "inf" | "det" => Node::OpWord(name.into(), true),
            "cos" | "sin" | "tan" | "ln" | "log" | "exp" | "arccos" | "arcsin" | "arctan"
            | "diag" => Node::OpWord(name.into(), false),
            "hat" => Node::Accent('\u{302}', self.arg_list(variant), false),
            "widehat" => Node::Accent('\u{302}', self.arg_list(variant), true),
            "tilde" => Node::Accent('\u{303}', self.arg_list(variant), false),
            "bar" => Node::Accent('\u{304}', self.arg_list(variant), false),
            "dot" => Node::Accent('\u{307}', self.arg_list(variant), false),
            "ddot" => Node::Accent('\u{308}', self.arg_list(variant), false),
            "vec" => Node::Accent('\u{20D7}', self.arg_list(variant), false),
            "overrightarrow" => Node::Accent('\u{20D7}', self.arg_list(variant), true),
            "overline" => Node::Overline(self.arg_list(variant)),
            "underline" => Node::Underline(self.arg_list(variant)),
            "underbrace" => Node::Brace {
                body: self.arg_list(variant),
                label: None,
                under: true,
            },
            "overbrace" => Node::Brace {
                body: self.arg_list(variant),
                label: None,
                under: false,
            },
            "cancel" | "bcancel" | "xcancel" => Node::Cancel(self.arg_list(variant)),
            "xrightarrow" => Node::XArrow(self.arg_list(variant), '→'),
            "xleftarrow" => Node::XArrow(self.arg_list(variant), '←'),
            "phantom" => Node::Phantom(self.arg_list(variant)),
            "boxed" => Node::Boxed(self.arg_list(variant)),
            "displaystyle" => Node::StyleSet(Style::DISPLAY),
            "textstyle" => Node::StyleSet(Style::TEXT),
            "scriptstyle" => Node::StyleSet(Style {
                level: 2,
                cramped: false,
            }),
            "textcolor" => {
                let rgba = self.color_arg();
                let mut nodes = vec![Node::ColorPush(rgba)];
                nodes.extend(self.arg_list(variant));
                nodes.push(Node::ColorPop);
                Node::Group(nodes)
            }
            "limits" | "nolimits" | "notag" => Node::Space(0.0),
            "\\" => Node::Space(1.0),
            _ => {
                self.unknown.push(format!("\\{name}"));
                Node::Text(format!("\\{name}"), false)
            }
        })
    }
}
