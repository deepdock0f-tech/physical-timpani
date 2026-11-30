//! Stability of the defaults with every mallet: single fff strike, then a 4 s fff roll (12/s), at three pitches.
//!   cargo run --release --bin stab_test
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let mut all_ok = true;
    for sr in [44100.0, 48000.0, 96000.0] {
    println!("== {sr} Hz");
    for m in MalletType::all() {
        for f11 in [104.0, 130.8, 196.0, 233.1] {
            let mut pp = DrumParams::drum_26();
            if let Ok(v) = std::env::var("PUMP") { pp.pump_k = v.parse().unwrap(); pp.pump_beta = 0.5; pp.pump_eta = 0.02; }
            if std::env::var("T3").is_ok() { pp.local_k3_ff = 1e8; pp.local_k3_v_lo = vel_to_speed(90.0 / 127.0); pp.local_k3_v_hi = vel_to_speed(1.0); pp.casc_p = 1.0; pp.casc_k = 15.0; pp.casc_v_lo = vel_to_speed(100.0 / 127.0); pp.casc_v_hi = vel_to_speed(1.0); pp.casc_lvl_cap = 0.2; }
            let mut d = Drum::new(pp, sr); d.out_gain = OUT_GAIN; d.set_pitch(f11, 0.0);
            let (mut ok, mut peak) = (true, 0f64);
            let s1 = (sr / 48000.0) as usize; let s1 = s1.max(1);
            for t in 0..(6.0 * sr) as usize {
                let t48 = t / s1; if t % s1 != 0 { let (a, b) = d.tick(); if !a.is_finite() || !b.is_finite() || a.abs() > 100.0 { ok = false; break; } peak = peak.max(a.abs()).max(b.abs()); continue; }
                let t = t48;
                if t == 4800 { d.set_strike_intent(vel_to_speed(1.0)); d.strike(Strike { mallet: m, velocity: vel_to_speed(1.0), r: 0.75, theta: 0.18 }); }
                if t > 48000 && t < 48000 * 5 && (t - 48000) % 4000 == 0 {
                    let k = (t - 48000) / 4000;
                    d.set_strike_intent(vel_to_speed(1.0)); d.strike(Strike { mallet: m, velocity: vel_to_speed(1.0), r: 0.72 + 0.03 * (k % 2) as f64, theta: if k % 2 == 0 { 0.18 } else { -0.18 } });
                }
                let (a, b) = d.tick();
                if !a.is_finite() || !b.is_finite() || a.abs() > 100.0 { ok = false; break; }
                peak = peak.max(a.abs()).max(b.abs());
            }
            all_ok &= ok;
            println!("{:>7} f11 {f11:6.1} Hz: {}  peak {:+.1} dBFS", m.name, if ok { "stable" } else { "UNSTABLE" }, 20.0 * peak.max(1e-12).log10());
        }
    }
    }
    println!("{}", if all_ok { "all stable" } else { "SOME UNSTABLE" });
}
