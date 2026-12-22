//! Live Stage object instances (`Obj`), dynamic `{=expr}` point-set evaluation, and
//! selector resolution (`M[r,c]`, `M[r,:]`, `eq{x_k}`, row item aliases).

use crate::deck::{Content, ObjSpec, Pos};
use crate::eval::{self, Points};
use crate::run_types::Stage;
use crate::tex::{self, Expr, Rgba};
use crate::tween::Tween;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Horizontal alignment mode of a 2D column block.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Align {
    Center,
    Left,
    Equals,
}

/// Live object on the Stage (either 3D spatial geometry, 3D label, 2D construction, or 2D block).
pub struct Obj {
    pub id: String,
    pub content: Content,
    pub(crate) color: Rgba,
    pub(crate) size: f32,
    pub(crate) width: f32,
    pub(crate) dash: bool,
    pub(crate) expr: Rc<Expr>,
    pub(crate) groups: HashMap<String, Vec<usize>>,
    pub(crate) dynamic: Option<String>,
    pub(crate) hidden: HashSet<usize>,
    pub(crate) colors: HashMap<usize, Tween<Rgba>>,
    pub(crate) object_tint: Option<Tween<Rgba>>,
    pub(crate) align: Align,
    pub(crate) at: Option<[f32; 2]>,
    pub(crate) gap: f32,
    pub(crate) pos: Tween<[f32; 2]>,
    pub(crate) placed: bool,
    pub(crate) fit: f32,
    pub(crate) dim: Tween<f32>,
    pub(crate) opacity: f32,
    pub(crate) geo_from: Option<(Vec<[f64; 3]>, f64, f64)>,
    pub(crate) dir: Option<[f32; 2]>,
    pub(crate) attach: Option<String>,
    pub(crate) boxed: Option<(String, f32)>,
    pub(crate) label_dir: usize,
}

fn is_geo(content: &Content) -> bool {
    matches!(
        content,
        Content::Point(_)
            | Content::Line { .. }
            | Content::Polyline { .. }
            | Content::Cuboid { .. }
    )
}

impl Obj {
    pub(crate) fn block(&self) -> bool {
        matches!(
            self.content,
            Content::Tex(_)
                | Content::Text(_)
                | Content::Code(_)
                | Content::Image { .. }
                | Content::Matrix(_)
                | Content::Row(_)
        ) && self.boxed.is_none()
    }

    pub(crate) fn geo(&self) -> bool {
        is_geo(&self.content)
    }

    pub(crate) fn label(&self) -> bool {
        matches!(self.content, Content::Label { .. })
    }

    pub(crate) fn drawing(&self) -> bool {
        matches!(self.content, Content::Drawing(_))
    }

    pub(crate) fn scale(&self) -> f32 {
        self.size * self.fit
    }
}

pub(crate) struct PointSet<'a> {
    points: &'a HashMap<String, Tween<[f64; 3]>>,
    objs: &'a [Obj],
    now: f64,
}

impl Points for PointSet<'_> {
    fn point(&self, name: &str) -> Option<[f64; 3]> {
        if let Some(t) = self.points.get(name) {
            return Some(t.at(self.now));
        }
        let o = self.objs.iter().find(|o| o.id == name)?;
        if let Content::Point(p) = &o.content {
            if let Pos::Name(n) = p
                && n == name
            {
                return None;
            }
            let inner = PointSet {
                points: self.points,
                objs: &[],
                now: self.now,
            };
            return eval::position(p, &inner).ok();
        }
        None
    }
}

impl Stage {
    pub(crate) fn find(&self, id: &str) -> Option<usize> {
        self.objs.iter().position(|o| o.id == id)
    }

    pub(crate) fn resolve(&self, r: &str) -> Option<(usize, Option<Vec<usize>>)> {
        let r = r.trim();
        let cut = r.find(['[', '{']).unwrap_or(r.len());
        let (base, sel) = (&r[..cut], &r[cut..]);
        let (oi, prefix) = match self.find(base) {
            Some(i) => (i, String::new()),
            None => {
                let (obj, prefix) = self.aliases.get(base)?;
                (self.find(obj)?, prefix.clone())
            }
        };
        let key = if let Some(s) = sel.strip_prefix('[') {
            s.trim_end_matches(']').replace(' ', "")
        } else if let Some(s) = sel.strip_prefix('{') {
            format!(
                "part:{}",
                tex::normalize_key(s.strip_suffix('}').unwrap_or(s))
            )
        } else {
            String::new()
        };
        let o = &self.objs[oi];
        let full = match (prefix.is_empty(), key.is_empty()) {
            (true, true) => return Some((oi, None)),
            (true, false) => key,
            (false, true) => prefix,
            (false, false) => format!("{prefix}/{key}"),
        };
        match o.groups.get(&full) {
            Some(group) => Some((oi, Some(group.clone()))),
            None if o.drawing() => Some((oi, None)),
            None => None,
        }
    }

