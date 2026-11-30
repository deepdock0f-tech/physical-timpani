//! In-plane stretching of the membrane with the rim held in place (u = 0 at r = a), by a Ritz approximation.
//! EXPERIMENTAL, off by default (DrumParams::ritz_x_max = 0). Replaces the Berger term when on (Berger is the
//! coarsest case of this model: one constant strain field, no in-plane displacement).
//!
//! Membrane strain (plane stress, polar):  ε = ε(u) + ε_nl,   ε_nl = ½ ∇w ∇wᵀ
//!   e_rr = ½ w_r²,  e_θθ = ½ (w_θ / r)²,  e_rθ = ½ w_r w_θ / r
//! The three components of ε_nl are projected on a smooth orthonormal scalar basis χ_t (Neumann–Bessel functions,
//! κa < x_max, incl. the constant):  e_ct = ∫ χ_t e_c dA = Σ_ij E^{ct}_ij q_i q_j   (sparse tables, i ≤ j).
//! The in-plane displacement u is a combination of smooth fields U_p with U_p = 0 at the rim and is eliminated
//! exactly (in-plane inertia neglected: in-plane waves are ~30× faster than transverse ones):
//!   V(q) = min_u ½ ∫ (ε(u) + ε_nl):C:(ε(u) + ε_nl) dA = ½ eᵀ Q e,   Q = M − Bᵀ K⁻¹ B   (precomputed, ≥ 0)
//! Force on mode i:  f_i = −∂V/∂q_i = −2 Σ_ct (Q e)_ct (E^{ct} q)_i.
//! V ≥ 0 by construction (minimum of a non-negative energy), so the coupling is conservative.
//! (Q e) is updated every `decim` samples; the force — a time-varying stiffness — every sample.
use crate::bessel::jn;
use crate::vk::tri;
use std::f64::consts::PI;

/// zeros of J_m' (x > 0) below xmax
fn jprime_zeros(m: usize, xmax: f64) -> Vec<f64> {
    let jd = |x: f64| if m == 0 { -jn(1, x) } else { 0.5 * (jn(m - 1, x) - jn(m + 1, x)) };
    let mut out = vec![]; let step = 0.02; let mut x = 0.3; let mut fp = jd(x);
    while x < xmax {
        let xn = x + step; let fx = jd(xn);
        if fp.signum() != fx.signum() {
            let (mut lo, mut hi, mut flo) = (x, xn, fp);
            for _ in 0..60 { let mid = 0.5 * (lo + hi); let fm = jd(mid); if fm.signum() == flo.signum() { lo = mid; flo = fm; } else { hi = mid; } }
            let z = 0.5 * (lo + hi); if z < xmax { out.push(z); }
        }
        x = xn; fp = fx;
    }
    out
}
fn jzeros(m: usize, xmax: f64) -> Vec<f64> { crate::bessel::zeros(m, xmax) }

/// Cholesky solve of a small SPD system (in place). Returns false if not SPD.
fn chol_solve(a: &mut Vec<Vec<f64>>, b: &mut Vec<Vec<f64>>) -> bool {
    let n = a.len();
    for j in 0..n {
        let mut d = a[j][j]; for k in 0..j { d -= a[j][k] * a[j][k]; }
        if d <= 0.0 { return false; }
        let d = d.sqrt(); a[j][j] = d;
        for i in j + 1..n { let mut s = a[i][j]; for k in 0..j { s -= a[i][k] * a[j][k]; } a[i][j] = s / d; }
    }
    for col in b.iter_mut() { // each column vector of length n
        for i in 0..n { let mut s = col[i]; for k in 0..i { s -= a[i][k] * col[k]; } col[i] = s / a[i][i]; }
        for i in (0..n).rev() { let mut s = col[i]; for k in i + 1..n { s -= a[k][i] * col[k]; } col[i] = s / a[i][i]; }
    }
    true
}

pub struct RitzCoupling {
    pub decim: usize,
    pub n_fields: usize, // 3 × number of χ_t
    starts: Vec<usize>, ei: Vec<u32>, ej: Vec<u32>, ev: Vec<f64>,
    q_mat: Vec<f64>,     // n_fields × n_fields
    e: Vec<f64>, lam: Vec<f64>,
    pub force: Vec<f64>,
    counter: usize,
}

pub struct ModeInfo<'a> { pub m: &'a [u32], pub is_sin: &'a [bool], pub j: &'a [f64], pub radius: f64 }

