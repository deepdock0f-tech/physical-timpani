//! Consistency check of src/vk.rs against a direct grid computation (same physics: stress-free rim, smooth basis).
//!   cargo run --release --bin vk_check
//! Takes a membrane shape w = Σ q_i φ_i with a few modes, computes on a fine Cartesian grid
//!   c_s = ∫ Ψ_s (−E H (w_xx w_yy − w_xy²)) / (κ_s⁴ ‖Ψ_s‖²),   f_i = ∫ φ_i L(w, F)
//! and compares with VkCoupling (c_s via its table, f_i via one update()).
use timpani_core::*;

fn main() {
    let mut p = DrumParams::drum_26(); p.vk_x_max = 6.0; p.vk_tol = 0.0; p.vk_decim = 1;
    let mut d = Drum::new(p.clone(), 48000.0);
    let a = p.radius;
    // a few modes with amplitudes (m) — (1,1)cos, (0,1), (2,1)sin, (1,2)cos
    let pick = [(1u32, 1u32, false, 1e-3), (0, 1, false, 5e-4), (2, 1, true, 4e-4), (1, 2, false, 3e-4)];
    let nm = d.n_modes();
    let mut q = vec![0.0; nm];
    for &(m, n, s, amp) in &pick {
        let i = (0..nm).find(|&i| d.m[i] == m && d.n[i] == n && d.is_sin[i] == s).unwrap(); q[i] = amp;
    }
    let vk = d.vk.as_mut().unwrap();
    vk.update(&q);
    let f_modal = vk.force.clone();
    // grid
    let ng = 801; let h = 2.0 * a / (ng - 1) as f64;
    let pos = |i: usize| -a + i as f64 * h;
    let idx = |i: usize, j: usize| i * ng + j;
    let mut w = vec![0.0; ng * ng];
    for i in 0..ng { for j in 0..ng { let (x, y) = (pos(i), pos(j)); let r = (x * x + y * y).sqrt() / a; if r < 1.0 {
        let th = y.atan2(x); w[idx(i, j)] = (0..nm).filter(|&k| q[k] != 0.0).map(|k| q[k] * d.phi(k, r, th)).sum(); } } }
    let der = |f: &Vec<f64>, k: usize| ((f[k + ng] - 2.0 * f[k] + f[k - ng]) / (h * h), (f[k + 1] - 2.0 * f[k] + f[k - 1]) / (h * h),
        (f[k + ng + 1] - f[k + ng - 1] - f[k - ng + 1] + f[k - ng - 1]) / (4.0 * h * h));
    let eh = p.e_mod * p.thickness;
    let inside = |k: usize| { let (x, y) = (pos(k / ng), pos(k % ng)); (x * x + y * y).sqrt() < a };
    let mut rhs = vec![0.0; ng * ng];
    for i in 1..ng - 1 { for j in 1..ng - 1 { let k = idx(i, j); if inside(k) { let (xx, yy, xy) = der(&w, k); rhs[k] = -eh * (xx * yy - xy * xy); } } }
    let mut fgrid = vec![0.0; ng * ng];
    let xm = p.vk_x_max;
    let mut cs = vec![];
    for mm in 0..(xm as usize + 2) { for x in vk::clamped_roots(mm, xm) {
        let kap = x / a; let (jma, ima) = (bessel::jn(mm, x), vk::i_n(mm, x));
        for sn in if mm == 0 { vec![false] } else { vec![false, true] } {
            let psi: Vec<f64> = (0..ng * ng).map(|k| { if !inside(k) { return 0.0; } let (xx, yy) = (pos(k / ng), pos(k % ng));
                let (r, th) = ((xx * xx + yy * yy).sqrt(), yy.atan2(xx));
                (bessel::jn(mm, kap * r) / jma - vk::i_n(mm, kap * r) / ima) * if sn { (mm as f64 * th).sin() } else { (mm as f64 * th).cos() } }).collect();
            let n2: f64 = psi.iter().map(|v| v * v).sum::<f64>() * h * h;
            let c = psi.iter().zip(&rhs).map(|(a, b)| a * b).sum::<f64>() * h * h / (kap.powi(4) * n2);
            cs.push((mm, sn, x, c));
            for k in 0..ng * ng { fgrid[k] += c * psi[k]; }
        } } }
    println!("stress coefficients c_s: (m, sin, κa) grid / modal");
    let vk = d.vk.as_ref().unwrap();
    for (s, (mm, sn, x, c)) in cs.iter().enumerate() { println!("  ({mm},{sn},{x:.3})  {c:+.4e} / {:+.4e}", vk_cs(vk, s)); }
    // force projection for a handful of modes
    let mut lwf = vec![0.0; ng * ng];
    for i in 1..ng - 1 { for j in 1..ng - 1 { let k = idx(i, j); if inside(k) {
        let (wx, wy, wxy) = der(&w, k); let (fx, fy, fxy) = der(&fgrid, k); lwf[k] = wx * fy + wy * fx - 2.0 * wxy * fxy; } } }
    println!("force f_i = ∫ φ_i L(w,F): grid / modal");
    for (m, n, s) in [(1u32, 1u32, false), (0, 1, false), (1, 2, false), (2, 1, true), (3, 1, false), (0, 2, false), (1, 3, false), (3, 2, true), (5, 3, false)] {
        let i = (0..nm).find(|&i| d.m[i] == m && d.n[i] == n && d.is_sin[i] == s).unwrap();
        let mut acc = 0.0;
        for k in 0..ng * ng { if inside(k) && lwf[k] != 0.0 { let (x, y) = (pos(k / ng), pos(k % ng)); acc += lwf[k] * d.phi(i, (x * x + y * y).sqrt() / a, y.atan2(x)); } }
        println!("  ({m},{n},{s})  {:+.4e} / {:+.4e}", acc * h * h, f_modal[i]);
    }
}

fn vk_cs(v: &vk::VkCoupling, s: usize) -> f64 { v.stress_coef(s) }
