//! Chapter `net:` builder (`grid` or named `free`/`fixed`/`cables`), force-ramp cable
//! visualization (`show: forces`), and `solve:` equilibrium motion expansion.

use crate::deck_types::{Content, Kind, ObjSpec, Pos, Scalar, act, plain};
use crate::deck_values::{err, get, get_num, get_pair, get_strings, num, strings, text, triple};
use crate::net::Net;
use crate::net_matrices::tex_name;
use serde_yaml_ng::{Mapping, Value};
use std::collections::HashMap;

/// Shared compile-time state across the steps of a chapter.
#[derive(Default)]
pub(crate) struct Cx {
    pub(crate) n: usize,
    pub(crate) net: Option<Net>,
    pub(crate) eq: Option<String>,
    pub(crate) ends: HashMap<String, (String, String)>,
    pub(crate) home: HashMap<String, [f64; 3]>,
    pub(crate) walked: Vec<String>,
    pub(crate) tables: HashMap<String, Vec<Vec<f64>>>,
    pub(crate) blocks: HashMap<String, Value>,
}

impl Cx {
    pub(crate) fn auto(&mut self) -> String {
        self.n += 1;
        format!("_auto{}", self.n)
    }
}

pub(crate) fn net_values(net: &mut Net, m: &Mapping, at: &str) -> Result<(), String> {
    let node = |net: &Net, k: &Value| {
        let name = text(k).unwrap_or_default();
        match net.find(&name) {
            Some(i) => Ok(i),
            None => err(at, format!("the net has no node {name}")),
        }
    };
    match get(m, "q") {
        Some(Value::Mapping(q)) => {
            for (k, v) in q {
                let name = text(k).unwrap_or_default();
                let Some(i) = net.cables.iter().position(|cable| cable.0 == name) else {
                    return err(at, format!("the net has no cable {name}"));
                };
                net.q[i] = num(v).unwrap_or(1.0);
            }
        }
        Some(v) => net.q = vec![num(v).unwrap_or(1.0); net.q.len()],
        None => {}
    }
    if let Some(rim) = get_num(m, "rim") {
        for k in 0..net.cables.len() {
            let (a, b) = (net.cables[k].1, net.cables[k].2);
            if net.degree(a) < 4 && net.degree(b) < 4 {
                net.q[k] = rim;
            }
        }
    }
    if let Some(Value::Mapping(lift)) = get(m, "lift") {
        for (k, v) in lift {
            let i = node(net, k)?;
            net.fixed[i] = true;
            net.at[i][2] = num(v).unwrap_or(0.0);
        }
    }
    let load = |v: &Value| triple(v).ok_or_else(|| format!("{at}: a load is [x, y, z]"));
    match get(m, "load") {
        Some(Value::Mapping(loads)) => {
            for (k, v) in loads {
                let i = node(net, k)?;
                net.load[i] = load(v)?;
            }
        }
        Some(v) => {
            for i in net.free() {
                net.load[i] = load(v)?;
            }
        }
        None => {}
    }
    Ok(())
}

pub(crate) fn net(v: &Value, at: &str) -> Result<Net, String> {
    let at = &format!("{at} net");
    let Value::Mapping(m) = v else {
        return err(at, "expected a map");
    };
    let mut net = Net::default();
    if let Some(size) = get_pair(m, "grid") {
        net = Net::grid(size[0] as usize, size[1] as usize);
        let fixed = get_strings(m, "fixed");
        for i in 0..net.names.len() {
            net.fixed[i] = match fixed.first().map(String::as_str) {
                Some("corners") => net.degree(i) == 2,
                Some("boundary") => net.degree(i) < 4,
                _ => fixed.contains(&net.names[i]),
            };
        }
    } else {
        for (key, fixed) in [("free", false), ("fixed", true)] {
            let Some(Value::Mapping(nodes)) = get(m, key) else {
                continue;
            };
            for (k, v) in nodes {
                let name = text(k).unwrap_or_default();
                let p = triple(v).ok_or_else(|| format!("{at}: node {name} needs [x, y, z]"))?;
                net.node(&name, p, fixed);
            }
        }
        let Some(Value::Mapping(cables)) = get(m, "cables") else {
            return err(at, "needs `cables` or `grid`");
        };
        for (k, v) in cables {
            let name = text(k).unwrap_or_default();
            let mut ends = Vec::new();
            for end in strings(v) {
                if let Some(i) = net.find(&end) {
                    ends.push(i);
                }
            }
            if ends.len() != 2 {
                return err(at, format!("cable {name} needs two node names"));
            }
            net.cable(&name, ends[0], ends[1], 1.0);
        }
    }
    net_values(&mut net, m, at)?;
    solvable(&net, at)?;
    Ok(net)
}

pub(crate) fn solvable(net: &Net, at: &str) -> Result<(), String> {
    let finite = |p: &[f64; 3]| p.iter().all(|c| c.is_finite());
    if let Some(i) = net.solve().iter().position(|p| !finite(p)) {
        let name = &net.names[i];
        let message = format!("node {name} is not held by any cable with q above 0");
        return err(at, message);
    }
    Ok(())
}

