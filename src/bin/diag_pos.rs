//! Diagnosis only (no default changes): what the strike position does to each mode.
//!   cargo run --release --bin diag_pos
//! 1) Excitation weight w_i = φ_i(r, θ) · H(k_i r_c) of the main modes at several strike radii (Medium).
//! 2) Render one Medium mf strike at CC20 = 0 / 32 / 64 (position 0 / 0.25 / 0.5) through Instrument
//!    (same path as the plugin) and print band levels and mode peak levels, all in dB re the CC20 = 64 strike.
//! 3) Same at CC20 = 0 with gamma_m0 = 0 (diagnostic variant, NOT a proposed default) to see how much of the
//!    missing low end is the fast decay of the axisymmetric modes.
use timpani_core::instrument::*;
use timpani_core::targets::TEST_F11;
use timpani_core::*;

const SR: f64 = 48000.0;

fn render(p: DrumParams, pos: f64, vel: f32) -> Vec<f64> {
    let mut d = Drum::new(p, SR); d.out_gain = OUT_GAIN;
    let mut inst = Instrument::new(d);
    let mut s = Settings::default();
    s.pedal_note = 69.0 + 12.0 * (TEST_F11 / 440.0).log2(); s.humanize = 0.0; s.mallet = MalletSel::Medium; s.position = pos;
    let n = (3.0 * SR) as usize; let blk = 256;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let t_on = (0.5 * SR) as usize;
    let mut i = 0;
    while i < n {
        let len = blk.min(n - i);
        if t_on >= i && t_on < i + len { inst.push_event(Event::NoteOn { t: (t_on - i) as u32, key: 60, vel }); }
        if t_on + 4800 >= i && t_on + 4800 < i + len { inst.push_event(Event::NoteOff { t: (t_on + 4800 - i) as u32, key: 60 }); }
        inst.process(&s, &mut l[i..i + len], &mut r[i..i + len]);
        i += len;
    }
    l[t_on..].iter().zip(&r[t_on..]).map(|(a, b)| 0.5 * (*a as f64 + *b as f64)).collect()
}

/// Hann-windowed power spectrum of x[a..b], zero-padded to 2^17. Returns (power per bin, bin width).
fn spectrum(x: &[f64], a: f64, b: f64) -> (Vec<f64>, f64) {
    let (ia, ib) = ((a * SR) as usize, ((b * SR) as usize).min(x.len()));
    let n = 1 << 17;
    let len = ib - ia;
    let mut re = vec![0.0; n]; let mut im = vec![0.0; n];
    for k in 0..len { let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / len as f64).cos(); re[k] = x[ia + k] * w; }
    // radix-2 FFT
    let mut j = 0;
    for i in 1..n { let mut bit = n >> 1; while j & bit != 0 { j ^= bit; bit >>= 1; } j |= bit; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= n {
        let ang = -2.0 * std::f64::consts::PI / size as f64;
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin());
                let (u, v) = (start + k, start + k + size / 2);
                let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr);
                re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti;
            }
        }
        size <<= 1;
    }
    ((0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect(), SR / n as f64)
}

fn band_db(ps: &[f64], df: f64, lo: f64, hi: f64) -> f64 {
    let s: f64 = ps[(lo / df) as usize..((hi / df) as usize).min(ps.len())].iter().sum();
    10.0 * s.max(1e-30).log10()
}
fn peak_db(ps: &[f64], df: f64, f: f64) -> f64 {
    let (a, b) = (((f * 0.985) / df) as usize, ((f * 1.015) / df) as usize);
    10.0 * ps[a..=b].iter().cloned().fold(0.0, f64::max).max(1e-30).log10()
}

