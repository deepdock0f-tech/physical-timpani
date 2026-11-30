//! Diagnosis only (no default changes): how the Medium felt law changes the velocity dependence of the timbre.
//!   cargo run --release --bin sweep_mallet
//! Strikes the drum directly (r/a 0.75, θ 0.18, pitch TEST_F11) with a Medium mallet whose contact stiffness
//! k_c and exponent α are varied, at the standard test velocities (p..fff), and prints contact time, peak force
//! and the attack metrics of `measure` (the same code as the targets).
use timpani_core::instrument::*;
use timpani_core::measure::*;
use timpani_core::targets::*;
use timpani_core::*;

const SR: f64 = 48000.0;

fn run(m: MalletType, vel: f32) -> (f64, f64, Metrics) { run_p(DrumParams::drum_26(), m, vel) }
fn run_p(mut p: DrumParams, m: MalletType, vel: f32) -> (f64, f64, Metrics) {
    if let Ok(k) = std::env::var("K3") { p.local_k3 = k.parse().unwrap(); }
    let mut d = Drum::new(p, SR); d.out_gain = OUT_GAIN; d.log_contacts = true;
    d.set_pitch(TEST_F11, 0.0);
    for _ in 0..4800 { d.tick(); }
    d.strike(Strike { mallet: m, velocity: vel_to_speed(vel as f64), r: 0.75, theta: 0.18 });
    let n = (3.0 * SR) as usize;
    let mut x = Vec::with_capacity(n);
    for _ in 0..n { let (l, r) = d.tick(); x.push(0.5 * (l + r)); }
    let (c, f) = d.contact_log.first().copied().unwrap_or((0, 0.0));
    (c as f64 / SR * 1000.0, f, measure(&x, SR, Some(TEST_F11)))
}

fn tgt(metric: &str, dynamic: &str) -> f64 {
    TARGETS.iter().find(|t| t.metric == metric && t.dynamic == dynamic).map(|t| 0.5 * (t.lo + t.hi)).unwrap_or(f64::NAN)
}

