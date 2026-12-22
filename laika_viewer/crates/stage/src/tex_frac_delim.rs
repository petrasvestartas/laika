//! OpenType `MATH` fractions, radicals, delimited groups, scripts, and display limits.

use crate::tex_box::{Ctx, MBox, rect};
use crate::tex_types::{Class, Node, Style};

impl Ctx<'_> {
    pub(crate) fn frac(&self, num: &[Node], den: &[Node], style: Option<Style>, st: Style) -> MBox {
        let f = self.f;
        let c = &f.c;
        let fs = style.unwrap_or(st);
        let display = fs.level == 0;
        let fsc = fs.scale(f);
        let nb = self.list(num, fs.num());
        let db = self.list(den, fs.den());
        let t = c.rule * fsc;
        let axis = c.axis * fsc;
        let mut u = if display { c.num_up_display } else { c.num_up } * fsc;
        let mut v = if display {
            c.den_down_display
        } else {
            c.den_down
        } * fsc;
        let gn = if display {
            c.num_gap_display
        } else {
            c.num_gap
        } * fsc;
        let gd = if display {
            c.den_gap_display
        } else {
            c.den_gap
        } * fsc;
        u = u.max(axis + t / 2.0 + gn + nb.d);
        v = v.max(db.h + gd - (axis - t / 2.0));
        let pad = 0.12 * fsc;
        let w = nb.w.max(db.w);
        let mut b = MBox {
            w: w + 2.0 * pad,
            h: u + nb.h,
            d: v + db.d,
            class: Some(Class::Inner),
            ..MBox::default()
        };
        let (nw, dw) = (nb.w, db.w);
        b.put(nb, pad + (w - nw) / 2.0, u);
        b.put(db, pad + (w - dw) / 2.0, -v);
        b.items.push(rect(pad, axis + t / 2.0, w, t));
        b
    }

    pub(crate) fn sqrt(&self, body: &[Node], st: Style) -> MBox {
        let c = &self.f.c;
        let s = st.scale(self.f);
        let bb = self.list(body, st.cramp());
        let gap = if st.level == 0 {
            c.radical_gap_display
        } else {
            c.radical_gap
        } * s;
        let t = c.radical_rule * s;
        let rad = self.stretch_v('√', bb.h + bb.d + gap + t, s, false);
        let top = bb.h + gap + t;
        let (rh, rw, bw) = (rad.h, rad.w, bb.w);
        let lift = top - rh;
        let mut b = MBox {
            w: rw + bw + 0.06 * s,
            h: top + c.radical_extra * s,
            d: bb.d.max(rad.d - lift),
            class: Some(Class::Ord),
            ..MBox::default()
        };
        b.put(rad, 0.0, lift);
        b.put(bb, rw, 0.0);
        b.items.push(rect(rw - 0.02 * s, top, bw + 0.06 * s, t));
        b
    }

    pub(crate) fn delim_box(
        &self,
        left: Option<char>,
        right: Option<char>,
        body: &[Node],
        st: Style,
    ) -> MBox {
        let c = &self.f.c;
        let s = st.scale(self.f);
        let bb = self.list(body, st);
        let axis = c.axis * s;
        let delta = (bb.h - axis).max(bb.d + axis);
        let size = (2.0 * delta * 0.901)
            .max(2.0 * delta - 0.5 * s)
            .max(c.delimited_min * s);
        let mut b = MBox {
            class: Some(Class::Inner),
            ..MBox::default()
        };
        let mut x = 0.0;
        let put = |b: &mut MBox, d: MBox, x: &mut f32| {
            b.h = b.h.max(d.h);
            b.d = b.d.max(d.d);
            let w = d.w;
            b.put(d, *x, 0.0);
            *x += w;
        };
        if let Some(l) = left {
            put(&mut b, self.stretch_v(l, size, s, true), &mut x);
        } else {
            x += 0.12 * s;
        }
        put(&mut b, bb, &mut x);
        if let Some(r) = right {
            put(&mut b, self.stretch_v(r, size, s, true), &mut x);
        } else {
            x += 0.12 * s;
        }
        b.w = x;
        b
    }

    pub(crate) fn scripts(
        &self,
        base: &Node,
        sup: Option<&Node>,
        sub: Option<&Node>,
        st: Style,
    ) -> MBox {
        let f = self.f;
        let c = &f.c;
        let s = st.scale(f);
        let limits =
            st.level == 0 && matches!(base, Node::OpGlyph(_, true) | Node::OpWord(_, true));
        let bb = self.node(base, st);
        if limits {
            return self.limits_box(bb, sup, sub, st);
        }
        let up = sup.map(|n| self.node(n, st.sup()));
        let dn = sub.map(|n| self.node(n, st.sub()));
        let (mut u, mut v) = if bb.single.is_some() {
            (0.0, 0.0)
        } else {
            let ss = st.sup().scale(f);
            (bb.h - c.sup_drop_max * ss, bb.d + c.sub_drop_min * ss)
        };
        let (italic, bw) = (bb.italic, bb.w);
        let mut b = MBox {
            h: bb.h,
            d: bb.d,
            class: bb.class,
            ..MBox::default()
        };
        b.put(bb, 0.0, 0.0);
        let after = c.space_after_script * s;
        let sup_shift = if st.cramped {
            c.sup_up_cramped
        } else {
            c.sup_up
        } * s;
        match (up, dn) {
            (Some(p), None) => {
                u = u.max(sup_shift).max(p.d + c.sup_bottom_min * s);
                b.h = b.h.max(u + p.h);
                let pw = p.w;
                b.put(p, bw + italic, u);
                b.w = bw + italic + pw + after;
            }
            (None, Some(q)) => {
                v = v.max(c.sub_down * s).max(q.h - c.sub_top_max * s);
                b.d = b.d.max(v + q.d);
                let qw = q.w;
                b.put(q, bw, -v);
                b.w = bw + qw + after;
            }
            (Some(p), Some(q)) => {
                u = u.max(sup_shift).max(p.d + c.sup_bottom_min * s);
                v = v.max(c.sub_down * s);
                let gap = (u - p.d) - (q.h - v);
                if gap < c.sub_sup_gap * s {
                    v += c.sub_sup_gap * s - gap;
                    let psi = c.sup_bottom_max_with_sub * s - (u - p.d);
                    if psi > 0.0 {
                        u += psi;
                        v -= psi;
                    }
                }
                b.h = b.h.max(u + p.h);
                b.d = b.d.max(v + q.d);
                let (pw, qw) = (p.w, q.w);
                b.put(p, bw + italic, u);
                b.put(q, bw, -v);
                b.w = bw + (italic + pw).max(qw) + after;
            }
            (None, None) => b.w = bw,
        }
        b
    }

    fn limits_box(&self, bb: MBox, sup: Option<&Node>, sub: Option<&Node>, st: Style) -> MBox {
        let c = &self.f.c;
        let s = st.scale(self.f);
        let up = sup.map(|n| self.node(n, st.sup()));
        let dn = sub.map(|n| self.node(n, st.sub()));
        let up_width = match &up {
            Some(u) => u.w,
            None => 0.0,
        };
        let down_width = match &dn {
            Some(d) => d.w,
            None => 0.0,
        };
        let w = bb.w.max(up_width).max(down_width);
        let mut b = MBox {
            w,
            h: bb.h,
            d: bb.d,
            class: Some(Class::Op),
            ..MBox::default()
        };
        if let Some(u) = up {
            let y = bb.h + (c.upper_gap * s + u.d).max(c.upper_rise * s);
            b.h = y + u.h;
            let uw = u.w;
            b.put(u, (w - uw) / 2.0, y);
        }
        if let Some(d) = dn {
            let y = bb.d + (c.lower_gap * s + d.h).max(c.lower_drop * s);
            b.d = y + d.d;
            let dw = d.w;
            b.put(d, (w - dw) / 2.0, -y);
        }
        let bw = bb.w;
        b.put(bb, (w - bw) / 2.0, 0.0);
        b
    }
}