fn main() {
    let p = DrumParams::drum_26();
    let mut d = Drum::new(p.clone(), SR);
    d.set_pitch(TEST_F11, 0.0);
    for _ in 0..64 { d.tick(); }
    let modes = [(0u32, 1u32), (1, 1), (2, 1), (0, 2), (3, 1), (1, 2), (4, 1), (2, 2), (0, 3), (5, 1)];
    let rc = MalletType::MEDIUM.r_contact;

    println!("== 1) excitation weight |w| = |φ(r,0)·H(k r_c)| (Medium r_c {rc} m), dB re (1,1) at r/a 0.75");
    let idx: Vec<usize> = modes.iter().map(|&(m, n)| d.find_mode(m, n)).collect();
    let w = |i: usize, r: f64| (d.phi(i, r, 0.0) * hertz_filter(d.k[i] * rc)).abs();
    let ref11 = w(idx[1], 0.75);
    print!("{:>7} {:>8}", "(m,n)", "f Hz*");
    let radii = [0.05, 0.20, 0.30, 0.40, 0.75, 0.95];
    for r in radii { print!(" {:>8}", format!("r/a {r}")); }
    println!();
    for (k, &(m, n)) in modes.iter().enumerate() {
        print!("{:>7} {:>8.1}", format!("({m},{n})"), d.mode_freq(idx[k]));
        for r in radii { print!(" {:>8.1}", 20.0 * (w(idx[k], r) / ref11).max(1e-9).log10()); }
        println!();
    }
    println!("  * f without the kettle air spring (m = 0 modes sound higher)");
    for pos in [0.0, 0.25, 0.5] { println!("  CC20 {:>3} -> position {pos:.2} -> r/a {:.3}", (pos * 127.0f64).round(), position_to_r(pos)); }

    let vel = 0.6;
    let refx = render(p.clone(), 0.5, vel);
    let mut p0 = p.clone(); p0.gamma_m0 = 0.0;
    let cases: Vec<(&str, Vec<f64>)> = vec![
        ("CC20 64 (r/a 0.75)", refx.clone()),
        ("CC20 32 (r/a 0.53)", render(p.clone(), 0.25, vel)),
        ("CC20 0  (r/a 0.30)", render(p.clone(), 0.0, vel)),
        ("CC20 0, gamma_m0=0 [diag]", render(p0, 0.0, vel)),
    ];
    let bands = [(20.0, 100.0), (100.0, 200.0), (200.0, 400.0), (400.0, 1000.0), (1000.0, 4000.0)];
    for (wa, wb, title) in [(0.0, 0.05, "attack 0–50 ms"), (0.05, 0.5, "50–500 ms"), (0.5, 2.0, "0.5–2 s")] {
        let (pr, df) = spectrum(&refx, wa, wb);
        println!("\n== 2) band level, {title}, dB re CC20 64 in the same window (Medium, velocity 76)");
        print!("{:<28}", "");
        for (lo, hi) in bands { print!(" {:>10}", format!("{lo:.0}-{hi:.0}")); }
        println!(" {:>8}", "total");
        for (name, x) in &cases {
            let (ps, _) = spectrum(x, wa, wb);
            print!("{name:<28}");
            for (lo, hi) in bands { print!(" {:>10.1}", band_db(&ps, df, lo, hi) - band_db(&pr, df, lo, hi)); }
            println!(" {:>8.1}", band_db(&ps, df, 20.0, 4000.0) - band_db(&pr, df, 20.0, 4000.0));
        }
    }
    // spectral peaks 0.05–0.5 s: strongest peaks of each case, absolute dB (same scale for all)
    println!("\n== 3) strongest 8 spectral peaks, 50–500 ms (Hz : dB, common scale)");
    for (name, x) in &cases {
        let (ps, df) = spectrum(x, 0.05, 0.5);
        let mut pk: Vec<(f64, f64)> = (2..ps.len() - 2).filter(|&k| ps[k] > ps[k - 1] && ps[k] >= ps[k + 1] && k as f64 * df > 40.0 && (k as f64 * df) < 2000.0)
            .map(|k| (k as f64 * df, 10.0 * ps[k].max(1e-30).log10())).collect();
        pk.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let mut chosen: Vec<(f64, f64)> = vec![];
        for c in pk { if chosen.iter().all(|q| (q.0 - c.0).abs() > 8.0) { chosen.push(c); } if chosen.len() == 8 { break; } }
        chosen.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        print!("{name:<28}");
        for (f, db) in chosen { print!(" {f:.0}:{db:.0}"); }
        println!();
    }
    let _ = peak_db;
}
