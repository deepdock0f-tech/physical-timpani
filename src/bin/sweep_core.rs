//! Felt over a hard core (MalletType core_*): search values whose attack changes with the dynamic like the recordings.
//!   cargo run --release --bin sweep_core
//! For f (102), ff (114), fff (127) [speeds of the current curve]: first peak (time, 50 % width) of the output and the
//! 1–2.5 / 2.5–5 kHz shares of the first 30 ms (dB re 40 Hz–20 kHz), compared with the A# close-mic medians
//! (analysis/dyn_compare.py). Strike component and local stiffening off; Medium r_contact.
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;
const SR: f64 = 48000.0;
// targets from analysis/dyn_targets.json, A# cls medians, p mf f ff fff:
// (first peak ms, width ms, 300 Hz–1 kHz, 1–2.5 kHz, 2.5–5 kHz of the first 30 ms, dB)
const TGT: [(f64, f64, f64, f64, f64); 5] = [(6.54, 2.22, -19.5, -58.6, -64.5), (7.59, 2.10, -16.1, -48.2, -61.9), (7.57, 1.71, -13.3, -34.9, -56.6),
    (7.53, 1.65, -9.7, -26.3, -43.4), (1.47, 0.85, -4.9, -11.6, -20.0)];
const VELS: [f64; 5] = [57.0, 76.0, 102.0, 114.0, 127.0];

fn bands(x: &[f64]) -> (f64, f64, f64) {
    let n = x.len(); let nf = 4096; let df = SR / nf as f64;
    let mut re = vec![0.0; nf]; let mut im = vec![0.0; nf];
    for k in 0..n.min(nf) { re[k] = x[k] * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / n as f64).cos()); }
    let mut j = 0;
    for i in 1..nf { let mut b = nf >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= nf { let ang = -2.0 * std::f64::consts::PI / size as f64;
        for st in (0..nf).step_by(size) { for k in 0..size / 2 { let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin()); let (u, v) = (st + k, st + k + size / 2);
            let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr); re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti; } } size <<= 1; }
    let e = |l: f64, h: f64| (((l / df) as usize)..((h / df) as usize).min(nf / 2)).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f64>();
    let t = e(40.0, 20000.0);
    (10.0 * (e(300.0, 1000.0) / t).log10(), 10.0 * (e(1000.0, 2500.0) / t).log10(), 10.0 * (e(2500.0, 5000.0) / t).log10())
}

pub fn attack(d: &mut Drum, m: MalletType, vel: f64) -> (f64, f64, f64, f64, f64) {
    d.silence(); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
    let sp = vel_to_speed(vel / 127.0); d.set_strike_intent(sp);
    d.strike(Strike { mallet: m, velocity: sp, r: 0.75, theta: 0.18 });
    let x: Vec<f64> = (0..(0.06 * SR) as usize).map(|_| { let (a, b) = d.tick(); 0.5 * (a + b) }).collect();
    let pk = x.iter().fold(0f64, |a, &b| a.max(b.abs()));
    let on = x.iter().position(|v| v.abs() > 0.1 * pk).unwrap_or(0).saturating_sub(2);
    let y = &x[on..];
    let w = (0.012 * SR) as usize;
    let i = (0..w.min(y.len())).max_by(|&a, &b| y[a].abs().partial_cmp(&y[b].abs()).unwrap()).unwrap();
    let a = y[i].abs();
    let (mut l, mut r) = (i, i);
    while l > 0 && y[l].abs() > 0.5 * a { l -= 1; }
    while r < y.len() - 1 && y[r].abs() > 0.5 * a { r += 1; }
    let (b0, b1, b2) = bands(&y[..(0.03 * SR) as usize]);
    (i as f64 / SR * 1e3, (r - l) as f64 / SR * 1e3, b0, b1, b2)
}

fn score(d: &mut Drum, m: MalletType) -> (f64, String) {
    let mut err = 0.0; let mut s = String::new();
    for (k, &v) in VELS.iter().enumerate() {
        let (t, w, b0, b1, b2) = attack(d, m, v); let g = TGT[k];
        err += ((t - g.0) / 1.5).powi(2) + ((w - g.1) / 0.4).powi(2) + ((b0 - g.2) / 5.0).powi(2) + ((b1 - g.3) / 5.0).powi(2) + ((b2 - g.4) / 6.0).powi(2);
        s += &format!(" |{t:4.1}/{w:4.2} {b0:5.1} {b1:5.1} {b2:5.1}");
    }
    (err, s)
}