impl RitzCoupling {
    /// j_cut: only membrane modes with Bessel zero j < j_cut take part (the nonlinearity needs ≈ 1.5 kHz, proto_nl)
    pub fn build(modes: &ModeInfo, e_mod: f64, thick: f64, nu: f64, x_max: f64, decim: usize, tol: f64, j_cut: f64) -> RitzCoupling {
        let a = modes.radius; let nm = modes.m.len();
        const NRQ: usize = 512;
        let dr = a / NRQ as f64;
        let rr: Vec<f64> = (0..NRQ).map(|k| (k as f64 + 0.5) * dr).collect();
        // membrane radial functions R, R'
        let mut rad = vec![[0.0f64; 2]; nm * NRQ];
        for i in 0..nm {
            let (m, z) = (modes.m[i] as usize, modes.j[i]); let k = z / a;
            let lam = if m == 0 { 2.0 * PI } else { PI };
            let norm = 1.0 / (lam * a * a / 2.0 * jn(m + 1, z).powi(2)).sqrt();
            for (q, &r) in rr.iter().enumerate() {
                let x = k * r;
                let jd = if m == 0 { -jn(1, x) } else { 0.5 * (jn(m - 1, x) - jn(m + 1, x)) };
                rad[i * NRQ + q] = [norm * jn(m, x), norm * k * jd];
            }
        }
        // scalar basis χ_t: (m, is_sin, P(r)) orthonormal over the disk
        let mut chi: Vec<(usize, bool, Vec<f64>)> = vec![];
        for m in 0..(x_max as usize + 2) {
            let mut ks: Vec<f64> = if m == 0 { vec![0.0] } else { vec![] };
            ks.extend(jprime_zeros(m, x_max));
            for x in ks {
                let p: Vec<f64> = rr.iter().map(|&r| if x == 0.0 { 1.0 } else { jn(m, x * r / a) }).collect();
                let lam = if m == 0 { 2.0 * PI } else { PI };
                let n2 = lam * p.iter().zip(&rr).map(|(v, r)| v * v * r).sum::<f64>() * dr;
                let p: Vec<f64> = p.iter().map(|v| v / n2.sqrt()).collect();
                for &sn in if m == 0 { &[false][..] } else { &[false, true][..] } { chi.push((m, sn, p.clone())); }
            }
        }
        let nt = chi.len(); let nf = 3 * nt; // field index = 3 t + c, c: 0 rr, 1 θθ, 2 rθ
        // ---- Q = M − Bᵀ K⁻¹ B
        let cfac = e_mod * thick / (1.0 - nu * nu);
        let cmat = [[1.0, nu, 0.0], [nu, 1.0, 0.0], [0.0, 0.0, 2.0 * (1.0 - nu)]]; // energy density = cfac · εᵀ C ε (engineering ε_rθ as tensor comp.)
        let mut qm = vec![0.0; nf * nf];
        for t in 0..nt { for c in 0..3 { for c2 in 0..3 { qm[(3 * t + c) * nf + 3 * t + c2] = cfac * cmat[c][c2]; } } }
        // displacement fields per (m, type): radial functions vanishing at the rim (J_{|m−1|} and J_{m+1} families)
        let xu = x_max + 6.0;
        for m in 0..(x_max as usize + 2) {
            for ty in [false, true] { // false: u_r = g cos, u_θ = h sin ; true: u_r = g sin, u_θ = −h cos
                // the χ_t this block couples to: main angular (rr, θθ) = cos for ty=false, sin for ty=true; shear the other
                let main_t: Vec<usize> = (0..nt).filter(|&t| chi[t].0 == m && chi[t].1 == ty).collect();
                let shear_t: Vec<usize> = (0..nt).filter(|&t| chi[t].0 == m && chi[t].1 == !ty).collect();
                if main_t.is_empty() && shear_t.is_empty() { continue; }
                let mut rf: Vec<Vec<f64>> = vec![]; // radial shapes
                let mut orders = vec![(m as i64 - 1).unsigned_abs() as usize, m + 1];
                orders.dedup();
                for o in orders { for z in jzeros(o, xu) { rf.push(rr.iter().map(|&r| jn(o, z * r / a)).collect()); } }
                // fields: (is_h, shape)
                let mut fields: Vec<(bool, usize)> = vec![];
                for s in 0..rf.len() {
                    if !(m == 0 && ty) { fields.push((false, s)); }   // g (u_r); for m = 0, ty = true: u_r = g sin0 = 0
                    if !(m == 0 && !ty) { fields.push((true, s)); }   // h (u_θ); for m = 0, ty = false: u_θ = h sin0 = 0
                }
                let nu_f = fields.len(); if nu_f == 0 { continue; }
                // strain components (radial factor) of each field: [rr, θθ, rθ] (main, main, shear angular)
                let mf = m as f64;
                let sgn = if ty { -1.0 } else { 1.0 }; // shear angular sign for type s (−cos) vs type c (sin)
                let strain: Vec<Vec<[f64; 3]>> = fields.iter().map(|&(is_h, s)| {
                    let f = &rf[s];
                    (0..NRQ).map(|q| {
                        let r = rr[q];
                        let fd = if q == 0 { (f[1] - f[0]) / dr } else if q == NRQ - 1 { (f[q] - f[q - 1]) / dr } else { (f[q + 1] - f[q - 1]) / (2.0 * dr) };
                        if !is_h { [fd, f[q] / r, sgn * 0.5 * (-mf * f[q] / r)] }   // g: ε_rr = g', ε_θθ = g/r, ε_rθ = ½(−m g / r)·(angular)
                        else { [0.0, mf * f[q] / r, sgn * 0.5 * (fd - f[q] / r)] }   // h: ε_θθ = m h / r, ε_rθ = ½(h' − h/r)
                    }).collect()
                }).collect();
                let pim = if m == 0 { 2.0 * PI } else { PI };
                let pis = if m == 0 { if ty { 2.0 * PI } else { 0.0 } } else { PI }; // ∫ shear-angular²: m = 0 ty false → sin0 = 0
                let pim_eff = if m == 0 && ty { 0.0 } else { pim };
                // K
                let mut kk = vec![vec![0.0; nu_f]; nu_f];
                for p1 in 0..nu_f { for p2 in p1..nu_f {
                    let mut acc = 0.0;
                    for q in 0..NRQ {
                        let (s1, s2) = (strain[p1][q], strain[p2][q]);
                        acc += rr[q] * (pim_eff * (s1[0] * s2[0] + s1[1] * s2[1] + nu * (s1[0] * s2[1] + s1[1] * s2[0])) + pis * 2.0 * (1.0 - nu) * s1[2] * s2[2]);
                    }
                    kk[p1][p2] = cfac * acc * dr; kk[p2][p1] = kk[p1][p2];
                } }
                // B: columns = fields (3t + c) coupled
                let cols: Vec<(usize, usize)> = main_t.iter().flat_map(|&t| [(t, 0usize), (t, 1)]).chain(shear_t.iter().map(|&t| (t, 2usize))).collect();
                let mut bm = vec![vec![0.0; nu_f]; cols.len()]; // bm[col][p]
                for (ci, &(t, c)) in cols.iter().enumerate() {
                    let p = &chi[t].2;
                    for pf in 0..nu_f {
                        let mut acc = 0.0;
                        for q in 0..NRQ {
                            let s = strain[pf][q];
                            let v = match c { 0 => pim_eff * (s[0] + nu * s[1]), 1 => pim_eff * (s[1] + nu * s[0]), _ => pis * 2.0 * (1.0 - nu) * s[2] };
                            acc += rr[q] * v * p[q];
                        }
                        bm[ci][pf] = cfac * acc * dr;
                    }
                }
                let mut kinvb = bm.clone();
                let mut kc = kk.clone();
                for d in 0..nu_f { kc[d][d] *= 1.0 + 1e-12; }
                if !chol_solve(&mut kc, &mut kinvb) { panic!("ritz: K not SPD (m {m})"); }
                for (c1, &(t1, cc1)) in cols.iter().enumerate() { for (c2, &(t2, cc2)) in cols.iter().enumerate() {
                    let s: f64 = (0..nu_f).map(|p| bm[c1][p] * kinvb[c2][p]).sum();
                    qm[(3 * t1 + cc1) * nf + 3 * t2 + cc2] -= s;
                } }
            }
        }
        // ---- tables E^{ct}_ij = ∫ χ_t e_c(φ_i, φ_j) dA (symmetrised), i ≤ j
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
        let res: Vec<Vec<(usize, Vec<(u32, u32, f64)>)>> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..threads).map(|th| {
                let (chi, rad, rr, modes) = (&chi, &rad, &rr, &modes);
                sc.spawn(move || {
                    let mut out = vec![];
                    for (t, (mt, st, p)) in chi.iter().enumerate() {
                        if t % threads != th { continue; }
                        let mut ent: [Vec<(u32, u32, f64)>; 3] = [vec![], vec![], vec![]];
                        for i in 0..nm {
                            if modes.j[i] >= j_cut { continue; }
                            let (mi, si) = (modes.m[i] as i64, modes.is_sin[i]);
                            for j in i..nm {
                                if modes.j[j] >= j_cut { continue; }
                                let (mj, sj) = (modes.m[j] as i64, modes.is_sin[j]);
                                let ml = *mt as i64;
                                if !(ml == mi + mj || ml == (mi - mj).abs()) { continue; }
                                let a_rr = tri([(ml, *st, false), (mi, si, false), (mj, sj, false)]);
                                let a_tt = tri([(ml, *st, false), (mi, si, true), (mj, sj, true)]);
                                let a_rt1 = tri([(ml, *st, false), (mi, si, false), (mj, sj, true)]);
                                let a_rt2 = tri([(ml, *st, false), (mi, si, true), (mj, sj, false)]);
                                if a_rr.abs() + a_tt.abs() + a_rt1.abs() + a_rt2.abs() < 1e-12 { continue; }
                                let (mut i_rr, mut i_tt, mut i_rt1, mut i_rt2) = (0.0, 0.0, 0.0, 0.0);
                                for q in 0..NRQ {
                                    let r = rr[q]; let [ri, ri1] = rad[i * NRQ + q]; let [rj, rj1] = rad[j * NRQ + q]; let pq = p[q];
                                    i_rr += pq * ri1 * rj1 * r; i_tt += pq * ri * rj / r; i_rt1 += pq * ri1 * rj; i_rt2 += pq * ri * rj1;
                                }
                                let vals = [0.5 * a_rr * i_rr * dr, 0.5 * a_tt * i_tt * dr, 0.25 * (a_rt1 * i_rt1 + a_rt2 * i_rt2) * dr];
                                for c in 0..3 { if vals[c] != 0.0 { ent[c].push((i as u32, j as u32, vals[c])); } }
                            }
                        }
                        for c in 0..3 {
                            let mx = ent[c].iter().fold(0.0f64, |acc, e| acc.max(e.2.abs()));
                            let mut e = std::mem::take(&mut ent[c]); e.retain(|x| x.2.abs() >= tol * mx);
                            out.push((3 * t + c, e));
                        }
                    }
                    out
                })
            }).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mut per: Vec<Vec<(u32, u32, f64)>> = vec![vec![]; nf];
        for r in res { for (f, e) in r { per[f] = e; } }
        let mut starts = vec![0]; let (mut ei, mut ej, mut ev) = (vec![], vec![], vec![]);
        for e in &per { for &(i, j, d) in e { ei.push(i); ej.push(j); ev.push(d); } starts.push(ei.len()); }
        RitzCoupling { decim: decim.max(1), n_fields: nf, starts, ei, ej, ev, q_mat: qm, e: vec![0.0; nf], lam: vec![0.0; nf], force: vec![0.0; nm], counter: 0 }
    }
    pub fn nnz(&self) -> usize { self.ev.len() }
    /// stretching energy ½ eᵀQe of the last update (for checks)
    pub fn energy(&self) -> f64 { 0.5 * self.e.iter().zip(&self.lam).map(|(a, b)| a * b).sum::<f64>() }

    #[inline]
    pub fn update(&mut self, q: &[f64]) {
        let nf = self.n_fields;
        if self.counter % self.decim == 0 {
            for f in 0..nf {
                let mut acc = 0.0;
                for k in self.starts[f]..self.starts[f + 1] {
                    let (i, j) = (self.ei[k] as usize, self.ej[k] as usize);
                    let t = self.ev[k] * q[i] * q[j]; acc += if i == j { t } else { 2.0 * t };
                }
                self.e[f] = acc;
            }
            for f in 0..nf { let row = &self.q_mat[f * nf..(f + 1) * nf]; self.lam[f] = row.iter().zip(&self.e).map(|(a, b)| a * b).sum(); }
        }
        self.counter += 1;
        for v in self.force.iter_mut() { *v = 0.0; }
        for f in 0..nf {
            let c = -2.0 * self.lam[f];
            if c == 0.0 { continue; }
            for k in self.starts[f]..self.starts[f + 1] {
                let (i, j) = (self.ei[k] as usize, self.ej[k] as usize);
                let d = c * self.ev[k];
                self.force[i] += d * q[j];
                if i != j { self.force[j] += d * q[i]; }
            }
        }
    }
    pub fn reset(&mut self) { for v in self.force.iter_mut() { *v = 0.0; } for v in self.lam.iter_mut() { *v = 0.0; } self.counter = 0; }
}
