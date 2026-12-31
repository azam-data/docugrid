//! Plane-to-plane maps: a homography from four point pairs (or an affine
//! map from three), solved in `f64`.

/// A 3×3 projective map, row-major, `m[8]` = 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homography {
    pub m: [f64; 9],
}

impl Homography {
    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        let m = &self.m;
        let w = m[6] * x + m[7] * y + m[8];
        (
            (m[0] * x + m[1] * y + m[2]) / w,
            (m[3] * x + m[4] * y + m[5]) / w,
        )
    }

    /// The map taking each `from[i]` to `to[i]`: projective for four or
    /// more pairs (least squares), affine for three.
    pub fn fit(from: &[(f64, f64)], to: &[(f64, f64)]) -> Option<Self> {
        Self::solved(from, to, from.len() >= 4)
    }

    /// The affine map (no perspective) that fits three or more pairs best.
    pub fn affine(from: &[(f64, f64)], to: &[(f64, f64)]) -> Option<Self> {
        Self::solved(from, to, false)
    }

    /// The best map of two or more pairs that only turns, resizes and moves.
    pub fn similar(from: &[(f64, f64)], to: &[(f64, f64)]) -> Option<Self> {
        if from.len() != to.len() || from.len() < 2 {
            return None;
        }
        let n = from.len() as f64;
        let mean = |p: &[(f64, f64)]| {
            let s = p.iter().fold((0.0, 0.0), |a, q| (a.0 + q.0, a.1 + q.1));
            (s.0 / n, s.1 / n)
        };
        let (f, t) = (mean(from), mean(to));
        let (mut c, mut s, mut all) = (0.0, 0.0, 0.0);
        for (p, q) in from.iter().zip(to) {
            let (x, y) = (p.0 - f.0, p.1 - f.1);
            let (u, v) = (q.0 - t.0, q.1 - t.1);
            c += x * u + y * v;
            s += x * v - y * u;
            all += x * x + y * y;
        }
        if all < 1e-9 {
            return None;
        }
        let (c, s) = (c / all, s / all);
        let (dx, dy) = (t.0 - c * f.0 + s * f.1, t.1 - s * f.0 - c * f.1);
        Some(Self {
            m: [c, -s, dx, s, c, dy, 0.0, 0.0, 1.0],
        })
    }

    /// This map for points measured in pixels `k` times as large.
    pub fn after_scaling(&self, k: f64) -> Self {
        let m = &self.m;
        Self {
            m: [
                m[0] * k,
                m[1] * k,
                m[2],
                m[3] * k,
                m[4] * k,
                m[5],
                m[6] * k,
                m[7] * k,
                m[8],
            ],
        }
    }

    fn solved(from: &[(f64, f64)], to: &[(f64, f64)], perspective: bool) -> Option<Self> {
        if from.len() != to.len() || from.len() < 3 {
            return None;
        }
        // Normalise both point sets for a well-conditioned system.
        let (fs, fx, fy) = norm(from);
        let (ts, tx, ty) = norm(to);
        let f: Vec<(f64, f64)> = from
            .iter()
            .map(|&(x, y)| ((x - fx) * fs, (y - fy) * fs))
            .collect();
        let t: Vec<(f64, f64)> = to
            .iter()
            .map(|&(x, y)| ((x - tx) * ts, (y - ty) * ts))
            .collect();
        let n = if perspective { 8 } else { 6 };
        let mut ata = vec![0.0f64; n * n];
        let mut atb = vec![0.0f64; n];
        for (&(x, y), &(u, v)) in f.iter().zip(&t) {
            let rows: [(Vec<f64>, f64); 2] = if n == 8 {
                [
                    (vec![x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y], u),
                    (vec![0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y], v),
                ]
            } else {
                [
                    (vec![x, y, 1.0, 0.0, 0.0, 0.0], u),
                    (vec![0.0, 0.0, 0.0, x, y, 1.0], v),
                ]
            };
            for (row, b) in &rows {
                for i in 0..n {
                    atb[i] += row[i] * b;
                    for j in 0..n {
                        ata[i * n + j] += row[i] * row[j];
                    }
                }
            }
        }
        let p = solve(&mut ata, &mut atb, n)?;
        let mut hn = [p[0], p[1], p[2], p[3], p[4], p[5], 0.0, 0.0, 1.0];
        if n == 8 {
            hn[6] = p[6];
            hn[7] = p[7];
        }
        // Undo the normalisation: H = T_to⁻¹ · Hn · T_from.
        let t_from = [fs, 0.0, -fx * fs, 0.0, fs, -fy * fs, 0.0, 0.0, 1.0];
        let t_to_inv = [1.0 / ts, 0.0, tx, 0.0, 1.0 / ts, ty, 0.0, 0.0, 1.0];
        let m = mul(&t_to_inv, &mul(&hn, &t_from));
        if m[8].abs() < 1e-12 {
            return None;
        }
        let m = m.map(|v| v / m[8]);
        m.iter().all(|v| v.is_finite()).then_some(Self { m })
    }
}

