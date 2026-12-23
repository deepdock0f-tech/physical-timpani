//! The inner loops of `Drum::tick` and of the coefficient update, written so that the compiler can use SIMD: sums in eight
//! partial sums, exp / sin / cos as polynomials. The same numbers as the plain formulas, up to rounding.

pub const LANES: usize = 8;

fn total(s: [f64; LANES]) -> f64 { ((s[0] + s[1]) + (s[2] + s[3])) + ((s[4] + s[5]) + (s[6] + s[7])) }

/// Σ a_i b_i
#[inline]
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len()); let (ca, cb) = (a[..n].chunks_exact(LANES), b[..n].chunks_exact(LANES));
    let mut t = 0.0; for (x, y) in ca.remainder().iter().zip(cb.remainder()) { t += x * y; }
    let mut s = [0.0; LANES];
    for (x, y) in ca.zip(cb) { for l in 0..LANES { s[l] += x[l] * y[l]; } }
    t + total(s)
}
/// Σ b_i w_i²
#[inline]
pub fn dot3(b: &[f64], w: &[f64]) -> f64 {
    let n = b.len().min(w.len()); let (cb, cw) = (b[..n].chunks_exact(LANES), w[..n].chunks_exact(LANES));
    let mut t = 0.0; for (b, w) in cb.remainder().iter().zip(cw.remainder()) { t += b * w * w; }
    let mut s = [0.0; LANES];
    for (b, w) in cb.zip(cw) { for l in 0..LANES { s[l] += b[l] * w[l] * w[l]; } }
    t + total(s)
}

