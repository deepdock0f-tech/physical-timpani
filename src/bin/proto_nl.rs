//! PROTOTYPE, offline only (not the engine, no default changes): does a geometrically nonlinear membrane
//! (von Kármán stress) make the high frequencies GROW after a hard strike, as in the recordings (docs/DEVLOG.md
//! 2026-11-25 "割れたような音"), where the Berger approximation of the engine does not?
//!
//!   cargo run --release --bin proto_nl            (~ several minutes; writes out/proto/*.wav)
//!
//! Finite-difference membrane on a square grid (h = a/64) clipped to the disk, w = 0 outside.
//!   σe w_tt = T0 ∇²w − D ∇⁴w + NL + c1 ∇²w_t − 2 σe γ w_t + p_mallet
//!   NL = 0 (linear) | ΔT ∇²w, ΔT = E H /(2(1−ν²) A) ∫|∇w|² (Berger, as the engine) |
//!        L(w, F), ∇⁴F = −(E H / 2) L(w, w), L(a,b) = a_xx b_yy + a_yy b_xx − 2 a_xy b_xy (von Kármán; F by FFT on a
//!        2× padded periodic grid, i.e. the disk is surrounded by an in-plane elastic sheet — an approximation of the rim)
//! Same material (E, H, ν, σ), radius, pitch (TEST_F11), Medium mallet (Hunt–Crossley, Hertz pressure profile),
//! strike r/a 0.75 θ 0.18, pickups r/a 0.55 θ 0.9 / 2.3 (velocity) as the engine. Simplifications (so the result
//! is about the DIFFERENCE between the three NL forms, not about the timpani sound): air loading = one uniform
//! added mass (μ of (1,1)), so the overtone ratios are those of a plain membrane (1.34, 1.66, …), no kettle,
//! losses γ = gamma_base + c1 term matched to gamma_f2 at 1 kHz.
use timpani_core::instrument::vel_to_speed;
use timpani_core::targets::TEST_F11;
use timpani_core::*;

const N: usize = 256;          // grid incl. padding
const C: usize = 128;          // centre index
const SR: f64 = 48000.0;
static mut SECS: f64 = 0.30;
static mut C1_SCALE: f64 = 1.0;
/// diagnostics: stress from a spatially low-passed w (Hz equivalent of the wavenumber, 0 = off), and low-pass of the nonlinear force
static mut LPF_W: f64 = 0.0;
static mut LPF_F: f64 = 0.0;
static mut LPF_S: f64 = 0.0; // low-pass of the stress function F itself
static mut FREE_X: f64 = 10.0;
static mut FREE_BERGER: bool = false; // FreeEdge + the uniform (Berger) tension // FreeEdge: stress = Σ c_s Ψ_s (clamped-plate functions, F = F_n = 0 at the rim), κa < FREE_X

#[derive(Clone, Copy, PartialEq)]
enum Nl { Linear, Berger, VonKarman, FreeEdge }

struct Fft { tw_re: Vec<f64>, tw_im: Vec<f64>, rev: Vec<usize> }
impl Fft {
    fn new() -> Fft {
        let bits = N.trailing_zeros();
        let rev = (0..N).map(|i| i.reverse_bits() >> (usize::BITS - bits)).collect();
        let tw_re = (0..N / 2).map(|k| (-2.0 * std::f64::consts::PI * k as f64 / N as f64).cos()).collect();
        let tw_im = (0..N / 2).map(|k| (-2.0 * std::f64::consts::PI * k as f64 / N as f64).sin()).collect();
        Fft { tw_re, tw_im, rev }
    }
    fn line(&self, re: &mut [f64], im: &mut [f64], inv: bool) {
        for i in 0..N { let j = self.rev[i]; if i < j { re.swap(i, j); im.swap(i, j); } }
        let mut size = 2;
        while size <= N {
            let step = N / size;
            for st in (0..N).step_by(size) {
                for k in 0..size / 2 {
                    let (wr, wi) = (self.tw_re[k * step], if inv { -self.tw_im[k * step] } else { self.tw_im[k * step] });
                    let (u, v) = (st + k, st + k + size / 2);
                    let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr);
                    re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti;
                }
            }
            size <<= 1;
        }
    }
    /// in-place 2D FFT on row-major N×N
    fn fft2(&self, re: &mut [f64], im: &mut [f64], inv: bool, tr: &mut [f64], ti: &mut [f64]) {
        for r in 0..N { self.line(&mut re[r * N..(r + 1) * N], &mut im[r * N..(r + 1) * N], inv); }
        for c in 0..N {
            for r in 0..N { tr[r] = re[r * N + c]; ti[r] = im[r * N + c]; }
            self.line(&mut tr[..N], &mut ti[..N], inv);
            for r in 0..N { re[r * N + c] = tr[r]; im[r * N + c] = ti[r]; }
        }
        if inv { let s = 1.0 / (N * N) as f64; for v in re.iter_mut() { *v *= s; } for v in im.iter_mut() { *v *= s; } }
    }
}

