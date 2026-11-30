//! Reduced von Kármán coupling for the modal membrane (PHYSICS.md §5b, ROADMAP §2.7b). EXPERIMENTAL, off by default.
//!
//! The Berger term (lib.rs) keeps the uniform part of the in-plane stress. This module adds the NON-uniform part:
//!   ∇⁴F = −(E H / 2) L(w, w),   force on the membrane  L(w, F),
//!   L(a, b) = a_xx b_yy + a_yy b_xx − 2 a_xy b_xy
//! with the Airy stress function F expanded in the eigenfunctions of ∇⁴ on the disk with F = ∂F/∂n = 0 at the rim
//! ("clamped-plate" functions Ψ_s, stress-free edge: the self-equilibrated part of the stress; the rim's uniform
//! reaction is the Berger term). Only smooth Ψ_s (κ_s a ≤ x_max) are kept: the prototype `proto_nl` showed that
//! the stress is smooth (≈ 600 Hz-equivalent wavenumber is enough) while the force must reach ≈ 3 kHz.
//!
//! With orthonormal membrane modes φ_i and D^s_ij = ∫ Ψ_s L(φ_i, φ_j) dA (symmetric in i, j):
//!   F = Σ_s c_s Ψ_s,  c_s = −(E H / 2) Σ_ij D^s_ij q_i q_j / (κ_s⁴ ‖Ψ_s‖²)
//!   f_i = ∫ φ_i L(w, F) = Σ_s c_s Σ_j D^s_ij q_j        (= −∂V/∂q_i, V ≥ 0: conservative)
//! Evaluated explicitly from q^n every `decim` samples and held (the force is band-limited to ≈ 3 kHz).
//! Build: all integrals numerically (radial midpoint rule, angular parts exact). Never allocates after `build`.

use crate::bessel::jn;
use std::f64::consts::PI;

/// Modified Bessel function I_m(x) by its power series (fine for x ≤ ~60).
pub fn i_n(m: usize, x: f64) -> f64 {
    let h = 0.5 * x;
    let mut term = 1.0; for k in 1..=m { term *= h / k as f64; }
    let mut sum = term; let h2 = h * h;
    for k in 1..400 { term *= h2 / (k as f64 * (k + m) as f64); sum += term; if term < 1e-17 * sum { break; } }
    sum
}

/// Positive roots x of the clamped-plate equation J_m'(x) I_m(x) − I_m'(x) J_m(x) = 0, x < xmax.
pub fn clamped_roots(m: usize, xmax: f64) -> Vec<f64> {
    let jd = |x: f64| if m == 0 { -jn(1, x) } else { 0.5 * (jn(m - 1, x) - jn(m + 1, x)) };
    let id = |x: f64| if m == 0 { i_n(1, x) } else { 0.5 * (i_n(m - 1, x) + i_n(m + 1, x)) };
    let g = |x: f64| jd(x) - jn(m, x) * id(x) / i_n(m, x);
    let mut out = vec![]; let step = 0.02;
    let mut x = 0.5; let mut gp = g(x);
    while x < xmax {
        let xn = x + step; let gn = g(xn);
        if gp.signum() != gn.signum() {
            let (mut lo, mut hi, mut glo) = (x, xn, gp);
            for _ in 0..60 { let mid = 0.5 * (lo + hi); let gm = g(mid); if gm.signum() == glo.signum() { lo = mid; glo = gm; } else { hi = mid; } }
            let r = 0.5 * (lo + hi);
            if r < xmax { out.push(r); }
        }
        x = xn; gp = gn;
    }
    out
}

