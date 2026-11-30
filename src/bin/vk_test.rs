//! EXPERIMENTAL: the reduced von Kármán coupling (src/vk.rs) in the real engine. No default changes.
//!   cargo run --release --bin vk_test [-- x_max ...]     (default: 0 10 20)
//! For each x_max (0 = off = today's engine): build time, number of stress functions and coupling entries,
//! processing time, and the attack high-frequency windows (same definitions as diag_attack / proto_nl) for one
//! Medium strike at mf (1.33 m/s) and fff (9 m/s, the A/B curve R), pitch TEST_F11, r/a 0.75.
//! Writes out/proto/engine_vk<x>_<dyn>.wav (common gain over all files).
use timpani_core::instrument::OUT_GAIN;
use timpani_core::targets::TEST_F11;
use timpani_core::*;

const SR: f64 = 48000.0;
const WINDOWS: [(f64, f64); 5] = [(0.0, 5.0), (5.0, 15.0), (15.0, 40.0), (40.0, 80.0), (80.0, 150.0)];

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
fn analyse(x: &[f64]) -> Vec<(f64, f64)> {
    let peak = x.iter().fold(0f64, |a, &b| a.max(b.abs()));
    let on = x.iter().position(|v| v.abs() > 0.1 * peak).unwrap_or(0).saturating_sub((0.002 * SR) as usize);
    let tot: f64 = x[on..on + (0.1 * SR) as usize].iter().map(|v| v * v).sum();
    let n = 1 << 14; let df = SR / n as f64;
    WINDOWS.iter().map(|&(a, b)| {
        let seg = &x[on + (a * 1e-3 * SR) as usize..on + (b * 1e-3 * SR) as usize];
        let ps = power(seg, n);
        let e: f64 = ps.iter().sum(); let scale = seg.iter().map(|v| v * v).sum::<f64>() / e.max(1e-300);
        let band = |lo: f64| ps[(lo / df) as usize..].iter().sum::<f64>() * scale;
        (10.0 * (band(1000.0) / tot).max(1e-30).log10(), 10.0 * (band(3000.0) / tot).max(1e-30).log10())
    }).collect()
}

fn main() {
    let xs: Vec<f64> = { let a: Vec<f64> = std::env::args().skip(1).filter_map(|v| v.parse().ok()).collect(); if a.is_empty() { vec![0.0, 10.0, 20.0] } else { a } };
    std::fs::create_dir_all("out/proto").unwrap();
    let mut wavs = vec![];
    for &xm in &xs {
        let mut p = DrumParams::drum_26();
        let ritz = std::env::var("RITZ").is_ok();
        if ritz { p.ritz_x_max = xm; } else { p.vk_x_max = xm; }
        if let Ok(t) = std::env::var("VK_TOL") { p.vk_tol = t.parse().unwrap(); }
        if let Ok(t) = std::env::var("VK_DECIM") { p.vk_decim = t.parse().unwrap(); }
        if let Ok(t) = std::env::var("JCUT") { p.ritz_j_cut = t.parse().unwrap(); }
        if let Ok(t) = std::env::var("TOPK") { p.vk_topk = t.parse().unwrap(); }
        if let Ok(t) = std::env::var("GAIN") { p.vk_gain = t.parse().unwrap(); }
        if let Ok(t) = std::env::var("JMAX") { p.j_max = t.parse().unwrap(); }
        if let Ok(t) = std::env::var("RADM") { p.rad_m = t.parse().unwrap(); p.pick_m0 = 1.0; }
        let t = std::time::Instant::now();
        let d0 = Drum::new(p.clone(), SR);
        let build = t.elapsed().as_secs_f64();
        let (ns, nnz) = if ritz { d0.ritz.as_ref().map(|v| (v.n_fields, v.nnz())).unwrap_or((0, 0)) } else { d0.vk.as_ref().map(|v| (v.n_stress, v.nnz())).unwrap_or((0, 0)) };
        println!("x_max {xm}: build {build:.1} s, stress functions {ns}, coupling entries {nnz}");
        if std::env::var("STAB").is_ok() {
            // stability: Hard at 9 m/s, then a 4 s fff roll (12 strikes/s, alternating r/θ)
            let mut d = Drum::new(p.clone(), SR); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
            let mut peak = 0f64; let mut ok = true;
            for t in 0..(6.0 * SR) as usize {
                if t == 4800 { d.strike(Strike { mallet: MalletType::HARD, velocity: 9.0, r: 0.75, theta: 0.18 }); }
                if t > 48000 && t < 48000 * 5 && (t - 48000) % 4000 == 0 {
                    let k = (t - 48000) / 4000; d.strike(Strike { mallet: MalletType::HARD, velocity: 9.0, r: 0.72 + 0.03 * (k % 2) as f64, theta: if k % 2 == 0 { 0.18 } else { -0.18 } });
                }
                let (a, b) = d.tick(); if !a.is_finite() || !b.is_finite() { ok = false; break; } peak = peak.max(a.abs()).max(b.abs());
            }
            println!("  stability Hard 9 m/s + 4 s roll: {}  peak {:.1} dBFS", if ok { "stable" } else { "UNSTABLE" }, 20.0 * peak.max(1e-12).log10());
            continue;
        }
        if std::env::var("BENCH").is_ok() {
            let mut d1 = Drum::new(p.clone(), SR);
            let q: Vec<f64> = (0..d1.n_modes()).map(|i| ((i * 7919) % 1000) as f64 * 1e-9).collect();
            let t = std::time::Instant::now();
            if let Some(v) = d1.vk.as_mut() { for _ in 0..48000 { v.update(&q); } }
            println!("  update() alone: {:.1}% of one core", t.elapsed().as_secs_f64() * 100.0);
            let t = std::time::Instant::now();
            for _ in 0..48000 { d1.tick(); }
            println!("  tick() total (silent): {:.1}% of one core", t.elapsed().as_secs_f64() * 100.0);
            continue;
        }
        for (dn, speed) in [("mf", 1.33), ("fff", 9.0)] {
            let mut d = Drum::new(p.clone(), SR); d.out_gain = OUT_GAIN;
            d.set_pitch(TEST_F11, 0.0);
            for _ in 0..4800 { d.tick(); }
            d.strike(Strike { mallet: MalletType::MEDIUM, velocity: speed, r: 0.75, theta: 0.18 });
            let n = (1.5 * SR) as usize;
            let t = std::time::Instant::now();
            let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
            for _ in 0..n { let (a, b) = d.tick(); l.push(a); r.push(b); }
            let el = t.elapsed().as_secs_f64();
            let mono: Vec<f64> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
            let finite = mono.iter().all(|v| v.is_finite());
            print!("  {dn:>4} {speed:4.2} m/s  {:5.1}% of one core{}  >1k/>3k dB:", el / 1.5 * 100.0, if finite { "" } else { "  UNSTABLE" });
            if finite { for (k, (a1, a3)) in analyse(&mono).iter().enumerate() { print!("  {:.0}-{:.0}ms {a1:.1}/{a3:.1}", WINDOWS[k].0, WINDOWS[k].1); } }
            println!();
            if finite { wavs.push((format!("engine_{}{xm}_{dn}", if ritz { "ritz" } else { "vk" }), l, r)); }
        }
    }
    let peak = wavs.iter().flat_map(|w| w.1.iter().chain(w.2.iter())).fold(0f64, |a, &b| a.max(b.abs()));
    for (name, l, r) in &wavs { wav::write_stereo(&format!("out/proto/{name}.wav"), l, r, SR as u32, Some(0.89 / peak)).unwrap(); }
}
