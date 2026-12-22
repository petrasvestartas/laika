//! Zero-allocation expression evaluator over named 3D points (`mid`, `lerp`, `len`,
//! `dist`, `unit`, `norm`, `sqrt`, `abs`, `x`/`y`/`z`) and `{=expr:.k}` TeX interpolation.

use crate::deck_types::{Pos, Scalar};

/// Most brackets and minus signs in one expression; each may nest one call deeper on the stack.
const MAX_NESTING: usize = 128;
/// An `f64` has at most 17 meaningful decimal digits.
const MAX_DIGITS: usize = 17;

#[derive(Clone, Copy, Debug)]
pub enum Val {
    S(f64),
    V([f64; 3]),
}

pub trait Points {
    fn point(&self, name: &str) -> Option<[f64; 3]>;
}

struct Parser<'a, T: Points> {
    src: &'a str,
    at: usize,
    pts: &'a T,
}

fn add(a: Val, b: Val, sign: f64) -> Result<Val, String> {
    match (a, b) {
        (Val::S(a), Val::S(b)) => Ok(Val::S(a + sign * b)),
        (Val::V(a), Val::V(b)) => Ok(Val::V(core::array::from_fn(|i| a[i] + sign * b[i]))),
        _ => Err("cannot add a number and a point".into()),
    }
}

fn mul(a: Val, b: Val, div: bool) -> Result<Val, String> {
    let apply = |x: f64, y: f64| if div { x / y } else { x * y };
    match (a, b) {
        (Val::S(x), Val::S(y)) => Ok(Val::S(apply(x, y))),
        (Val::V([x, y, z]), Val::S(s)) => Ok(Val::V([apply(x, s), apply(y, s), apply(z, s)])),
        (Val::S(s), Val::V([x, y, z])) if !div => Ok(Val::V([s * x, s * y, s * z])),
        _ => Err("cannot multiply two points".into()),
    }
}

impl<'a, T: Points> Parser<'a, T> {
    fn peek_char(&self) -> Option<char> {
        self.src.get(self.at..)?.chars().next()
    }