fn run(nl: Nl, speed: f64) -> Vec<f64> {
    let p = DrumParams::drum_26();
    let a = p.radius; let h = a / 64.0; let dt = 1.0 / SR;
    let mu11 = p.air_a * 3.8317f64.powf(-p.air_p);
    let se = p.sigma * (1.0 + mu11);
    let k11 = 3.8317 / a;
    let t0 = se * (2.0 * std::f64::consts::PI * TEST_F11 / k11).powi(2);
    let d_bend = p.e_mod * p.thickness.powi(3) / (12.0 * (1.0 - p.poisson * p.poisson));
    let c_wave = (t0 / se).sqrt();
    let k1k = 2.0 * std::f64::consts::PI * 1000.0 / c_wave;
    let c1 = p.gamma_f2 * 2.0 * se / (k1k * k1k) * unsafe { C1_SCALE };
    let gam = p.gamma_base;
    let eh = p.e_mod * p.thickness;
    let berger_c = eh / (2.0 * (1.0 - p.poisson * p.poisson)) / (std::f64::consts::PI * a * a);
    let idx = |i: usize, j: usize| i * N + j;
    let pos = |i: usize| (i as f64 - C as f64) * h;
    let inside: Vec<bool> = (0..N * N).map(|k| { let (i, j) = (k / N, k % N); (pos(i).powi(2) + pos(j).powi(2)).sqrt() < a }).collect();

    // mallet contact profile (Hertz pressure ∝ sqrt(1 − ρ²/rc²)), Σ prof = 1
    let m = MalletType::MEDIUM;
    let (sx, sy) = (0.75 * a * 0.18f64.cos(), 0.75 * a * 0.18f64.sin());
    let mut prof: Vec<(usize, f64)> = vec![];
    for i in 0..N { for j in 0..N {
        let rr = ((pos(i) - sx).powi(2) + (pos(j) - sy).powi(2)).sqrt();
        if rr < m.r_contact && inside[idx(i, j)] { prof.push((idx(i, j), (1.0 - (rr / m.r_contact).powi(2)).sqrt())); }
    } }
    let s: f64 = prof.iter().map(|x| x.1).sum(); for x in prof.iter_mut() { x.1 /= s; }

    // pickups (bilinear)
    let pick = |th: f64| { let (x, y) = (0.55 * a * th.cos() / h + C as f64, 0.55 * a * th.sin() / h + C as f64);
        let (i, j) = (x.floor() as usize, y.floor() as usize); let (fx, fy) = (x - i as f64, y - j as f64);
        vec![(idx(i, j), (1.0 - fx) * (1.0 - fy)), (idx(i + 1, j), fx * (1.0 - fy)), (idx(i, j + 1), (1.0 - fx) * fy), (idx(i + 1, j + 1), fx * fy)] };
    let picks = [pick(0.9), pick(2.3)];

    let nn = N * N;
    let (mut w, mut wp, mut wn) = (vec![0.0; nn], vec![0.0; nn], vec![0.0; nn]);
    let (mut lap, mut lap2) = (vec![0.0; nn], vec![0.0; nn]);
    let (mut wxx, mut wyy, mut wxy) = (vec![0.0; nn], vec![0.0; nn], vec![0.0; nn]);
    let (mut fr, mut fi) = (vec![0.0; nn], vec![0.0; nn]);
    let (mut gxx, mut gyy, mut gxy) = (vec![0.0; nn], vec![0.0; nn], vec![0.0; nn]);
    let mut gim = vec![0.0; nn];
    let (mut tr, mut ti) = (vec![0.0; N], vec![0.0; N]);
    let mut nlf = vec![0.0; nn];
    let fft = Fft::new();
    // FD-consistent spectral symbols
    let sym = |q: usize| { let kk = 2.0 * std::f64::consts::PI * (if q < N / 2 { q as f64 } else { q as f64 - N as f64 }) / N as f64; kk };
    let mut s_xx = vec![0.0; nn]; let mut s_yy = vec![0.0; nn]; let mut s_xy = vec![0.0; nn]; let mut inv_bih = vec![0.0; nn];
    for q1 in 0..N { for q2 in 0..N {
        let (k1, k2) = (sym(q1), sym(q2));
        let dxx = -4.0 / (h * h) * (k1 / 2.0).sin().powi(2); let dyy = -4.0 / (h * h) * (k2 / 2.0).sin().powi(2);
        let k = idx(q1, q2);
        s_xx[k] = dxx; s_yy[k] = dyy; s_xy[k] = -(k1.sin() * k2.sin()) / (h * h); // (i sin k1 / h)(i sin k2 / h)
        let l2 = (dxx + dyy).powi(2);
        inv_bih[k] = if l2 > 0.0 { 1.0 / l2 } else { 0.0 };
    } }

    // wavenumber masks for the diagnostics
    let kmag = |k: usize| { let (k1, k2) = (sym(k / N), sym(k % N)); ((k1 * k1 + k2 * k2).sqrt()) / h };
    let (lw, lf, ls) = unsafe { (LPF_W, LPF_F, LPF_S) };
    let mask_s: Vec<f64> = (0..nn).map(|k| if ls <= 0.0 || kmag(k) < 2.0 * std::f64::consts::PI * ls / c_wave { 1.0 } else { 0.0 }).collect();
    let mask_w: Vec<f64> = (0..nn).map(|k| if kmag(k) < 2.0 * std::f64::consts::PI * lw / c_wave { 1.0 } else { 0.0 }).collect();
    let mask_f: Vec<f64> = (0..nn).map(|k| if kmag(k) < 2.0 * std::f64::consts::PI * lf / c_wave { 1.0 } else { 0.0 }).collect();
    let (mut wl, mut wli) = (vec![0.0; nn], vec![0.0; nn]);
    let (mut lxx, mut lyy, mut lxy) = (vec![0.0; nn], vec![0.0; nn], vec![0.0; nn]);
    // FreeEdge basis on the grid (same functions as src/vk.rs)
    let mut basis: Vec<(Vec<f64>, f64)> = vec![]; // (Ψ_s on grid, 1/(κ⁴‖Ψ‖²))
    if nl == Nl::FreeEdge {
        let xm = unsafe { FREE_X };
        for mm in 0..(xm as usize + 2) { for x in timpani_core::vk::clamped_roots(mm, xm) {
            let kap = x / a; let (jma, ima) = (bessel::jn(mm, x), timpani_core::vk::i_n(mm, x));
            for sn in if mm == 0 { vec![false] } else { vec![false, true] } {
                let psi: Vec<f64> = (0..nn).map(|k| { if !inside[k] { return 0.0; } let (xx, yy) = (pos(k / N), pos(k % N));
                    let (r, th) = ((xx * xx + yy * yy).sqrt(), yy.atan2(xx));
                    let pr = bessel::jn(mm, kap * r) / jma - timpani_core::vk::i_n(mm, kap * r) / ima;
                    pr * if sn { (mm as f64 * th).sin() } else { (mm as f64 * th).cos() } }).collect();
                let n2: f64 = psi.iter().map(|v| v * v).sum::<f64>() * h * h;
                basis.push((psi, 1.0 / (kap.powi(4) * n2)));
            } } }
        eprintln!("FreeEdge: {} stress functions (κa < {xm})", basis.len());
    }
    let (mut y, mut yp) = (-2.0 * speed * dt, -3.0 * speed * dt);
    let mut dprev = y; let mut in_contact = true;
    let steps = (unsafe { SECS } * SR) as usize;
    let mut out = Vec::with_capacity(steps);
    for _n in 0..steps {
        // Laplacians
        for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j);
            lap[k] = (w[k + N] + w[k - N] + w[k + 1] + w[k - 1] - 4.0 * w[k]) / (h * h); } }
        for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j);
            lap2[k] = (lap[k + N] + lap[k - N] + lap[k + 1] + lap[k - 1] - 4.0 * lap[k]) / (h * h); } }
        // nonlinear term
        match nl {
            Nl::Linear => {}
            Nl::Berger => {
                let mut g2 = 0.0;
                for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j);
                    let gx = (w[k + N] - w[k - N]) / (2.0 * h); let gy = (w[k + 1] - w[k - 1]) / (2.0 * h); g2 += gx * gx + gy * gy; } }
                let dtn = berger_c * g2 * h * h;
                for k in 0..nn { nlf[k] = dtn * lap[k]; }
            }
            Nl::FreeEdge => {
                for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j);
                    wxx[k] = (w[k + N] - 2.0 * w[k] + w[k - N]) / (h * h);
                    wyy[k] = (w[k + 1] - 2.0 * w[k] + w[k - 1]) / (h * h);
                    wxy[k] = (w[k + N + 1] - w[k + N - 1] - w[k - N + 1] + w[k - N - 1]) / (4.0 * h * h); } }
                for k in 0..nn { fr[k] = 0.0; }
                for (psi, inv) in &basis {
                    let mut c = 0.0;
                    for k in 0..nn { if inside[k] { c += psi[k] * (-eh * (wxx[k] * wyy[k] - wxy[k] * wxy[k])); } }
                    c *= h * h * inv;
                    for k in 0..nn { fr[k] += c * psi[k]; }
                }
                for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j);
                    gxx[k] = (fr[k + N] - 2.0 * fr[k] + fr[k - N]) / (h * h);
                    gyy[k] = (fr[k + 1] - 2.0 * fr[k] + fr[k - 1]) / (h * h);
                    gxy[k] = (fr[k + N + 1] - fr[k + N - 1] - fr[k - N + 1] + fr[k - N - 1]) / (4.0 * h * h); } }
                for k in 0..nn { nlf[k] = if inside[k] { wxx[k] * gyy[k] + wyy[k] * gxx[k] - 2.0 * wxy[k] * gxy[k] } else { 0.0 }; }
                if unsafe { FREE_BERGER } {
                    let mut g2 = 0.0;
                    for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j);
                        let gx = (w[k + N] - w[k - N]) / (2.0 * h); let gy = (w[k + 1] - w[k - 1]) / (2.0 * h); g2 += gx * gx + gy * gy; } }
                    let dtn = berger_c * g2 * h * h;
                    for k in 0..nn { if inside[k] { nlf[k] += dtn * lap[k]; } }
                }
            }
            Nl::VonKarman => {
                for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j);
                    wxx[k] = (w[k + N] - 2.0 * w[k] + w[k - N]) / (h * h);
                    wyy[k] = (w[k + 1] - 2.0 * w[k] + w[k - 1]) / (h * h);
                    wxy[k] = (w[k + N + 1] - w[k + N - 1] - w[k - N + 1] + w[k - N - 1]) / (4.0 * h * h); } }
                if lw > 0.0 {
                    wl.copy_from_slice(&w); for v in wli.iter_mut() { *v = 0.0; }
                    fft.fft2(&mut wl, &mut wli, false, &mut tr, &mut ti);
                    for k in 0..nn { wl[k] *= mask_w[k]; wli[k] *= mask_w[k]; }
                    fft.fft2(&mut wl, &mut wli, true, &mut tr, &mut ti);
                    for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j);
                        lxx[k] = (wl[k + N] - 2.0 * wl[k] + wl[k - N]) / (h * h);
                        lyy[k] = (wl[k + 1] - 2.0 * wl[k] + wl[k - 1]) / (h * h);
                        lxy[k] = (wl[k + N + 1] - wl[k + N - 1] - wl[k - N + 1] + wl[k - N - 1]) / (4.0 * h * h); } }
                    for k in 0..nn { fr[k] = -eh * (lxx[k] * lyy[k] - lxy[k] * lxy[k]); fi[k] = 0.0; }
                } else {
                    for k in 0..nn { fr[k] = -eh * (wxx[k] * wyy[k] - wxy[k] * wxy[k]); fi[k] = 0.0; }
                }
                fft.fft2(&mut fr, &mut fi, false, &mut tr, &mut ti);
                for k in 0..nn { fr[k] *= inv_bih[k] * mask_s[k]; fi[k] *= inv_bih[k] * mask_s[k]; }
                for (g, sy_) in [(&mut gxx, &s_xx), (&mut gyy, &s_yy), (&mut gxy, &s_xy)] {
                    for k in 0..nn { g[k] = fr[k] * sy_[k]; gim[k] = fi[k] * sy_[k]; }
                    fft.fft2(g, &mut gim, true, &mut tr, &mut ti);
                }
                for k in 0..nn { nlf[k] = wxx[k] * gyy[k] + wyy[k] * gxx[k] - 2.0 * wxy[k] * gxy[k]; }
                if lf > 0.0 {
                    for k in 0..nn { if !inside[k] { nlf[k] = 0.0; } wli[k] = 0.0; }
                    fft.fft2(&mut nlf, &mut wli, false, &mut tr, &mut ti);
                    for k in 0..nn { nlf[k] *= mask_f[k]; wli[k] *= mask_f[k]; }
                    fft.fft2(&mut nlf, &mut wli, true, &mut tr, &mut ti);
                }
            }
        }
        // mallet (explicit Hunt–Crossley)
        let mut force = 0.0;
        if in_contact {
            let wm: f64 = prof.iter().map(|&(k, c)| c * w[k]).sum();
            let delta = y - wm;
            if delta > 0.0 { force = (m.k_c * delta.powf(m.alpha) * (1.0 + m.lambda * (delta - dprev) / dt)).max(0.0); }
            dprev = delta;
            let yn = 2.0 * y - yp - dt * dt * force / m.mass; yp = y; y = yn;
            if delta < -0.003 && y < yp { in_contact = false; }
        }
        // update
        let g1 = 1.0 + gam * dt; let g0 = 1.0 - gam * dt;
        for k in 0..nn {
            if !inside[k] { wn[k] = 0.0; continue; }
            let r = t0 * lap[k] - d_bend * lap2[k] + nlf[k];
            wn[k] = (2.0 * w[k] - g0 * wp[k] + dt * dt / se * r) / g1;
        }
        // c1 ∇² w_t (explicit, backward difference) and mallet pressure
        for i in 1..N - 1 { for j in 1..N - 1 { let k = idx(i, j); if !inside[k] { continue; }
            let lv = (w[k + N] - wp[k + N] + w[k - N] - wp[k - N] + w[k + 1] - wp[k + 1] + w[k - 1] - wp[k - 1] - 4.0 * (w[k] - wp[k])) / (h * h);
            wn[k] += dt / se * c1 * lv / g1; } }
        if force > 0.0 { for &(k, c) in &prof { wn[k] += dt * dt / se * force * c / (h * h) / g1; } }
        let v: f64 = picks.iter().map(|pk| pk.iter().map(|&(k, c)| c * (wn[k] - w[k])).sum::<f64>()).sum::<f64>() * 0.5 / dt;
        out.push(v);
        std::mem::swap(&mut wp, &mut w); std::mem::swap(&mut w, &mut wn);
        if !v.is_finite() { eprintln!("unstable"); break; }
    }
    out
}

