//! Named Force Density Method matrices (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`,
//! `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`) and node/cable TeX subscript formatting.

use crate::deck_types::MatrixSpec;
use crate::deck_values::num_text;
use crate::net::{Net, eliminate};

impl Net {
    /// Materialize a named matrix of the Force Density Method, using solved equilibrium lengths where needed.
    pub fn matrix(&self, name: &str) -> Option<MatrixSpec> {
        let (free, fixed) = (self.free(), self.anchors());
        let all: Vec<usize> = free.iter().chain(&fixed).copied().collect();
        let solved = self.solve();
        let len = |k: usize| {
            let (_, a, b) = &self.cables[k];
            (0..3)
                .map(|d| (solved[*a][d] - solved[*b][d]).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        let diag = |v: Vec<f64>| -> Vec<Vec<f64>> {
            let n = v.len();
            (0..n)
                .map(|r| (0..n).map(|c| if r == c { v[r] } else { 0.0 }).collect())
                .collect()
        };
        let coords = |nodes: &[usize], at: &[[f64; 3]]| -> Vec<Vec<f64>> {
            nodes.iter().map(|&i| at[i].to_vec()).collect()
        };
        let cables: Vec<String> = self.cables.iter().map(|c| tex_name(&c.0)).collect();
        let node = |nodes: &[usize]| -> Vec<String> {
            nodes.iter().map(|&i| tex_name(&self.names[i])).collect()
        };
        let xyz = || vec!["x".to_owned(), "y".into(), "z".into()];
        let (rows, row_labels, col_labels, title): (Vec<Vec<f64>>, Vec<String>, Vec<String>, &str) =
            match name {
                "C" => (self.connectivity(&all), cables, node(&all), r"\mathbf{C}"),
                "CN" => (
                    self.connectivity(&free),
                    cables,
                    node(&free),
                    r"\mathbf{C}_N",
                ),
                "CF" => (
                    self.connectivity(&fixed),
                    cables,
                    node(&fixed),
                    r"\mathbf{C}_F",
                ),
                "Q" => (diag(self.q.clone()), cables, vec![], r"\mathbf{Q}"),
                "q" => (
                    self.q.iter().map(|q| vec![*q]).collect(),
                    cables,
                    vec![],
                    r"\mathbf{q}",
                ),
                "L" => (
                    diag((0..self.q.len()).map(len).collect()),
                    cables,
                    vec![],
                    r"\mathbf{L}",
                ),
                "l" => (
                    (0..self.q.len()).map(|k| vec![len(k)]).collect(),
                    cables,
                    vec![],
                    r"\mathbf{l}",
                ),
                "f" => (
                    (0..self.q.len())
                        .map(|k| vec![len(k) * self.q[k]])
                        .collect(),
                    cables,
                    vec![],
                    r"\mathbf{f}",
                ),
                "DN" => (
                    self.density(&free, &free),
                    node(&free),
                    node(&free),
                    r"\mathbf{D}_N",
                ),
                "DF" => (
                    self.density(&free, &fixed),
                    node(&free),
                    node(&fixed),
                    r"\mathbf{D}_F",
                ),
                "U" => {
                    let mut a = self.density(&free, &free);
                    eliminate(&mut a, &mut self.rhs());
                    (a, node(&free), node(&free), r"\mathbf{U}")
                }
                "xF" => (
                    coords(&fixed, &self.at),
                    node(&fixed),
                    xyz(),
                    r"\mathbf{x}_F",
                ),
                "xN" => (coords(&free, &solved), node(&free), xyz(), r"\mathbf{x}_N"),
                "p" => (
                    free.iter().map(|&i| self.load[i].to_vec()).collect(),
                    node(&free),
                    xyz(),
                    r"\mathbf{p}",
                ),
                "b" => (
                    self.rhs().iter().map(|r| r.to_vec()).collect(),
                    node(&free),
                    xyz(),
                    r"\mathbf{p} - \mathbf{D}_F\mathbf{x}_F",
                ),
                _ => return None,
            };
        let big = rows.len() > 14 || rows.first().is_some_and(|r| r.len() > 14);
        Some(MatrixSpec {
            rows: rows
                .iter()
                .map(|r| r.iter().map(|v| num_text(*v)).collect())
                .collect(),
            name: Some(title.into()),
            rowlabels: if big { vec![] } else { row_labels },
            collabels: if big { vec![] } else { col_labels },
            signs: true,
            pattern: big,
            ..MatrixSpec::default()
        })
    }
}

/// Format `P0` as TeX `P_0` and `n3_4` as `n_{3,4}`.
pub fn tex_name(name: &str) -> String {
    let split = name
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(name.len());
    let (head, tail) = name.split_at(split);
    if tail.is_empty() || head.is_empty() {
        return name.into();
    }
    format!("{head}_{{{}}}", tail.replace('_', ","))
}