/// ∫_0^{2π} Θ_a Θ_b Θ_c dθ for Θ = cos(mθ) (s = false) or sin(mθ) (s = true), each optionally differentiated (d).
pub(crate) fn tri(t: [(i64, bool, bool); 3]) -> f64 {
    // write each factor as Σ_σ coef_σ e^{iσmθ}; a derivative multiplies coef by iσm
    let mut total = (0.0, 0.0);
    for s0 in [-1i64, 1] { for s1 in [-1i64, 1] { for s2 in [-1i64, 1] {
        let sg = [s0, s1, s2];
        if (0..3).map(|k| sg[k] * t[k].0).sum::<i64>() != 0 { continue; }
        let mut c = (1.0, 0.0);
        for k in 0..3 {
            let (m, is_sin, d) = t[k];
            if m == 0 && (is_sin || d) { return 0.0; }
            let base = if m == 0 { if sg[k] == 1 { (1.0, 0.0) } else { (0.0, 0.0) } }   // cos 0 = 1: count once
                       else if !is_sin { (0.5, 0.0) } else { (0.0, -0.5 * sg[k] as f64) };   // sin = (e^{+} − e^{−})/(2i)
            let mut f = base;
            if d { let dm = (sg[k] * m) as f64; f = (-f.1 * dm, f.0 * dm); } // × i σ m
            c = (c.0 * f.0 - c.1 * f.1, c.0 * f.1 + c.1 * f.0);
        }
        total.0 += c.0; total.1 += c.1;
    } } }
    2.0 * PI * total.0
}

pub struct VkCoupling {
    pub decim: usize,
    pub n_stress: usize,
    // per stress function s: rows rstart[s]..rstart[s+1] of a symmetric CSR (both triangles stored):
    // row ids rid[r], entries rptr[r]..rptr[r+1] with column col[e], value val[e]
    rstart: Vec<usize>, rid: Vec<u32>, rptr: Vec<u32>, col: Vec<u32>, val: Vec<f64>,
    ybuf: Vec<f64>, // (D^s q)_row, per stored row
    coef: Vec<f64>,       // −(E H / 2) / (κ_s⁴ ‖Ψ_s‖²)
    pub force: Vec<f64>,  // held force per membrane mode
    cs: Vec<f64>,
    counter: usize,
}

pub struct ModeInfo<'a> { pub m: &'a [u32], pub is_sin: &'a [bool], pub j: &'a [f64], pub radius: f64 }

