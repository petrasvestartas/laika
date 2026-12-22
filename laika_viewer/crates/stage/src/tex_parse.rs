//! Recursive-descent TeX parser turning `Tok` streams into `Node` ASTs with `{{part}}` keys.

use crate::tex_lexer::{key_of, lex};
use crate::tex_symbols::symbol;
use crate::tex_types::{Node, Rgba, Tok, Variant};
use std::collections::HashMap;

/// Deepest nesting of groups and scripts; more would overflow the call stack.
const MAX_DEPTH: usize = 64;

pub(crate) struct Parser<'a> {
    pub(crate) toks: Vec<Tok>,
    pub(crate) pos: usize,
    pub(crate) depth: usize,
    pub(crate) palette: &'a HashMap<String, Rgba>,
    pub(crate) parts: Vec<String>,
    pub(crate) unknown: Vec<String>,
}

impl Parser<'_> {
    pub(crate) fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    pub(crate) fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }

    /// Count one more nesting level; `false` at the limit, which is reported like an unknown command.
    fn enter(&mut self) -> bool {
        if self.depth < MAX_DEPTH {
            self.depth += 1;
            return true;
        }
        let message = "nested too deeply".to_owned();
        if !self.unknown.contains(&message) {
            self.unknown.push(message);
        }
        false
    }

    pub(crate) fn list(&mut self, variant: Variant) -> Vec<Node> {
        if !self.enter() {
            return Vec::new();
        }
        let nodes = self.list_inner(variant);
        self.depth -= 1;
        nodes
    }

    fn list_inner(&mut self, variant: Variant) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        let mut colored = 0_usize;
        while let Some(t) = self.peek().cloned() {
            match t {
                Tok::Close | Tok::PartClose => break,
                Tok::Cmd(ref c) if c == "right" => break,
                Tok::Sup | Tok::Sub => {
                    self.pos += 1;
                    let arg = self.arg(variant);
                    let base_at = out.iter().rposition(|n| !marker(n));
                    let base = base_at.map_or_else(|| Node::Group(Vec::new()), |i| out.remove(i));
                    let at = base_at.unwrap_or(out.len());
                    let node = match base {
                        Node::Brace {
                            body,
                            label: None,
                            under,
                        } if (t == Tok::Sub) == under => Node::Brace {
                            body,
                            label: Some(vec![arg]),
                            under,
                        },
                        Node::Scripts {
                            base,
                            mut sup,
                            mut sub,
                        } => {
                            if t == Tok::Sup && sup.is_none() {
                                sup = Some(Box::new(arg));
                            } else if t == Tok::Sub && sub.is_none() {
                                sub = Some(Box::new(arg));
                            } else {
                                out.insert(at, Node::Scripts { base, sup, sub });
                                let empty = Box::new(Node::Group(Vec::new()));
                                let (sup, sub) = script_slots(&t, arg);
                                out.insert(
                                    at + 1,
                                    Node::Scripts {
                                        base: empty,
                                        sup,
                                        sub,
                                    },
                                );
                                continue;
                            }
                            Node::Scripts { base, sup, sub }
                        }
                        base => {
                            let (sup, sub) = script_slots(&t, arg);
                            Node::Scripts {
                                base: Box::new(base),
                                sup,
                                sub,
                            }
                        }
                    };
                    out.insert(at, node);
                }
                Tok::Ch('\'') => {
                    self.pos += 1;
                    let mut primes = vec![Node::Char('′', Variant::Upright)];
                    while self.peek() == Some(&Tok::Ch('\'')) {
                        self.pos += 1;
                        primes.push(Node::Char('′', Variant::Upright));
                    }
                    // A base that already has a superscript stays; stacking on it would nest
                    // one level per prime.
                    let base = match out.pop() {
                        Some(done @ Node::Scripts { sup: Some(_), .. }) => {
                            out.push(done);
                            Node::Group(Vec::new())
                        }
                        Some(node) => node,
                        None => Node::Group(Vec::new()),
                    };
                    out.push(Node::Scripts {
                        base: Box::new(base),
                        sup: Some(Box::new(Node::Group(primes))),
                        sub: None,
                    });
                }
                Tok::Cmd(ref c) if c == "color" => {
                    self.pos += 1;
                    out.push(Node::ColorPush(self.color_arg()));
                    colored += 1;
                }
                _ => {
                    if let Some(node) = self.atom(variant) {
                        out.push(node);
                    }
                }
            }
        }
        out.extend((0..colored).map(|_| Node::ColorPop));
        out
    }

    pub(crate) fn arg(&mut self, variant: Variant) -> Node {
        if !self.enter() {
            return Node::Group(Vec::new());
        }
        let node = self.arg_inner(variant);
        self.depth -= 1;
        node
    }

    fn arg_inner(&mut self, variant: Variant) -> Node {
        match self.peek() {
            Some(Tok::Open) => {
                self.pos += 1;
                let list = self.list(variant);
                if self.peek() == Some(&Tok::Close) {
                    self.pos += 1;
                }
                Node::Group(list)
            }
            _ => self.atom(variant).unwrap_or(Node::Group(Vec::new())),
        }
    }

    pub(crate) fn arg_list(&mut self, variant: Variant) -> Vec<Node> {
        match self.arg(variant) {
            Node::Group(list) => list,
            other => vec![other],
        }
    }

    pub(crate) fn delim(&mut self) -> Option<char> {
        match self.next() {
            Some(Tok::Ch('.')) => None,
            Some(Tok::Ch(c)) => Some(c),
            Some(Tok::Cmd(c)) => symbol(&c),
            _ => None,
        }
    }

    pub(crate) fn atom(&mut self, variant: Variant) -> Option<Node> {
        let t = self.next()?;
        Some(match t {
            Tok::Ch(c) => Node::Char(c, variant),
            Tok::Amp => Node::Align,
            Tok::Open => {
                let list = self.list(variant);
                if self.peek() == Some(&Tok::Close) {
                    self.pos += 1;
                }
                Node::Group(list)
            }
            Tok::PartOpen => {
                let start = self.pos;
                let id = self.parts.len() as u16;
                self.parts.push(String::new());
                let list = self.list(variant);
                let key = key_of(&self.toks[start..self.pos]);
                if let Some(slot) = self.parts.get_mut(usize::from(id)) {
                    *slot = key;
                }
                if self.peek() == Some(&Tok::PartClose) {
                    self.pos += 1;
                }
                let mut nodes = vec![Node::PartPush(id)];
                nodes.extend(list);
                nodes.push(Node::PartPop);
                Node::Group(nodes)
            }
            Tok::Close | Tok::PartClose | Tok::Sup | Tok::Sub | Tok::Raw(_) => return None,
            Tok::Cmd(name) => return self.command(&name, variant),
        })
    }
}

fn script_slots(t: &Tok, arg: Node) -> (Option<Box<Node>>, Option<Box<Node>>) {
    let script = Some(Box::new(arg));
    if *t == Tok::Sup {
        (script, None)
    } else {
        (None, script)
    }
}

pub(crate) fn marker(n: &Node) -> bool {
    matches!(
        n,
        Node::ColorPush(_)
            | Node::ColorPop
            | Node::PartPush(_)
            | Node::PartPop
            | Node::Align
            | Node::StyleSet(_)
    )
}

pub(crate) fn parse(
    src: &str,
    palette: &HashMap<String, Rgba>,
) -> (Vec<Node>, Vec<String>, Vec<String>) {
    let mut p = Parser {
        toks: lex(src),
        pos: 0,
        depth: 0,
        palette,
        parts: Vec::new(),
        unknown: Vec::new(),
    };
    let mut nodes = Vec::new();
    while p.pos < p.toks.len() {
        nodes.extend(p.list(Variant::Italic));
        p.pos += 1;
    }
    (nodes, p.parts, p.unknown)
}