fn main() {
    if std::env::args().any(|a| a == "--why") {
        // where does the soft strikes' 1–2.5 kHz come from? switch structure parts off (Medium as now)
        let mk = |f: &dyn Fn(&mut DrumParams)| { let mut p = DrumParams::drum_26(); p.casc_k = 0.0; p.local_k3 = 0.0; f(&mut p); p };
        let cases: Vec<(&str, DrumParams)> = vec![("as now", mk(&|_| {})), ("no thud boost (pick_m0 1)", mk(&|p| p.pick_m0 = 1.0)),
            ("no high-mode ext.", mk(&|p| p.hf_j_max = 0.0)), ("rad_m 4", mk(&|p| p.rad_m = 4.0)), ("j_max 40 (modes < ~1.8 kHz)", mk(&|p| { p.j_max = 40.0; p.hf_j_max = 0.0; })),
            ("gamma_int_f2 30", mk(&|p| p.gamma_int_f2 = 30.0)), ("no Berger", mk(&|p| p.nonlinear = false))];
        for (name, p) in cases {
            let mut d = Drum::new(p.clone(), SR);
            let (e, s) = score(&mut d, MalletType::MEDIUM);
            println!("{name:<32}{s}  err {e:6.1}");
        }
        return;
    }
    let mut p = DrumParams::drum_26(); p.casc_k = 0.0; p.local_k3 = 0.0;
    let base = MalletType::MEDIUM;
    println!("{:<46} | p: t1/w1 300-1k 1-2.5k 2.5-5k | mf | f | ff | fff", "");
    let tg: String = TGT.iter().map(|g| format!(" |{:4.1}/{:4.2} {:5.1} {:5.1} {:5.1}", g.0, g.1, g.2, g.3, g.4)).collect();
    println!("{:<46}{tg}", "TARGET (A# cls median)");
    let mut d0 = Drum::new(p.clone(), SR);
    let (e, s) = score(&mut d0, base); println!("{:<46}{s}  err {e:6.1}", "now (felt only, K3 off, no strike comp.)");
    let mut cfgs = vec![];
    let grid2 = std::env::args().any(|a| a == "--grid2");
    if !grid2 {
    for &kc in &[3e6, 1e7, 3e7, 1e8] { for &al in &[2.3, 3.0] { for &cd in &[0.0015, 0.003, 0.005] { for &ck in &[1e6, 1e7, 1e8] { for &mass in &[0.022, 0.04] {
        cfgs.push((format!("kc {kc:.0e} a {al} core {:.1}mm k {ck:.0e} m {mass}", cd * 1e3), MalletType { k_c: kc * (1e-3f64).powf(2.3 - al), alpha: al, core_d: cd, core_k: ck, core_alpha: 1.5, mass, ..base }));
    } } } } }
    } else {
    // softer onset (higher α), wider contact, a stiff core for fff
    for &kc in &[3e6, 1e7, 3e7] { for &al in &[3.0, 4.0] { for &rc in &[0.024, 0.035, 0.045] { for &cd in &[0.002, 0.004] { for &ck in &[1e8, 1e9] {
        cfgs.push((format!("kc {kc:.0e} a {al} rc {:.0}mm core {:.0}mm k {ck:.0e}", rc * 1e3, cd * 1e3), MalletType { k_c: kc * (1e-3f64).powf(2.3 - al), alpha: al, r_contact: rc, core_d: cd, core_k: ck, core_alpha: 1.5, mass: 0.04, ..base }));
    } } } } }
    }
    let nt = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let res: Vec<(f64, String, String)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..nt).map(|t| { let cfgs = &cfgs; let p = &p; sc.spawn(move || {
            let mut d = Drum::new(p.clone(), SR); let mut out = vec![];
            for (k, (label, m)) in cfgs.iter().enumerate() { if k % nt != t { continue; } let (e, s) = score(&mut d, *m); out.push((e, label.clone(), s)); }
            out }) }).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let mut res = res; res.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    for (e, label, s) in res.iter().take(12) { println!("{label:<46}{s}  err {e:6.1}"); }
}
