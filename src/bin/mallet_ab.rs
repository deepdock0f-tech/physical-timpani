//! A/B for the Hard click and the Wood stick (2026-11-25): p / mf / f / ff / fff strikes 2.5 s apart at TEST_F11, r/a 0.75.
//!   cargo run --release --bin mallet_ab     -> out/ab/H*.wav, out/ab/D*.wav (common gain per group)
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;

fn render(p: &DrumParams, m: MalletType) -> (Vec<f64>, Vec<f64>) {
    let sr = 48000.0;
    let mut d = Drum::new(p.clone(), sr); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
    let n = (13.0 * sr) as usize;
    let hits: Vec<usize> = (0..5).map(|k| (0.2 * sr) as usize + (k as f64 * 2.5 * sr) as usize).collect();
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for t in 0..n {
        if let Some(k) = hits.iter().position(|&h| h == t) {
            let v = TEST_VELOCITIES[k].1 as f64; d.set_strike_intent(vel_to_speed(v));
            d.strike(Strike { mallet: m, velocity: vel_to_speed(v), r: 0.75, theta: 0.18 });
        }
        let (a, b) = d.tick(); l.push(a); r.push(b);
    }
    (l, r)
}

fn write(group: Vec<(String, Vec<f64>, Vec<f64>)>) {
    let peak = group.iter().flat_map(|g| g.1.iter().chain(g.2.iter())).fold(0f64, |a, &b| a.max(b.abs()));
    let g = 10f64.powf(-1.0 / 20.0) / peak;
    for (name, l, r) in group { wav::write_stereo(&format!("out/ab/{name}.wav"), &l, &r, 48000, Some(g)).unwrap(); println!("out/ab/{name}.wav"); }
}

fn main() {
    std::fs::create_dir_all("out/ab").unwrap();
    for f in std::fs::read_dir("out/ab").unwrap().flatten() { let _ = std::fs::remove_file(f.path()); }
    let dflt = DrumParams::drum_26();
    // Hard: contact radius 10 mm (now, class D) vs 14 / 18 mm
    let h = |rc: f64| { let (l, r) = render(&dflt, MalletType { r_contact: rc, ..MalletType::HARD }); (l, r) };
    // 2026-11-25 (2): after "WoodはD3がいい。HardはH3でもまだプチっていう。" the high-mode extension is no longer struck by
    // narrow contacts (hf_min_rc 20 mm). H4 = Hard 10 mm, H5 = Hard 18 mm, both without it; H6 = Hard 10 mm as before (with it).
    let (a, b) = h(0.010); let (c, d) = h(0.018);
    let mut old = DrumParams::drum_26(); old.hf_min_rc = 0.0;
    let (e, f) = render(&old, MalletType::HARD);
    write(vec![("H4".into(), a, b), ("H5".into(), c, d), ("H6".into(), e, f)]);
    if std::env::args().any(|a| a == "--hard-only") { return; }
    // Wood: now / + strike component at every dynamic (gate velocity 20 → 60) / without the high-mode extension
    let mut wz = DrumParams::drum_26(); wz.casc_wood_v_lo = vel_to_speed(20.0 / 127.0); wz.casc_wood_v_hi = vel_to_speed(60.0 / 127.0);
    let mut wn = DrumParams::drum_26(); wn.hf_j_max = 0.0;
    let (a, b) = render(&dflt, MalletType::WOOD); let (c, d) = render(&wz, MalletType::WOOD); let (e, f) = render(&wn, MalletType::WOOD);
    write(vec![("D1".into(), a, b), ("D2".into(), c, d), ("D3".into(), e, f)]);
}
