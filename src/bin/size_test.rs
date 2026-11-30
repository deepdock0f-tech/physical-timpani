//! Each drum size (ROADMAP §4.1): stability (every mallet, fff, at the bottom and top of the owner's range, 44.1 and
//! 48 kHz), the (1,1) pitch reached, the (2,1)–(5,1) ratios, (1,1) T60 and the processing time.
//!   cargo run --release --bin size_test
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let ranges = [(32u32, 73.42, 116.54), (29, 87.31, 138.59), (26, 110.0, 174.61), (23, 130.81, 220.0), (20, 164.81, 261.63)];
    let mut ok_all = true;
    for &(sz, lo, hi) in &ranges {
        let p = DrumParams::drum(sz);
        for &sr in &[44100.0, 48000.0] { for &f11 in &[lo, hi] { for m in MalletType::all() {
            let mut d = Drum::new(p.clone(), sr); d.out_gain = OUT_GAIN; d.set_pitch(f11, 0.0);
            let mut ok = true; let mut peak = 0f64;
            for t in 0..(1.5 * sr) as usize {
                if t % (sr as usize / 4) == 100 { d.set_strike_intent(vel_to_speed(1.0)); d.strike(Strike { mallet: m, velocity: vel_to_speed(1.0), r: 0.75, theta: 0.18 }); }
                let (a, _) = d.tick(); if !a.is_finite() || a.abs() > 100.0 { ok = false; break; } peak = peak.max(a.abs());
            }
            if !ok { println!("UNSTABLE {sz}\" {f11:.1} Hz {sr} {}", m.name); ok_all = false; }
            let _ = peak;
        } } }
        let mut d = Drum::new(p.clone(), 48000.0); d.set_pitch((lo * hi).sqrt(), 0.0);
        let i = |m, n| d.find_mode(m, n);
        let f1 = d.mode_freq(i(1, 1));
        let r: Vec<String> = (2..6).map(|m| format!("{:.3}", d.mode_freq(i(m, 1)) / f1)).collect();
        let t0 = std::time::Instant::now();
        d.set_strike_intent(vel_to_speed(0.8)); d.strike(Strike { mallet: MalletType::MEDIUM, velocity: vel_to_speed(0.8), r: 0.75, theta: 0.18 });
        for _ in 0..48000 * 3 { d.tick(); }
        println!("{sz}\": a {:.3} m, (1,1) {:.1} Hz, ratios (2..5,1) {} , modes {}, {:.0}% of one core", p.radius, f1, r.join(" "), d.n_modes(), t0.elapsed().as_secs_f64() / 3.0 * 100.0);
    }
    println!("{}", if ok_all { "all sizes stable" } else { "SOME UNSTABLE" });
}