fn norm(p: &[(f64, f64)]) -> (f64, f64, f64) {
    let n = p.len() as f64;
    let cx = p.iter().map(|q| q.0).sum::<f64>() / n;
    let cy = p.iter().map(|q| q.1).sum::<f64>() / n;
    let d = p
        .iter()
        .map(|q| ((q.0 - cx).powi(2) + (q.1 - cy).powi(2)).sqrt())
        .sum::<f64>()
        / n;
    let s = if d > 1e-12 {
        std::f64::consts::SQRT_2 / d
    } else {
        1.0
    };
    (s, cx, cy)
}

fn mul(a: &[f64; 9], b: &[f64; 9]) -> [f64; 9] {
    let mut out = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            out[r * 3 + c] = (0..3).map(|k| a[r * 3 + k] * b[k * 3 + c]).sum();
        }
    }
    out
}

/// Gaussian elimination with partial pivoting.
fn solve(a: &mut [f64], b: &mut [f64], n: usize) -> Option<Vec<f64>> {
    for col in 0..n {
        let pivot =
            (col..n).max_by(|&i, &j| a[i * n + col].abs().total_cmp(&a[j * n + col].abs()))?;
        if a[pivot * n + col].abs() < 1e-12 {
            return None;
        }
        if pivot != col {
            for k in 0..n {
                a.swap(pivot * n + k, col * n + k);
            }
            b.swap(pivot, col);
        }
        for row in col + 1..n {
            let f = a[row * n + col] / a[col * n + col];
            for k in col..n {
                a[row * n + k] -= f * a[col * n + k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let s: f64 = (row + 1..n).map(|k| a[row * n + k] * x[k]).sum();
        x[row] = (b[row] - s) / a[row * n + row];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovers_a_projective_map() {
        let truth = Homography {
            m: [1.02, 0.03, 12.0, -0.025, 0.98, 30.0, 1e-5, -2e-5, 1.0],
        };
        let from = [(0.0, 0.0), (1000.0, 0.0), (0.0, 1400.0), (1000.0, 1400.0)];
        let to: Vec<_> = from.iter().map(|&(x, y)| truth.apply(x, y)).collect();
        let h = Homography::fit(&from, &to).expect("fit");
        for &(x, y) in &[(500.0, 700.0), (10.0, 1300.0)] {
            let (a, b) = h.apply(x, y);
            let (c, d) = truth.apply(x, y);
            assert!((a - c).abs() < 1e-6 && (b - d).abs() < 1e-6);
        }
    }

    #[test]
    fn three_points_give_an_affine_map() {
        let from = [(0.0, 0.0), (100.0, 0.0), (0.0, 100.0)];
        let to = [(10.0, 20.0), (110.0, 25.0), (5.0, 120.0)];
        let h = Homography::fit(&from, &to).expect("fit");
        let (x, y) = h.apply(100.0, 100.0);
        assert!((x - 105.0).abs() < 1e-9 && (y - 125.0).abs() < 1e-9);
    }

    #[test]
    fn a_similar_map_turns_resizes_and_moves() {
        let from = [(0.0, 0.0), (100.0, 0.0), (40.0, 90.0)];
        // A quarter turn, twice the size, moved.
        let to = from.map(|(x, y)| (300.0 - 2.0 * y, 10.0 + 2.0 * x));
        let h = Homography::similar(&from, &to).expect("fit");
        let (x, y) = h.apply(7.0, 9.0);
        assert!((x - 282.0).abs() < 1e-9 && (y - 24.0).abs() < 1e-9);
        let (x, y) = h.after_scaling(0.5).apply(14.0, 18.0);
        assert!((x - 282.0).abs() < 1e-9 && (y - 24.0).abs() < 1e-9);
    }
}