impl VkCoupling {
    /// x_max: keep stress functions with κ a < x_max. eh = E·H. tol: drop |D| < tol·max|D| (per s).
    /// topk > 0: keep, per stress function, the diagonal and only the topk largest off-diagonal entries of each row
    /// (a sparse, pseudo-physical version). gain multiplies the stress coefficient (the force scales with gain).
    /// offgain multiplies only the off-diagonal entries (energy transfer between modes); the diagonal (frequency
    /// modulation, i.e. pitch glide) stays physical. Still conservative: V = Σ_s coef_s/4 (qᵀ D'^s q)², D' symmetric.
    pub fn build(modes: &ModeInfo, eh: f64, x_max: f64, decim: usize, tol: f64, topk: usize, gain: f64, offgain: f64) -> VkCoupling {
        let a = modes.radius;
        let nm = modes.m.len();
        const NRQ: usize = 512;
        let dr = a / NRQ as f64;
        let rr: Vec<f64> = (0..NRQ).map(|k| (k as f64 + 0.5) * dr).collect();
        // radial functions of membrane modes: R, R', R''
        let mut rad = vec![[0.0f64; 3]; nm * NRQ];
        for i in 0..nm {
            let (m, z) = (modes.m[i] as usize, modes.j[i]);
            let k = z / a;
            let lam = if m == 0 { 2.0 * PI } else { PI };
            let norm = 1.0 / (lam * a * a / 2.0 * jn(m + 1, z).powi(2)).sqrt();
            let jj = |n: i64, x: f64| { let s = if n < 0 && n % 2 != 0 { -1.0 } else { 1.0 }; s * jn(n.unsigned_abs() as usize, x) };
            for (q, &r) in rr.iter().enumerate() {
                let x = k * r; let mi = m as i64;
                let j0 = jj(mi, x);
                let j1 = 0.5 * (jj(mi - 1, x) - jj(mi + 1, x));
                let j2 = 0.25 * (jj(mi - 2, x) - 2.0 * j0 + jj(mi + 2, x));
                rad[i * NRQ + q] = [norm * j0, norm * k * j1, norm * k * k * j2];
            }
        }
        // stress functions
        let mut stress: Vec<(usize, bool, f64, Vec<f64>, f64)> = vec![]; // (m, is_sin, κ, P(r), ‖Ψ‖²)
        for m in 0..((x_max as usize) + 2) {
            for x in clamped_roots(m, x_max) {
                let kap = x / a;
                let (jma, ima) = (jn(m, x), i_n(m, x));
                let p: Vec<f64> = rr.iter().map(|&r| jn(m, kap * r) / jma - i_n(m, kap * r) / ima).collect();
                let lam = if m == 0 { 2.0 * PI } else { PI };
                let nrm2 = lam * p.iter().zip(&rr).map(|(v, r)| v * v * r).sum::<f64>() * dr;
                for &sn in if m == 0 { &[false][..] } else { &[false, true][..] } { stress.push((m, sn, kap, p.clone(), nrm2)); }
            }
        }
        let n_stress = stress.len();
        // coupling entries, built per stress mode in parallel
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
        let chunks: Vec<Vec<(usize, Vec<(u32, u32, f64)>)>> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..threads).map(|t| {
                let (stress, rad, rr, modes) = (&stress, &rad, &rr, &modes);
                sc.spawn(move || {
                    let mut out = vec![];
                    for (s, (ms, ss, _kap, p, _)) in stress.iter().enumerate() {
                        if s % threads != t { continue; }
                        let mut ent: Vec<(u32, u32, f64)> = vec![];
                        for i in 0..nm {
                            let (mi, si) = (modes.m[i] as i64, modes.is_sin[i]);
                            for j in i..nm {
                                let (mj, sj) = (modes.m[j] as i64, modes.is_sin[j]);
                                let msl = *ms as i64;
                                if !(msl == mi + mj || msl == (mi - mj).abs()) { continue; }
                                let ang_a = tri([(msl, *ss, false), (mi, si, false), (mj, sj, false)]);
                                let ang_b = tri([(msl, *ss, false), (mi, si, true), (mj, sj, true)]);
                                if ang_a.abs() < 1e-12 && ang_b.abs() < 1e-12 { continue; }
                                let (mi2, mj2) = ((mi * mi) as f64, (mj * mj) as f64);
                                let (mut ia, mut ib) = (0.0, 0.0);
                                for q in 0..NRQ {
                                    let r = rr[q]; let [ri, ri1, ri2] = rad[i * NRQ + q]; let [rj, rj1, rj2] = rad[j * NRQ + q];
                                    let w = p[q] * r;
                                    ia += w * (ri2 * (rj1 / r - mj2 * rj / (r * r)) + rj2 * (ri1 / r - mi2 * ri / (r * r)));
                                    ib += w * ((ri1 / r - ri / (r * r)) * (rj1 / r - rj / (r * r)));
                                }
                                let d = (ang_a * ia - 2.0 * ang_b * ib) * dr;
                                if d != 0.0 { ent.push((i as u32, j as u32, d)); }
                            }
                        }
                        let mx = ent.iter().fold(0.0f64, |acc, e| acc.max(e.2.abs()));
                        ent.retain(|e| e.2.abs() >= tol * mx);
                        out.push((s, ent));
                    }
                    out
                })
            }).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mut per_s: Vec<Vec<(u32, u32, f64)>> = vec![vec![]; n_stress];
        for c in chunks { for (s, e) in c { per_s[s] = e; } }
        if topk > 0 {
            for e in per_s.iter_mut() {
                let mut rows: Vec<Vec<(f64, usize)>> = vec![vec![]; nm];
                for (k, &(i, j, d)) in e.iter().enumerate() { if i != j { rows[i as usize].push((d.abs(), k)); rows[j as usize].push((d.abs(), k)); } }
                let mut keep = vec![false; e.len()];
                for (k, &(i, j, _)) in e.iter().enumerate() { if i == j { keep[k] = true; } }
                for r in rows.iter_mut() { r.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap()); for &(_, k) in r.iter().take(topk) { keep[k] = true; } }
                let mut it = keep.iter(); e.retain(|_| *it.next().unwrap());
            }
        }
        let (mut rstart, mut rid, mut rptr, mut col, mut val) = (vec![0usize], vec![], vec![0u32], vec![], vec![]);
        for e in &per_s {
            let mut rows: Vec<Vec<(u32, f64)>> = vec![vec![]; nm];
            for &(i, j, d) in e { if i == j { rows[i as usize].push((j, d)); } else { rows[i as usize].push((j, d * offgain)); rows[j as usize].push((i, d * offgain)); } }
            for (r, list) in rows.iter_mut().enumerate() {
                if list.is_empty() { continue; }
                list.sort_by_key(|x| x.0);
                rid.push(r as u32);
                for &(c, d) in list.iter() { col.push(c); val.push(d); }
                rptr.push(col.len() as u32);
            }
            rstart.push(rid.len());
        }
        let nrows = rid.len();
        let coef = stress.iter().map(|(_, _, kap, _, n2)| -0.5 * eh * gain / (kap.powi(4) * n2)).collect();
        VkCoupling { decim: decim.max(1), n_stress, rstart, rid, rptr, col, val, ybuf: vec![0.0; nrows], coef, force: vec![0.0; nm], cs: vec![0.0; n_stress], counter: 0 }
    }

    pub fn nnz(&self) -> usize { self.val.len() }
    pub fn stress_coef(&self, s: usize) -> f64 { self.cs[s] }

    /// Call once per sample with q^n. The stress coefficients c_s are recomputed every `decim` samples (they are
    /// smooth in time); the force f = Σ_s c_s D^s q, which acts like a time-varying stiffness, every sample
    /// (holding it would make the explicit scheme unstable for the high modes at fff).
    #[inline]
    pub fn update(&mut self, q: &[f64]) {
        let upd = self.counter % self.decim == 0;
        self.counter += 1;
        for f in self.force.iter_mut() { *f = 0.0; }
        for s in 0..self.n_stress {
            let mut acc = 0.0;
            let (r0, r1) = (self.rstart[s], self.rstart[s + 1]);
            assert!(r1 < self.rptr.len() && self.rptr[r1] as usize <= self.val.len() && self.col.len() == self.val.len() && q.len() == self.force.len());
            for r in r0..r1 {
                // SAFETY: rptr/col/rid were built in range (checked above for the row bounds; columns and row ids are mode indices < q.len())
                unsafe {
                    let (a, b) = (*self.rptr.get_unchecked(r) as usize, *self.rptr.get_unchecked(r + 1) as usize);
                    let mut y = 0.0;
                    for e in a..b { y += self.val.get_unchecked(e) * q.get_unchecked(*self.col.get_unchecked(e) as usize); }
                    *self.ybuf.get_unchecked_mut(r) = y;
                    if upd { acc += q.get_unchecked(*self.rid.get_unchecked(r) as usize) * y; }
                }
            }
            if upd { self.cs[s] = self.coef[s] * acc; }
            let c = self.cs[s];
            if c == 0.0 { continue; }
            for r in self.rstart[s]..self.rstart[s + 1] { self.force[self.rid[r] as usize] += c * self.ybuf[r]; }
        }
    }
    pub fn reset(&mut self) { for f in self.force.iter_mut() { *f = 0.0; } self.counter = 0; }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bessel_i_and_roots() {
        assert!((i_n(0, 1.0) - 1.2660658777520082).abs() < 1e-12);
        assert!((i_n(2, 5.0) - 17.505614966624236).abs() < 1e-9);
        // clamped circular plate: λ = 3.1962, 4.6109 (m = 1), 5.9057 (m = 2), 6.3064 (m = 0, n = 2)
        assert!((clamped_roots(0, 7.0)[0] - 3.19622).abs() < 1e-4);
        assert!((clamped_roots(1, 7.0)[0] - 4.61090).abs() < 1e-4);
        assert!((clamped_roots(0, 7.0)[1] - 6.30644).abs() < 1e-4);
    }
    #[test]
    fn angular_integrals() {
        let c = |m| (m, false, false);
        assert!((tri([c(0), c(0), c(0)]) - 2.0 * PI).abs() < 1e-12);
        assert!((tri([c(0), c(2), c(2)]) - PI).abs() < 1e-12);
        assert!((tri([c(4), c(1), c(3)]) - PI / 2.0).abs() < 1e-12);
        assert!((tri([(2, true, false), (1, true, false), (1, false, false)]) - PI / 2.0).abs() < 1e-12); // sin2θ sinθ cosθ
        // d/dθ cos θ = −sin θ: ∫ cos0 (−sin)(−sin) = π
        assert!((tri([c(0), (1, false, true), (1, false, true)]) - PI).abs() < 1e-12);
    }
}