fn force_lines(net: &Net) -> Vec<ObjSpec> {
    let rest = net.solve();
    let force = |k: usize| {
        let (a, b) = (rest[net.cables[k].1], rest[net.cables[k].2]);
        let [dx, dy, dz] = [0, 1, 2].map(|i| a[i] - b[i]);
        let length = (dx.powi(2) + dy.powi(2) + dz.powi(2)).sqrt();
        net.q[k] * length
    };
    let forces: Vec<f64> = (0..net.cables.len()).map(force).collect();
    let high = forces.iter().copied().fold(1e-12, f64::max);
    let mut order: Vec<usize> = (0..forces.len()).collect();
    order.sort_by(|a, b| forces[*a].total_cmp(&forces[*b]));
    let mut rank = vec![0.0; forces.len()];
    for (place, &k) in order.iter().enumerate() {
        rank[k] = place as f64 / (forces.len().max(2) - 1) as f64;
    }
    let ramp = [
        [24.0, 44.0, 91.0],
        [0.0, 123.0, 196.0],
        [0.0, 196.0, 106.0],
        [255.0, 196.0, 0.0],
        [255.0, 122.0, 26.0],
        [255.0, 45.0, 122.0],
    ];
    let mut out = Vec::new();
    for (k, (name, a, b)) in net.cables.iter().enumerate() {
        let at = rank[k] * (ramp.len() - 1) as f64;
        let (cold, hot) = (ramp[at.floor() as usize], ramp[at.ceil() as usize]);
        let t = at.fract();
        let mix = |i: usize| (cold[i] + t * (hot[i] - cold[i])).round() as u8;
        let line = Content::Line {
            a: Pos::Name(net.names[*a].clone()),
            b: Pos::Name(net.names[*b].clone()),
            arrow: false,
        };
        let mut o = plain(format!("force_{name}"), line);
        o.color = Some(format!("#{:02x}{:02x}{:02x}", mix(0), mix(1), mix(2)));
        o.width = Some(1.2 + 2.8 * (forces[k] / high).sqrt());
        out.push(o);
    }
    out
}

pub(crate) fn net_objects(net: &Net, group: &str) -> Option<Vec<ObjSpec>> {
    let all = group == "net";
    if group == "forces" {
        return Some(force_lines(net));
    }
    if !all && !["fixed", "free", "cables", "loads"].contains(&group) {
        return None;
    }
    let small = net.names.len() <= 12;
    let mut out = Vec::new();
    if all || group == "cables" {
        for (name, a, b) in &net.cables {
            let line = Content::Line {
                a: Pos::Name(net.names[*a].clone()),
                b: Pos::Name(net.names[*b].clone()),
                arrow: false,
            };
            let mut o = plain(name.clone(), line);
            o.label = small.then(|| tex_name(name));
            o.width = (!small).then_some(1.6);
            out.push(o);
        }
    }
    for (key, fixed) in [("fixed", true), ("free", false)] {
        if !(all || group == key) {
            continue;
        }
        for (i, name) in net.names.iter().enumerate() {
            if net.fixed[i] != fixed || (!small && !fixed) {
                continue;
            }
            let mut o = plain(name.clone(), Content::Point(Pos::Name(name.clone())));
            o.color = Some(key.into());
            o.label = small.then(|| tex_name(name));
            out.push(o);
        }
    }
    if all || group == "loads" {
        let size = |p: &[f64; 3]| p.iter().map(|c| c * c).sum::<f64>().sqrt();
        let mut longest: f64 = 1e-9;
        for load in &net.load {
            longest = longest.max(size(load));
        }
        let scale = if small { 1.0 } else { 0.5 } / longest;
        let loaded: Vec<usize> = net
            .free()
            .into_iter()
            .filter(|&i| size(&net.load[i]) > 0.0)
            .collect();
        for &i in &loaded {
            let (name, p) = (&net.names[i], net.load[i]);
            let tip = format!(
                "{name} + [{}, {}, {}]",
                p[0] * scale,
                p[1] * scale,
                p[2] * scale
            );
            let arrow = Content::Line {
                a: Pos::Name(name.clone()),
                b: Pos::Expr(tip),
                arrow: true,
            };
            let mut o = plain(format!("load_{name}"), arrow);
            o.color = Some("load".into());
            o.width = Some(if small { 3.2 } else { 1.8 });
            o.label = (loaded.len() == 1).then(|| "p".to_owned());
            out.push(o);
        }
    }
    Some(out)
}

pub(crate) fn solve(v: &Value, at: &str, cx: &Cx) -> Result<Kind, String> {
    let Some(mut net) = cx.net.clone() else {
        return err(at, "the chapter has no net");
    };
    if let Value::Mapping(changes) = v {
        net_values(&mut net, changes, at)?;
        solvable(&net, at)?;
    }
    let rest = net.solve();
    let mut moves = Vec::new();
    for i in net.free() {
        let mut a = act(Kind::Move {
            point: net.names[i].clone(),
            to: Pos::Abs(rest[i].map(Scalar::N)),
        });
        a.dur = Some(2.0);
        moves.push(a);
    }
    Ok(Kind::Play(moves))
}