// ---- analysis (same definitions as diag_attack) ----
fn power(x: &[f64], n: usize) -> Vec<f64> {
    let mut re = vec![0.0; n]; let mut im = vec![0.0; n];
    let len = x.len().min(n);
    for k in 0..len { re[k] = x[k] * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / len as f64).cos()); }
    let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= n {
        let ang = -2.0 * std::f64::consts::PI / size as f64;
        for st in (0..n).step_by(size) { for k in 0..size / 2 {
            let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin()); let (u, v) = (st + k, st + k + size / 2);
            let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr);
            re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti; } }
        size <<= 1;
    }
    (0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
}
const WINDOWS: [(f64, f64); 5] = [(0.0, 5.0), (5.0, 15.0), (15.0, 40.0), (40.0, 80.0), (80.0, 150.0)];
fn analyse(x: &[f64]) -> Vec<(f64, f64)> {
    let sr = SR;
    let peak = x.iter().fold(0f64, |a, &b| a.max(b.abs()));
    let on = x.iter().position(|v| v.abs() > 0.1 * peak).unwrap_or(0).saturating_sub((0.002 * sr) as usize);
    let tot: f64 = x[on..on + (0.1 * sr) as usize].iter().map(|v| v * v).sum();
    let n = 1 << 14; let df = sr / n as f64;
    WINDOWS.iter().map(|&(a, b)| {
        let seg = &x[on + (a * 1e-3 * sr) as usize..on + (b * 1e-3 * sr) as usize];
        let ps = power(seg, n);
        let e: f64 = ps.iter().sum(); let scale = seg.iter().map(|v| v * v).sum::<f64>() / e.max(1e-300);
        let band = |lo: f64| ps[(lo / df) as usize..].iter().sum::<f64>() * scale;
        (10.0 * (band(1000.0) / tot).max(1e-30).log10(), 10.0 * (band(3000.0) / tot).max(1e-30).log10())
    }).collect()
}

