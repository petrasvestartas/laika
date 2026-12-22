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
            let [dx, dy, dz] = [0, 1, 2].map(|i| solved[*a][i] - solved[*b][i]);
            (dx.powi(2) + dy.powi(2) + dz.powi(2)).sqrt()
        };
        let lengths = || -> Vec<f64> { (0..self.q.len()).map(len).collect() };
        // Square matrix with `values` on the diagonal and zeros elsewhere.
        let diag = |values: Vec<f64>| -> Vec<Vec<f64>> {
            let n = values.len();
            let mut square = vec![vec![0.0; n]; n];
            for (i, value) in values.into_iter().enumerate() {
                square[i][i] = value;
            }
            square
        };
        // Matrix with one column: every row holds a single value.
        let column = |values: Vec<f64>| -> Vec<Vec<f64>> {
            values.into_iter().map(|value| vec![value]).collect()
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
                "q" => (column(self.q.clone()), cables, vec![], r"\mathbf{q}"),
                "L" => (diag(lengths()), cables, vec![], r"\mathbf{L}"),
                "l" => (column(lengths()), cables, vec![], r"\mathbf{l}"),
                "f" => {
                    // Cable force = length times force density.
                    let mut forces = lengths();
                    for (k, force) in forces.iter_mut().enumerate() {
                        *force *= self.q[k];
                    }
                    (column(forces), cables, vec![], r"\mathbf{f}")
                }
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
                "p" => (coords(&free, &self.load), node(&free), xyz(), r"\mathbf{p}"),
                "b" => (
                    self.rhs().iter().map(|r| r.to_vec()).collect(),
                    node(&free),
                    xyz(),
                    r"\mathbf{p} - \mathbf{D}_F\mathbf{x}_F",
                ),
                _ => return None,
            };
        let big = rows.len() > 14 || rows.first().is_some_and(|r| r.len() > 14);
        let mut entries = Vec::with_capacity(rows.len());
        for row in &rows {
            entries.push(row.iter().map(|value| num_text(*value)).collect());
        }
        Some(MatrixSpec {
            rows: entries,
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
