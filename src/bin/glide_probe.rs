//! How far does the head swing? Peak displacement under the mallet, Berger strain ΔT/T (mean 50–150 ms) and the
//! implied (1,1) glide, for the five test dynamics and a few mallet masses / speeds. Compare the glide with the recordings
//! (analysis/dyn_targets.json, A# cls: p 2, mf 6, f 9, ff 18, fff 56 cent).
//!   cargo run --release --bin glide_probe
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;
const SR: f64 = 48000.0;
fn main() {
    if std::env::args().any(|a| a == "--felt") {
        let mut p = DrumParams::drum_26(); p.casc_k = 0.0;
        let mut d = Drum::new(p, SR);
        let m = MalletType { k_c: 1e7, ..MalletType::MEDIUM };
        for &(dn, v) in &TEST_VELOCITIES {
            d.silence(); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
            let sp = vel_to_speed(v as f64); d.set_strike_intent(sp);
            d.strike(Strike { mallet: m, velocity: sp, r: 0.75, theta: 0.18 });
            let mut fmax = 0f64; let mut n = 0;
            for _ in 0..(0.03 * SR) as usize { d.tick(); fmax = fmax.max(d.last_force); if d.last_force > 0.0 { n += 1; } }
            println!("{dn:4} {sp:4.2} m/s: peak force {fmax:6.1} N, contact {:4.2} ms, felt compression at most {:4.1} mm (F / k_c, λ ignored)", n as f64 / SR * 1e3, (fmax / m.k_c).powf(1.0 / m.alpha) * 1e3);
        }
        return;
    }
    if std::env::args().any(|a| a == "--impulse") {
        let mut p = DrumParams::drum_26(); p.casc_k = 0.0;
        let mut d = Drum::new(p, SR);
        for &mass in &[0.022, 0.04, 0.06, 0.1] { for &kc in &[1e7, 2e8] {
            let m = MalletType { k_c: kc, mass, ..MalletType::MEDIUM };
            d.silence(); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
            let sp = vel_to_speed(1.0); d.set_strike_intent(sp);
            d.strike(Strike { mallet: m, velocity: sp, r: 0.75, theta: 0.18 });
            let i11 = d.find_mode(1, 1);
            let (mut j, mut on, mut last, mut fmax, mut q11) = (0.0, None, 0usize, 0f64, 0f64);
            for t in 0..(0.06 * SR) as usize { d.tick(); let f = d.last_force; if f > 0.0 { j += f / SR; if on.is_none() { on = Some(t); } last = t; fmax = fmax.max(f); }
                if t > (0.03 * SR) as usize { q11 = q11.max((d.strain_share(i11) * d.strain()).sqrt()); } }
            let on = on.unwrap_or(0);
            println!("m {mass:5.3} k_c {kc:.0e}: contact {:5.2} ms (last force at {:5.2} ms), peak {fmax:6.0} N, impulse {j:6.3} N s = {:4.2} × m v, (1,1) strain amp {:6.4}", (last - on) as f64 / SR * 1e3, last as f64 / SR * 1e3, j / (mass * sp), q11);
        } }
        return;
    }
    if std::env::args().any(|a| a == "--time") {
        let mut p = DrumParams::drum_26(); p.casc_k = 0.0;
        let mut d = Drum::new(p, SR);
        let m = MalletType { k_c: 1e7, ..MalletType::MEDIUM };
        d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
        let sp = vel_to_speed(1.0); d.set_strike_intent(sp);
        d.strike(Strike { mallet: m, velocity: sp, r: 0.75, theta: 0.18 });
        let i11 = d.find_mode(1, 1); let i21 = d.find_mode(2, 1); let i31 = d.find_mode(3, 1); let i12 = d.find_mode(1, 2);
        let edges = [0.0, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.15, 0.3, 0.6, 1.0];
        let mut t = 0usize;
        for w in edges.windows(2) {
            let (mut s, mut a, mut b, mut c, mut e, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            while (t as f64) < w[1] * SR { d.tick(); t += 1; let st = d.strain(); s += st; a += st * d.strain_share(i11); b += st * d.strain_share(i21); c += st * d.strain_share(i31); e += st * d.strain_share(i12); n += 1.0; }
            println!("{:5.0}–{:5.0} ms  ΔT/T {:6.3} %   (1,1) {:6.3}  (2,1) {:6.3}  (3,1) {:6.3}  (1,2) {:6.3}  others {:6.3}", w[0] * 1e3, w[1] * 1e3, s / n * 100.0, a / n * 100.0, b / n * 100.0, c / n * 100.0, e / n * 100.0, (s - a - b - c - e) / n * 100.0);
        }
        return;
    }
    let mut p = DrumParams::drum_26(); p.casc_k = 0.0;
    let mut d = Drum::new(p, SR);
    for &(mass, kc, lambda) in &[(0.022, 1e7, 0.5), (0.022, 1e7, 0.1), (0.022, 1e7, 0.0)] {
        let m = MalletType { mass, k_c: kc, lambda, ..MalletType::MEDIUM };
        for &(dn, v) in &TEST_VELOCITIES {
            d.silence(); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
            let sp = vel_to_speed(v as f64); d.set_strike_intent(sp);
            d.strike(Strike { mallet: m, velocity: sp, r: 0.75, theta: 0.18 });
            let (mut wmax, mut smax, mut sacc, mut n, mut cmax) = (0f64, 0f64, 0.0, 0, 0f64);
            for t in 0..(0.2 * SR) as usize {
                d.tick();
                if t < (0.02 * SR) as usize { wmax = wmax.max(d.displacement(0.75, 0.18).abs()); }
                cmax = cmax.max(d.displacement(0.0, 0.0).abs());
                smax = smax.max(d.strain());
                if t > (0.05 * SR) as usize && t < (0.15 * SR) as usize { sacc += d.strain(); n += 1; }
            }
            let s = sacc / n as f64;
            println!("m {mass} k_c {kc:.0e} λ {lambda} {dn:4} speed {sp:4.2} m/s | under mallet {:5.2} mm, centre {:5.2} mm | ΔT/T max {:5.2} % mean {:5.3} % → glide ≈ {:5.1} cent",
                wmax * 1e3, cmax * 1e3, smax * 100.0, s * 100.0, 1200.0 * (1.0 + s).sqrt().log2());
        }
    }
}
