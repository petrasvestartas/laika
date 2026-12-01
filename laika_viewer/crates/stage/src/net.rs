//! `compas_fd` Force Density Method equilibrium solver (`Schek 1974`, `Linkwitz`):
//! `D_N x_N = p - D_F x_F` with branch-node connectivity `C`, diagonal force densities `Q`,
//! and Gaussian elimination producing upper-triangular `U`.

/// Cable net: named free and fixed nodes, branch connectivity, force densities `q`, and loads `p`.
#[derive(Clone, Debug, Default)]
pub struct Net {
    pub names: Vec<String>,
    pub at: Vec<[f64; 3]>,
    pub fixed: Vec<bool>,
    pub cables: Vec<(String, usize, usize)>,
    pub q: Vec<f64>,
    pub load: Vec<[f64; 3]>,
}

/// Solve `A X = B` by Gaussian elimination, transforming `a` into upper-triangular `U`.
pub(crate) fn eliminate(a: &mut [Vec<f64>], b: &mut [[f64; 3]]) {
    let n = a.len();
    for k in 0..n {
        let (diag, ak, bk) = (a[k][k], a[k].clone(), b[k]);
        for (ar, br) in a[k + 1..].iter_mut().zip(&mut b[k + 1..]) {
            let f = ar[k] / diag;
            if f != 0.0 {
                for (arc, &akc) in ar[k..n].iter_mut().zip(&ak[k..n]) {
                    *arc -= f * akc;
                }
                for (brd, &bkd) in br.iter_mut().zip(&bk) {
                    *brd -= f * bkd;
                }
            }
        }
    }
    for k in (0..n).rev() {
        b[k] = core::array::from_fn(|d| {
            let sub: f64 = a[k][k + 1..n]
                .iter()
                .zip(&b[k + 1..n])
                .map(|(&akc, bc)| akc * bc[d])
                .sum();
            (b[k][d] - sub) / a[k][k]
        });
    }
}

impl Net {
    /// Regular `n × m` grid of unit-spaced nodes `n<row>_<col>` and cables `h*` / `v*`.
    pub fn grid(n: usize, m: usize) -> Net {
        let mut net = Net::default();
        for r in 0..n {
            for c in 0..m {
                net.node(&format!("n{r}_{c}"), [c as f64, r as f64, 0.0], false);
            }
        }
        for r in 0..n {
            for c in 0..m {
                let i = r * m + c;
                if c + 1 < m {
                    net.cable(&format!("h{r}_{c}"), i, i + 1, 1.0);
                }
                if r + 1 < n {
                    net.cable(&format!("v{r}_{c}"), i, i + m, 1.0);
                }
            }
        }
        net
    }

    /// Append a node with zero initial external load.
    pub fn node(&mut self, name: &str, at: [f64; 3], fixed: bool) {
        self.names.push(name.into());
        self.at.push(at);
        self.fixed.push(fixed);
        self.load.push([0.0; 3]);
    }

    /// Append a cable branch `(a -> b)` with force density `q`.
    pub fn cable(&mut self, name: &str, a: usize, b: usize, q: f64) {
        self.cables.push((name.into(), a, b));
        self.q.push(q);
    }

    /// Index of the node named `name`.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    /// Indices of free (`!fixed`) nodes `N`.
    pub fn free(&self) -> Vec<usize> {
        (0..self.names.len()).filter(|&i| !self.fixed[i]).collect()
    }

    /// Indices of anchored (`fixed`) support nodes `F`.
    pub fn anchors(&self) -> Vec<usize> {
        (0..self.names.len()).filter(|&i| self.fixed[i]).collect()
    }

    /// Valence (incident cable count) of node `i`.
    pub fn degree(&self, i: usize) -> usize {
        self.cables.iter().filter(|c| c.1 == i || c.2 == i).count()
    }

    /// Branch-node incidence sub-matrix `C[:, nodes]` (`+1` start, `-1` end).
    pub(crate) fn connectivity(&self, nodes: &[usize]) -> Vec<Vec<f64>> {
        let mut m = vec![vec![0.0; nodes.len()]; self.cables.len()];
        for (r, (_, a, b)) in self.cables.iter().enumerate() {
            for (c, &i) in nodes.iter().enumerate() {
                if i == *a {
                    m[r][c] = 1.0;
                }
                if i == *b {
                    m[r][c] = -1.0;
                }
            }
        }
        m
    }

    /// Force-density stiffness block `D = C_rows^T Q C_cols`.
    pub(crate) fn density(&self, rows: &[usize], cols: &[usize]) -> Vec<Vec<f64>> {
        let (cr, cc) = (self.connectivity(rows), self.connectivity(cols));
        let mut m = vec![vec![0.0; cols.len()]; rows.len()];
        for k in 0..self.cables.len() {
            for i in 0..rows.len() {
                if cr[k][i] == 0.0 {
                    continue;
                }
                for j in 0..cols.len() {
                    m[i][j] += cr[k][i] * self.q[k] * cc[k][j];
                }
            }
        }
        m
    }

    /// Equilibrium right-hand side `b = p - D_F x_F` (`|N| × 3`).
    pub(crate) fn rhs(&self) -> Vec<[f64; 3]> {
        let (free, fixed) = (self.free(), self.anchors());
        let df = self.density(&free, &fixed);
        let mut b: Vec<[f64; 3]> = free.iter().map(|&i| self.load[i]).collect();
        for (bi, dfi) in b.iter_mut().zip(&df) {
            for (&dfij, &f) in dfi.iter().zip(&fixed) {
                for (bid, &atfd) in bi.iter_mut().zip(&self.at[f]) {
                    *bid -= dfij * atfd;
                }
            }
        }
        b
    }

    /// Solve linear force-density equilibrium `D_N x_N = p - D_F x_F` for all node coordinates.
    pub fn solve(&self) -> Vec<[f64; 3]> {
        let free = self.free();
        let mut a = self.density(&free, &free);
        let mut b = self.rhs();
        eliminate(&mut a, &mut b);
        let mut at = self.at.clone();
        for (k, &i) in free.iter().enumerate() {
            at[i] = b[k];
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_nodes_rest_at_the_weighted_average() {
        let mut net = Net::default();
        net.node("P0", [3.6, 3.4, 1.9], false);
        for (name, at) in [
            ("P1", [0.0, 0.0, 0.0]),
            ("P2", [5.0, 0.0, 3.0]),
            ("P3", [0.0, 7.0, 3.0]),
            ("P4", [7.0, 5.0, 0.0]),
        ] {
            net.node(name, at, true);
        }
        for (k, name) in ["a", "b", "c", "d"].iter().enumerate() {
            net.cable(name, 0, k + 1, 1.0);
        }
        net.load[0] = [0.0, 0.0, -5.0];
        let at = net.solve()[0];
        assert!(
            (at[0] - 3.0).abs() < 1e-12
                && (at[1] - 3.0).abs() < 1e-12
                && (at[2] - 0.25).abs() < 1e-12
        );
        assert_eq!(net.matrix("DN").unwrap().rows, vec![vec!["4".to_string()]]);
        assert_eq!(net.matrix("f").unwrap().rows[0][0], "4.25");
    }

    #[test]
    fn a_grid_has_the_cables_of_its_rows_and_columns() {
        let net = Net::grid(10, 10);
        assert_eq!(net.names.len(), 100);
        assert_eq!(net.cables.len(), 180);
        assert!(net.matrix("C").unwrap().pattern);
    }
}