fn main() {
    std::fs::create_dir_all("out/proto").unwrap();
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--free") {
        // diagnostic: the stress model of src/vk.rs (stress-free rim, smooth basis) inside the FD membrane, fff
        let xm: f64 = args[i + 1].parse().unwrap(); unsafe { FREE_X = xm; FREE_BERGER = args.iter().any(|a| a == "--berger"); }
        let x = run(Nl::FreeEdge, 9.0);
        print!("fff FreeEdge κa<{xm}{}:", if unsafe { FREE_BERGER } { " + Berger" } else { "" });
        for (k, (b1, b3)) in analyse(&x).iter().enumerate() { print!("  {:.0}-{:.0}ms {b1:.1}/{b3:.1}", WINDOWS[k].0, WINDOWS[k].1); }
        println!();
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--lpf") {
        // diagnostic: which bandwidth of the nonlinearity matters (fff, default losses). --lpf <w Hz> <force Hz>
        let (a1, a2): (f64, f64) = (args[i + 1].parse().unwrap(), args[i + 2].parse().unwrap());
        let a3: f64 = args.get(i + 3).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        unsafe { LPF_W = a1; LPF_F = a2; LPF_S = a3; }
        if a3 > 0.0 { print!("[stress F < {a3} Hz] "); }
        let x = run(Nl::VonKarman, 9.0);
        print!("fff vK, stress from w < {a1} Hz (0 = all), force < {a2} Hz (0 = all):");
        for (k, (b1, b3)) in analyse(&x).iter().enumerate() { print!("  {:.0}-{:.0}ms {b1:.1}/{b3:.1}", WINDOWS[k].0, WINDOWS[k].1); }
        println!();
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--c1") {
        // diagnostic: weaker frequency-dependent loss (gamma_f2 is a provisional class-D value), fff only
        let sc: f64 = args[i + 1].parse().unwrap(); unsafe { C1_SCALE = sc; }
        for (nl, name) in [(Nl::Linear, "linear"), (Nl::VonKarman, "vonkarman")] {
            let x = run(nl, 9.0);
            print!("fff c1×{sc} {name:<10}:");
            for (k, (a1, a3)) in analyse(&x).iter().enumerate() { print!("  {:.0}-{:.0}ms {a1:.1}/{a3:.1}", WINDOWS[k].0, WINDOWS[k].1); }
            println!();
            wav::write_stereo(&format!("out/proto/fff_{name}_c1x{sc}.wav"), &x, &x, SR as u32, Some(0.89 / x.iter().fold(0f64, |a, &b| a.max(b.abs())))).unwrap();
        }
        return;
    }
    if std::env::args().any(|a| a == "--check") {
        // linear sanity check: pitch of (1,1) and the plain-membrane overtone ratios
        unsafe { SECS = 1.6; }
        let x = run(Nl::Linear, 1.33);
        let m = timpani_core::measure::measure(&x, SR, Some(TEST_F11));
        println!("linear check: f11 {:.2} Hz (target {TEST_F11}), RMS-normalised peaks near 1.504/1.981/2.443/2.898 (plain membrane has 1.34/1.66/1.98/2.30):", m.f11);
        for pt in &m.partials { println!("  {:?}", pt); }
        println!("  T60 (1,1) {:.2} s", m.t60[0]);
        return;
    }
    // speeds of the A/B curve R (9·v^3.75): mf (76/127) and fff (127/127); also the current default curve's fff
    let r_curve = |v: f64| 9.0 * v.powf(3.75);
    let cases = [("mf", r_curve(0.6)), ("fff", r_curve(1.0))];
    let _ = vel_to_speed;
    let mut wavs = vec![];
    for (dn, sp) in cases {
        for (nl, name) in [(Nl::Linear, "linear"), (Nl::Berger, "berger"), (Nl::VonKarman, "vonkarman")] {
            let t = std::time::Instant::now();
            let x = run(nl, sp);
            let an = analyse(&x);
            let rms = 10.0 * (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).log10();
            print!("{dn:>4} {sp:5.2} m/s {name:<10} ({:.0} s) RMS {rms:6.1} dB | >1k / >3k dB per window:", t.elapsed().as_secs_f64());
            for (i, (a1, a3)) in an.iter().enumerate() { print!("  {:.0}-{:.0}ms {a1:.1}/{a3:.1}", WINDOWS[i].0, WINDOWS[i].1); }
            println!();
            wavs.push((format!("{dn}_{name}"), x));
        }
    }
    let peak = wavs.iter().flat_map(|w| w.1.iter()).fold(0f64, |a, &b| a.max(b.abs()));
    for (name, x) in &wavs {
        // short fade-in of silence + the strike, common gain
        wav::write_stereo(&format!("out/proto/{name}.wav"), x, x, SR as u32, Some(0.89 / peak)).unwrap();
    }
    println!("wrote out/proto/*.wav (common gain)");
}