    fn skip_space(&mut self) {
        while let Some(c) = self.peek_char() {
            if c.is_whitespace() {
                self.at += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn eat(&mut self, want: u8) -> bool {
        self.skip_space();
        if self.src.as_bytes().get(self.at) == Some(&want) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Result<Val, String> {
        let mut v = self.term()?;
        loop {
            if self.eat(b'+') {
                v = add(v, self.term()?, 1.0)?;
            } else if self.eat(b'-') {
                v = add(v, self.term()?, -1.0)?;
            } else {
                return Ok(v);
            }
        }
    }

    fn term(&mut self) -> Result<Val, String> {
        let mut v = self.factor()?;
        loop {
            if self.eat(b'*') {
                v = mul(v, self.factor()?, false)?;
            } else if self.eat(b'/') {
                v = mul(v, self.factor()?, true)?;
            } else {
                return Ok(v);
            }
        }
    }

    fn scalar(&mut self) -> Result<f64, String> {
        match self.expr()? {
            Val::S(s) => Ok(s),
            Val::V(_) => Err("expected a number".into()),
        }
    }

    fn factor(&mut self) -> Result<Val, String> {
        if self.eat(b'-') {
            return mul(Val::S(-1.0), self.factor()?, false);
        }
        if self.eat(b'(') {
            let v = self.expr()?;
            self.eat(b')');
            return Ok(v);
        }
        if self.eat(b'[') {
            let x = self.scalar()?;
            self.eat(b',');
            let y = self.scalar()?;
            self.eat(b',');
            let z = self.scalar()?;
            self.eat(b']');
            return Ok(Val::V([x, y, z]));
        }
        let start = self.at;
        let c = self.peek_char().ok_or("unexpected end")?;
        let bytes = self.src.as_bytes();
        if c.is_ascii_digit() || c == '.' {
            while let Some(&b) = bytes.get(self.at) {
                if b.is_ascii_digit() || matches!(b, b'.' | b'e') {
                    self.at += 1;
                } else {
                    break;
                }
            }
            let t = &self.src[start..self.at];
            return match t.parse() {
                Ok(number) => Ok(Val::S(number)),
                Err(_) => Err(format!("bad number {t}")),
            };
        }
        while let Some(ch) = self.peek_char() {
            if ch.is_alphanumeric() || ch == '_' {
                self.at += ch.len_utf8();
            } else {
                break;
            }
        }
        let name = &self.src[start..self.at];
        if name.is_empty() {
            return Err(format!("unexpected `{c}`"));
        }
        if self.eat(b'(') {
            let mut args = [Val::S(0.0); 4];
            let mut argc = 0_usize;
            if !self.eat(b')') {
                loop {
                    let arg = self.expr()?;
                    if let Some(slot) = args.get_mut(argc) {
                        *slot = arg;
                    }
                    argc += 1;
                    if self.eat(b')') {
                        break;
                    }
                    if !self.eat(b',') {
                        return Err(format!("{name}(...) is not closed"));
                    }
                }
            }
            return eval_call(name, &args[..argc.min(args.len())]);
        }
        match self.pts.point(name) {
            Some(point) => Ok(Val::V(point)),
            None => Err(format!("unknown point {name}")),
        }
    }
}

fn eval_call(name: &str, args: &[Val]) -> Result<Val, String> {
    let v = |i: usize| match args.get(i) {
        Some(Val::V(v)) => Ok(*v),
        _ => Err(format!("{name} expects a point as argument {}", i + 1)),
    };
    let s = |i: usize| match args.get(i) {
        Some(Val::S(s)) => Ok(*s),
        _ => Err(format!("{name} expects a number as argument {}", i + 1)),
    };
    let norm = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    Ok(match name {
        "x" => Val::S(v(0)?[0]),
        "y" => Val::S(v(0)?[1]),
        "z" => Val::S(v(0)?[2]),
        "len" | "dist" => {
            let (a, b) = (v(0)?, v(1)?);
            Val::S(norm(core::array::from_fn(|i| b[i] - a[i])))
        }
        "mid" => {
            let (a, b) = (v(0)?, v(1)?);
            Val::V(core::array::from_fn(|i| (a[i] + b[i]) / 2.0))
        }
        "lerp" => {
            let (a, b, t) = (v(0)?, v(1)?, s(2)?);
            Val::V(core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t))
        }
        "unit" => {
            let a = v(0)?;
            let l = norm(a).max(1e-12);
            Val::V(a.map(|x| x / l))
        }
        "norm" => Val::S(norm(v(0)?)),
        "sqrt" => Val::S(s(0)?.sqrt()),
        "abs" => Val::S(s(0)?.abs()),
        _ => return Err(format!("unknown function {name}")),
    })
}

pub fn eval<T: Points>(src: &str, pts: &T) -> Result<Val, String> {
    let nesting = src.matches(['(', '[', '-']).count();
    if nesting > MAX_NESTING {
        return Err(format!("expression has more than {MAX_NESTING} brackets"));
    }
    let mut parser = Parser { src, at: 0, pts };
    let v = parser.expr()?;
    parser.skip_space();
    if let Some(rest) = parser.peek_char() {
        return Err(format!("unexpected `{rest}` in `{src}`"));
    }
    Ok(v)
}

pub fn position<T: Points>(pos: &Pos, pts: &T) -> Result<[f64; 3], String> {
    match pos {
        Pos::Name(n) => pts.point(n).ok_or_else(|| format!("unknown point {n}")),
        Pos::Abs(c) => {
            let mut out = [0.0; 3];
            for (i, s) in c.iter().enumerate() {
                out[i] = match s {
                    Scalar::N(x) => *x,
                    Scalar::E(e) => match eval(e, pts)? {
                        Val::S(x) => x,
                        Val::V(_) => return Err(format!("`{e}` is a point, not a coordinate")),
                    },
                };
            }
            Ok(out)
        }
        Pos::Expr(e) => match eval(e, pts)? {
            Val::V(v) => Ok(v),
            Val::S(_) => Err(format!("`{e}` is a number, not a point")),
        },
    }
}

pub fn fill<T: Points>(tex: &str, pts: &T) -> String {
    if !tex.contains("{=") {
        return tex.to_owned();
    }
    let (mut out, mut rest) = (String::new(), tex);
    while let Some(start) = rest.find("{=") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let (expr, digits) = match after[..end].rsplit_once(":.") {
            Some((e, d)) => (e, d.parse().unwrap_or(3).min(MAX_DIGITS)),
            None => (&after[..end], 3),
        };
        let text = match eval(expr, pts) {
            Ok(Val::S(x)) => {
                let rounds_to_zero = x.abs() < 0.5 * 10_f64.powi(-(digits as i32));
                format!("{:.digits$}", if rounds_to_zero { 0.0 } else { x })
            }
            Ok(Val::V(v)) => format!("({:.digits$}, {:.digits$}, {:.digits$})", v[0], v[1], v[2]),
            Err(_) => "?".into(),
        };
        out.push_str(&text);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}