    pub(crate) fn make(&mut self, spec: &ObjSpec) -> Obj {
        let label = matches!(spec.content, Content::Label { .. });
        let geo = is_geo(&spec.content);
        let default_size = match &spec.content {
            Content::Label { .. } => 24.0,
            Content::Text(_) => 25.0,
            Content::Code(_) => 19.0,
            Content::Matrix(_) | Content::Row(_) => 30.0,
            Content::Tex(_) => 36.0,
            _ => 34.0,
        };
        let size = spec.size.map_or(default_size, |size| size as f32);
        let color = self.color(spec.color.as_deref(), if geo { "bar" } else { "ink" });
        let (content, dynamic) = self.filled(&spec.content);
        let (expr, groups) = self.compile(&content, size, None);
        let mut hidden = HashSet::new();
        if let Content::Matrix(m) = &spec.content
            && m.empty
        {
            hidden.extend(groups.get("entries").cloned().unwrap_or_default());
        }
        if let Content::Row(items) = &spec.content {
            for it in items {
                if let (Some(id), Content::Matrix(m)) = (&it.id, &it.content)
                    && m.empty
                    && let Some(entries) = groups.get(&format!("{id}/entries"))
                {
                    hidden.extend(entries.iter().copied());
                }
            }
        }
        let default_width = match spec.content {
            Content::Cuboid { .. } => 1.2,
            Content::Point(_) => 2.6,
            _ => 3.2,
        };
        let width = spec.width.map_or(default_width, |width| width as f32);
        let default_gap = if label { 0.0 } else { 24.0 };
        let align = match spec.align.as_deref() {
            Some("=") | Some("eq") | Some("equals") => Align::Equals,
            Some("left") => Align::Left,
            None if matches!(spec.content, Content::Code(_)) => Align::Left,
            _ => Align::Center,
        };
        let at = spec.at.map(|[x, y]| [x as f32, y as f32]);
        Obj {
            id: spec.id.clone(),
            content,
            color,
            size,
            width,
            dash: spec.dash || matches!(spec.content, Content::Cuboid { .. }),
            expr,
            groups,
            dynamic,
            hidden,
            colors: HashMap::new(),
            object_tint: None,
            align,
            at,
            gap: spec.gap.map_or(default_gap, |gap| gap as f32),
            pos: Tween::fixed(at.unwrap_or([0.0, 0.0])),
            placed: false,
            fit: 1.0,
            dim: Tween::fixed(0.0),
            opacity: spec.opacity.map_or(1.0, |opacity| opacity as f32),
            geo_from: None,
            dir: spec.dir.map(|[x, y]| [x as f32, y as f32]),
            attach: None,
            boxed: None,
            label_dir: 0,
        }
    }

    pub(crate) fn filled(&self, content: &Content) -> (Content, Option<String>) {
        let dynamic = match content {
            Content::Tex(s) | Content::Label { tex: s, .. } if s.contains("{=") => Some(s.clone()),
            _ => None,
        };
        let content = match (content, &dynamic) {
            (Content::Tex(_), Some(d)) => Content::Tex(self.fill(d)),
            (Content::Label { at, .. }, Some(d)) => Content::Label {
                at: at.clone(),
                tex: self.fill(d),
            },
            (c, _) => c.clone(),
        };
        (content, dynamic)
    }

    pub(crate) fn fill(&self, src: &str) -> String {
        eval::fill(src, &self.points_at(self.now))
    }

    pub(crate) fn points_at(&self, now: f64) -> PointSet<'_> {
        PointSet {
            points: &self.points,
            objs: &self.objs,
            now,
        }
    }

    pub(crate) fn insert(&mut self, mut obj: Obj) {
        if let Some(i) = self.find(&obj.id) {
            let old = self.objs.remove(i);
            obj.pos = old.pos;
            obj.placed = old.placed && obj.block();
        }
        if let Content::Row(items) = &obj.content {
            for it in items {
                if let Some(id) = &it.id {
                    self.aliases
                        .insert(id.clone(), (obj.id.clone(), id.clone()));
                }
            }
        }
        self.objs.push(obj);
    }
}