fn main() {
    println!("targets (range centre): attack >1k dB / centroid Hz");
    for (dn, _) in TEST_VELOCITIES { print!("  {dn}: {:.0} / {:.0}", tgt("attack >1k dB", dn), tgt("attack centroid Hz", dn)); }
    println!();
    let base = MalletType::MEDIUM;
    if std::env::args().any(|a| a == "--k3") {
        // local stiffening under the mallet: contact time and first output peak vs speed (R curve speeds p, mf, f, fff)
        println!("{:<8} {:>6} {:>9} {:>8} {:>11} {:>11} {:>8} {:>8}", "K3", "m/s", "contact", "peak N", "1st peak ms", "width50 ms", ">1k dB", "glide c");
        for k3 in [0.0, 1e8, 1e9, 1e10, 1e11] {
            for v in [0.45, 1.33, 3.9, 9.0] {
                let mut p = DrumParams::drum_26(); p.local_k3 = k3;
                let mut d = Drum::new(p, SR); d.out_gain = OUT_GAIN; d.log_contacts = true;
                d.set_pitch(TEST_F11, 0.0);
                for _ in 0..4800 { d.tick(); }
                d.strike(Strike { mallet: base, velocity: v, r: 0.75, theta: 0.18 });
                let x: Vec<f64> = (0..(3.0 * SR) as usize).map(|_| { let (l, r) = d.tick(); 0.5 * (l + r) }).collect();
                if !x.iter().all(|v| v.is_finite()) { println!("{k3:<8.0e} {v:>6.2} UNSTABLE"); continue; }
                let (c, f) = d.contact_log.first().copied().unwrap_or((0, 0.0));
                let pk = x.iter().fold(0f64, |a, &b| a.max(b.abs()));
                let on = x.iter().position(|v| v.abs() > 0.1 * pk).unwrap_or(0).saturating_sub(1);
                let seg = &x[on..on + (0.012 * SR) as usize];
                let i = (0..seg.len()).max_by(|&a, &b| seg[a].abs().partial_cmp(&seg[b].abs()).unwrap()).unwrap();
                let (sg, a) = (seg[i].signum(), seg[i].abs());
                let (mut l, mut r) = (i, i);
                while l > 0 && sg * seg[l] > 0.5 * a { l -= 1; }
                while r < seg.len() - 1 && sg * seg[r] > 0.5 * a { r += 1; }
                let me = measure(&x, SR, Some(TEST_F11));
                println!("{k3:<8.0e} {v:>6.2} {:>7.2}ms {f:>8.1} {:>11.2} {:>11.2} {:>8.1} {:>8.1}", c as f64 / SR * 1e3, i as f64 / SR * 1e3, (r - l) as f64 / SR * 1e3, me.attack_hf1k, me.glide_cents);
            }
        }
        return;
    }
    if std::env::args().any(|a| a == "--speed") {
        // what a faster mallet does (current Medium): level, glide, brightness, contact
        println!("{:<10} {:>8} {:>8} {:>9} {:>9} {:>9}", "speed m/s", "contact", "peak N", "RMS dB", ">1k dB", "glide c");
        for v in [0.92, 4.5, 6.4, 9.0, 13.0] {
            let mut d = Drum::new(DrumParams::drum_26(), SR); d.out_gain = OUT_GAIN; d.log_contacts = true;
            d.set_pitch(TEST_F11, 0.0);
            for _ in 0..4800 { d.tick(); }
            d.strike(Strike { mallet: base, velocity: v, r: 0.75, theta: 0.18 });
            let x: Vec<f64> = (0..(3.0 * SR) as usize).map(|_| { let (l, r) = d.tick(); 0.5 * (l + r) }).collect();
            let rms = 10.0 * (x[..(0.5 * SR) as usize].iter().map(|a| a * a).sum::<f64>() / (0.5 * SR)).log10();
            let (c, f) = d.contact_log.first().copied().unwrap_or((0, 0.0));
            let me = measure(&x, SR, Some(TEST_F11));
            println!("{v:<10} {:>6.2}ms {f:>8.1} {rms:>9.1} {:>9.1} {:>9.1}", c as f64 / SR * 1000.0, me.attack_hf1k, me.glide_cents);
        }
        return;
    }
    if std::env::args().any(|a| a == "--ceiling") {
        // what limits the brightness at fff: contact radius r_c (spatial filter) and the mode cut-off j_max
        println!("{:<26} {:>8} {:>9} {:>9}", "fff, current felt", "contact", ">1k dB", ">3k dB");
        for (label, rc, jmax) in [("r_c 24 mm, j<90 (now)", 0.024, 90.0), ("r_c 12 mm, j<90", 0.012, 90.0), ("r_c 6 mm, j<90", 0.006, 90.0),
                                  ("r_c 24 mm, j<150", 0.024, 150.0), ("r_c 6 mm, j<150", 0.006, 150.0)] {
            let mut p = DrumParams::drum_26(); p.j_max = jmax;
            let (c, _, me) = run_p(p, MalletType { r_contact: rc, ..base }, 1.0);
            println!("{label:<26} {c:>6.2}ms {:>9.1} {:>9.1}", me.attack_hf1k, me.attack_hf3k);
        }
        return;
    }
    // (label, k_c, alpha)
    let mut cases: Vec<(String, f64, f64)> = vec![("current".into(), base.k_c, base.alpha)];
    for alpha in [2.3, 3.0, 3.5] {
        for kc_scale_log in [-3.0, -2.0, -1.0, 0.0] {
            // keep the force at δ = 1 mm comparable across α: k_c' = k_c(α=2.3) · s · (1e-3)^(2.3 − α)
            let kc = base.k_c * 10f64.powf(kc_scale_log) * (1e-3f64).powf(2.3 - alpha);
            cases.push((format!("a{alpha} k{kc:.1e}"), kc, alpha));
        }
    }
    println!("{:<18} {:>4} {:>8} {:>7} {:>9} {:>9}", "case", "dyn", "contact", "peak N", ">1k dB", "centroid");
    for (label, kc, alpha) in cases {
        let m = MalletType { k_c: kc, alpha, ..base };
        for (dn, v) in TEST_VELOCITIES {
            let (c, f, me) = run(m, v);
            println!("{label:<18} {dn:>4} {c:>6.2}ms {f:>7.1} {:>9.1} {:>9.0}", me.attack_hf1k, me.attack_centroid);
        }
    }
}
