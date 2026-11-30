//! fff "迫力": the (1,1) share of the energy (40 Hz–10 kHz) in 0.1–0.6 s, per dynamic, with mechanisms switched off.
//!   cargo run --release --bin body_test
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;
const SR: f64 = 48000.0;
fn render(p: &DrumParams, vel: f32) -> Vec<f64> {
    let mut d = Drum::new(p.clone(), SR); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
    for _ in 0..2400 { d.tick(); }
    d.set_strike_intent(vel_to_speed(vel as f64));
    d.strike(Strike { mallet: MalletType::MEDIUM, velocity: vel_to_speed(vel as f64), r: 0.75, theta: 0.18 });
    let x: Vec<f64> = (0..(2.0 * SR) as usize).map(|_| { let (a, b) = d.tick(); 0.5 * (a + b) }).collect();
    if std::env::var("LVL").is_ok() { eprintln!("  vel {vel:.2}: max raw strike-component level {:.3e}", d.casc_lvl_max); }
    x
}
fn share(x: &[f64]) -> f64 {
    // Goertzel-free: DFT power in ±3 % around f11 vs 40 Hz–10 kHz, 0.1–0.6 s, Hann
    let (a, b) = ((0.1 * SR) as usize, (0.6 * SR) as usize); let seg = &x[a..b]; let n = seg.len();
    let nf = 1 << 15; let df = SR / nf as f64;
    let mut re = vec![0.0; nf]; let mut im = vec![0.0; nf];
    for k in 0..n.min(nf) { re[k] = seg[k] * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / n as f64).cos()); }
    let mut j = 0;
    for i in 1..nf { let mut bb = nf >> 1; while j & bb != 0 { j ^= bb; bb >>= 1; } j |= bb; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= nf { let ang = -2.0 * std::f64::consts::PI / size as f64;
        for st in (0..nf).step_by(size) { for k in 0..size / 2 { let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin()); let (u, v) = (st + k, st + k + size / 2);
            let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr); re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti; } } size <<= 1; }
    let e = |lo: f64, hi: f64| (((lo / df) as usize)..((hi / df) as usize)).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f64>();
    10.0 * (e(TEST_F11 * 0.97, TEST_F11 * 1.03) / e(40.0, 10000.0)).log10()
}
fn main() {
    let d = DrumParams::drum_26();
    let mut nok3 = d.clone(); nok3.local_k3 = 0.0;
    let mut nocasc = d.clone(); nocasc.casc_k = 0.0;
    let mut nohf = d.clone(); nohf.hf_j_max = 0.0;
    let mut nonl = d.clone(); nonl.nonlinear = false;
    let k = |x: f64| { let mut p = d.clone(); p.local_k3 = x; p };
    let (k3a, k1a, k0) = (k(3e8), k(1e8), k(0.0));
    let mut kv = d.clone(); kv.local_k3_ff = 1e8; kv.local_k3_v_lo = vel_to_speed(102.0 / 127.0); kv.local_k3_v_hi = vel_to_speed(120.0 / 127.0);
    let mut none = d.clone(); none.local_k3 = 0.0; none.casc_k = 0.0; none.hf_j_max = 0.0;
    println!("(1,1) share 0.1–0.6 s, dB  (recording cls: about −3 at every dynamic)");
    for (name, p) in [("default", &d), ("no local stiffening", &nok3), ("no strike component", &nocasc), ("no high-mode ext.", &nohf), ("no Berger", &nonl), ("none of the three", &none), ("K3 3e8", &k3a), ("K3 1e8", &k1a), ("K3 0 (+ cap)", &k0), ("K3 by dynamic 1e9→1e8", &kv)] {
        let v: Vec<String> = TEST_VELOCITIES.iter().map(|(dn, v)| format!("{dn} {:.1}", share(&render(p, *v)))).collect();
        println!("  {name:22} {}", v.join("  "));
    }
}