/// What the output needs from the modes: the two pickups, the struck patch's velocity, Σ k² q²
#[derive(Default, Clone, Copy)]
pub struct Sums { pub l: f64, pub r: f64, pub patch: f64, pub energy: f64 }
/// Per-mode weights of these sums: pickups on the velocity (p) and on the mean displacement (d), patch, k²
pub struct Weights<'a> { pub p: [&'a [f64]; 2], pub d: [&'a [f64]; 2], pub patch: &'a [f64], pub k2: &'a [f64] }
/// `STEREO` false: the two pickups are the same place, so the right one is the left one.
#[inline]
pub fn output_sums<const STEREO: bool>(q: &[f64], q1: &[f64], w: &Weights, from: usize, to: usize) -> Sums {
    // four partial sums each: more would not fit in the 16 registers of x86, and is no faster on Apple Silicon's 32 (guess)
    const W: usize = 4;
    let (mut l, mut r, mut p, mut e) = ([0.0; W], [0.0; W], [0.0; W], [0.0; W]);
    let (q, q1, pl, pr, dl, dr, sw, k2) = (&q[from..to], &q1[from..to], &w.p[0][from..to], &w.p[1][from..to], &w.d[0][from..to], &w.d[1][from..to], &w.patch[from..to], &w.k2[from..to]);
    let n = to - from; let full = n / W * W;
    let mut i = 0;
    while i < full {
        for j in 0..W {
            let k = i + j; let (a, b) = (q[k], q1[k]); let (v, x) = (a - b, 0.5 * (a + b));
            l[j] += pl[k] * v + dl[k] * x; if STEREO { r[j] += pr[k] * v + dr[k] * x; } p[j] += sw[k] * v; e[j] += k2[k] * a * a;
        }
        i += W;
    }
    for i in full..n {
        let (v, x, j) = (q[i] - q1[i], 0.5 * (q[i] + q1[i]), i - full);
        l[j] += pl[i] * v + dl[i] * x; r[j] += pr[i] * v + dr[i] * x; p[j] += sw[i] * v; e[j] += k2[i] * q[i] * q[i];
    }
    let total = |s: [f64; W]| (s[0] + s[1]) + (s[2] + s[3]);
    let l = total(l);
    Sums { l, r: if STEREO { total(r) } else { l }, patch: total(p), energy: total(e) }
}

/// e^(−y) for 0 ≤ y ≤ 8: Taylor to y^12 of y/32, squared five times (relative error below 1e-14).
#[inline]
pub fn exp_neg(y: f64) -> f64 {
    let x = -y * (1.0 / 32.0);
    let mut s = 1.0 / 479001600.0;
    for c in [1.0 / 39916800.0, 1.0 / 3628800.0, 1.0 / 362880.0, 1.0 / 40320.0, 1.0 / 5040.0, 1.0 / 720.0, 1.0 / 120.0, 1.0 / 24.0, 1.0 / 6.0, 0.5, 1.0, 1.0] { s = s * x + c; }
    let s = s * s; let s = s * s; let s = s * s; let s = s * s; s * s
}
/// e^(−y) for 0 ≤ y ≤ 0.25, without the squarings (to rounding)
#[inline]
pub fn exp_neg_small(y: f64) -> f64 {
    let x = -y;
    let mut s = 1.0 / 479001600.0;
    for c in [1.0 / 39916800.0, 1.0 / 3628800.0, 1.0 / 362880.0, 1.0 / 40320.0, 1.0 / 5040.0, 1.0 / 720.0, 1.0 / 120.0, 1.0 / 24.0, 1.0 / 6.0, 0.5, 1.0, 1.0] { s = s * x + c; }
    s
}
/// (sin x, cos x) for 0 ≤ x ≤ 1.7: Taylor at x/2 and the double angle.
#[inline]
pub fn sin_cos(x: f64) -> (f64, f64) {
    let h = 0.5 * x; let z = h * h;
    let mut s = -1.0 / 121645100408832000.0;
    for c in [1.0 / 355687428096000.0, -1.0 / 1307674368000.0, 1.0 / 6227020800.0, -1.0 / 39916800.0, 1.0 / 362880.0, -1.0 / 5040.0, 1.0 / 120.0, -1.0 / 6.0, 1.0] { s = s * z + c; }
    let s = s * h;
    let mut c = 1.0 / 6402373705728000.0;
    for k in [-1.0 / 20922789888000.0, 1.0 / 87178291200.0, -1.0 / 479001600.0, 1.0 / 3628800.0, -1.0 / 40320.0, 1.0 / 720.0, -1.0 / 24.0, 0.5] { c = c * z + k; }
    let c = 1.0 - z * c;
    (2.0 * s * c, 1.0 - 2.0 * s * s)
}

/// Force F of the implicit Hunt–Crossley contact F = k d^α (1 + λ (d − d_prev)/dt), d = free − c·F, for free > 0. One
/// solution; Newton's method kept inside the bracket [0, free/c]. Never 0 (the mallet touches), as with the bisection before.
pub fn contact_force(free: f64, c: f64, k: f64, alpha: f64, lambda: f64, d_prev: f64, dt: f64, guess: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, free / c);
    if 1.0 + lambda * (free - d_prev) / dt <= 0.0 { return hi * 1e-15; } // leaving too fast for any force
    let mut f = if guess > lo && guess < hi { guess } else { 0.5 * hi };
    for _ in 0..80 {
        let d = free - c * f;
        let (mut phi, mut slope) = (0.0, 0.0);
        if d > 0.0 {
            let rate = 1.0 + lambda * (d - d_prev) / dt;
            if rate > 0.0 { let e = k * d.powf(alpha); phi = e * rate; slope = c * e * (alpha * rate / d + lambda / dt); }
        }
        if f < phi { lo = f } else { hi = f }
        let mut next = f - (f - phi) / (1.0 + slope);
        if !(next > lo && next < hi) { next = 0.5 * (lo + hi); }
        let step = (next - f).abs(); f = next;
        if step <= 1e-14 * f { break; }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn functions_match_std() {
        for i in 0..=20000 {
            let u = i as f64 / 20000.0;
            let (s, c) = sin_cos(1.7 * u); assert!((s - (1.7 * u).sin()).abs() < 5e-16 && (c - (1.7 * u).cos()).abs() < 5e-16, "{u}");
            assert!((exp_neg(8.0 * u) / (-8.0 * u).exp() - 1.0).abs() < 2e-14);
            assert!((exp_neg_small(0.25 * u) / (-0.25 * u).exp() - 1.0).abs() < 1e-15);
        }
    }
    #[test]
    fn sums_match_plain_loops() {
        let v = |s: f64| -> Vec<f64> { (0..203).map(|i| (i as f64 * s).sin()).collect() };
        let (a, b, c, d, e, f, g, h) = (v(0.3), v(0.7), v(1.1), v(1.3), v(1.7), v(1.9), v(2.3), v(2.9));
        assert!((dot(&a, &b) - a.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>()).abs() < 1e-12);
        assert!((dot3(&a, &b) - a.iter().zip(&b).map(|(x, y)| x * y * y).sum::<f64>()).abs() < 1e-12);
        let w = Weights { p: [&c, &d], d: [&e, &f], patch: &g, k2: &h };
        let s = output_sums::<true>(&a, &b, &w, 5, 200); let one = output_sums::<false>(&a, &b, &w, 5, 200);
        assert!(one.l == s.l && one.r == s.l && one.patch == s.patch && one.energy == s.energy);
        let mut t = Sums::default();
        for i in 5..200 { let (u, x) = (a[i] - b[i], 0.5 * (a[i] + b[i])); t.l += c[i] * u + e[i] * x; t.r += d[i] * u + f[i] * x; t.patch += g[i] * u; t.energy += h[i] * a[i] * a[i]; }
        for (x, y) in [(s.l, t.l), (s.r, t.r), (s.patch, t.patch), (s.energy, t.energy)] { assert!((x - y).abs() < 1e-12); }
    }
    #[test]
    fn contact_force_is_the_bisection_solution() {
        let dt = 1.0 / 48000.0; let mut worst = 0.0f64; let mut n = 0;
        for m in crate::MalletType::all() { for free in [1e-9, 1e-6, 1e-4, 1e-3, 3e-3] { for g in [1e-9, 1e-8, 1e-7] { for vel in [-5.0, -0.5, 0.0, 0.5, 9.0] {
            let c = dt * dt / m.mass + g; let prev = free - vel * dt;
            let phi = |f: f64| { let d = free - c * f; if d <= 0.0 { 0.0 } else { (m.k_c * d.powf(m.alpha) * (1.0 + m.lambda * (d - prev) / dt)).max(0.0) } };
            let (mut lo, mut hi) = (0.0, free / c); for _ in 0..200 { let mid = 0.5 * (lo + hi); if mid < phi(mid) { lo = mid } else { hi = mid } }
            for guess in [0.0, 0.3 * free / c, 1e3] {
                let f = contact_force(free, c, m.k_c, m.alpha, m.lambda, prev, dt, guess); assert!(f > 0.0);
                worst = worst.max((f - hi).abs() / (free / c)); n += 1;
            }
        } } } }
        println!("{n} cases, largest error {worst:.1e} of the largest possible force"); assert!(worst < 1e-12);
    }
}
