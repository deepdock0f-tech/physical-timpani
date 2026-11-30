//! Natural level of a single strike vs velocity (Medium, 26", default pitch): peak and 0–0.5 s RMS, dB re velocity 76.
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let sr = 48000.0;
    let mut d = Drum::new(DrumParams::drum_26(), sr);
    let mut res = vec![];
    for v in [1u8, 8, 16, 25, 32, 40, 48, 57, 64, 70, 76, 80, 90, 100, 110, 115, 120, 127] {
        d.silence(); d.out_gain = OUT_GAIN; d.set_pitch(110.0, 0.0);
        let sp = vel_to_speed(v as f64 / 127.0); d.set_strike_intent(sp);
        d.strike(Strike { mallet: MalletType::MEDIUM, velocity: sp, r: 0.75, theta: 0.18 });
        let (mut pk, mut e) = (0f64, 0.0);
        for _ in 0..(0.5 * sr) as usize { let (a, b) = d.tick(); let m = 0.5 * (a + b); pk = pk.max(m.abs()); e += m * m; }
        res.push((v, sp, 20.0 * pk.log10(), 10.0 * (e / (0.5 * sr)).log10()));
    }
    let r76 = res.iter().find(|x| x.0 == 76).unwrap().clone();
    for (v, sp, p, r) in res { println!("vel {v:3} speed {sp:5.2} m/s  peak {:+6.1} dB  RMS {:+6.1} dB  (20 log speed {:+6.1})", p - r76.2, r - r76.3, 20.0 * (sp / r76.1).log10()); }
}
