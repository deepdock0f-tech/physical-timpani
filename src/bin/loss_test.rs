//! ROADMAP §2.1: the radiation-table loss model vs today's loss formula, measured like `measure` (no default changes).
//!   cargo run --release --bin loss_test
//! Renders the standard test (Instrument, Medium, TEST_F11, TEST_VELOCITIES) for each loss configuration and prints
//! T60 of (1,1)..(4,1), the partial levels, env and attack metrics against the targets, and the number outside.
use timpani_core::instrument::*;
use timpani_core::measure::*;
use timpani_core::targets::*;
use timpani_core::*;

pub fn configs() -> Vec<(&'static str, DrumParams)> {
    let mut base = DrumParams::drum_26(); base.rad_loss = false; // the old formula, for comparison
    let mut rad = DrumParams::drum_26(); rad.rad_loss = true; rad.s_rad = 1.0; rad.gamma_int = 0.74; rad.gamma_int_f2 = 0.0; rad.rad_keep_m0 = false;
    let mut rad_m0 = rad.clone(); rad_m0.rad_keep_m0 = true;
    let mut rad_f2 = rad.clone(); rad_f2.gamma_int_f2 = 1.4;
    let mut rad_f14 = rad.clone(); rad_f14.gamma_int_f2 = 14.0;
    let mut rad_f14_m0 = rad_f14.clone(); rad_f14_m0.rad_keep_m0 = true;
    let mut rad4 = rad.clone(); rad4.gamma_int_f2 = 4.0;
    let mut rad8 = rad.clone(); rad8.gamma_int_f2 = 8.0;
    let all = vec![("now (γ = 1.2 + 14 (f/1k)² + [m=0] 40)", base), ("table, γ_int 0.74", rad), ("table + gamma_m0 40", rad_m0), ("table + 1.4 (f/1k)²", rad_f2),
        ("table + 14 (f/1k)²", rad_f14), ("table + 14 (f/1k)² + gamma_m0 40", rad_f14_m0),
        ("table + 4 (f/1k)²", rad4), ("table + 8 (f/1k)²", rad8),
        ("mic z 5 cm", { let mut x = DrumParams::drum_26(); x.mic_z = 0.05; x }), ("mic z 10 cm", { let mut x = DrumParams::drum_26(); x.mic_z = 0.10; x }), ("mic z 20 cm", { let mut x = DrumParams::drum_26(); x.mic_z = 0.20; x }),
        ("pick r 0.40", { let mut x = DrumParams::drum_26(); x.pick_r = 0.40; x }), ("pick r 0.30", { let mut x = DrumParams::drum_26(); x.pick_r = 0.30; x }),
        ("pick area 6 cm", { let mut x = DrumParams::drum_26(); x.pick_area = 0.06; x }), ("pick area 10 cm", { let mut x = DrumParams::drum_26(); x.pick_area = 0.10; x }),
        ("DEFAULT (v0.4.4)", DrumParams::drum_26()), ("default + radiation output (§2.2)", { let mut x = DrumParams::drum_26(); x.rad_output = true; x })];
    match std::env::var("ONLY") { Ok(v) => { let k: Vec<usize> = v.split(',').map(|x| x.parse().unwrap()).collect(); all.into_iter().enumerate().filter(|(i, _)| k.contains(i)).map(|x| x.1).collect() } Err(_) => all }
}

fn render(p: DrumParams, vel: f32) -> Vec<f64> {
    let sr = 48000.0;
    let mut d = Drum::new(p, sr); d.out_gain = OUT_GAIN;
    let mut inst = Instrument::new(d);
    let mut s = Settings::default(); s.pedal_note = 69.0 + 12.0 * (TEST_F11 / 440.0).log2(); s.humanize = 0.0;
    let n = (6.5 * sr) as usize; let blk = 256;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let t_on = (0.5 * sr) as usize; let mut i = 0;
    while i < n {
        let len = blk.min(n - i);
        if t_on >= i && t_on < i + len { inst.push_event(Event::NoteOn { t: (t_on - i) as u32, key: 60, vel }); }
        inst.process(&s, &mut l[i..i + len], &mut r[i..i + len]); i += len;
    }
    l[(0.45 * sr) as usize..].iter().zip(&r[(0.45 * sr) as usize..]).map(|(a, b)| 0.5 * (*a as f64 + *b as f64)).collect()
}

fn main() {
    let names = ["T60 (1,1) s", "T60 (2,1) s", "T60 (3,1) s", "T60 (4,1) s", "level (2,1) dB", "level (3,1) dB", "level (4,1) dB", "level (5,1) dB", "attack >1k dB", "attack centroid Hz"];
    for (label, p) in configs() {
        let mut outside = 0; let mut total = 0;
        println!("\n== {label}");
        for (dn, vel) in TEST_VELOCITIES {
            let m = measure(&render(p.clone(), vel), 48000.0, Some(TEST_F11));
            let rows = [("T60 (1,1) s", m.t60[0]), ("T60 (2,1) s", m.t60[1]), ("T60 (3,1) s", m.t60[2]), ("T60 (4,1) s", m.t60[3]),
                ("level (2,1) dB", m.partials[0].2), ("level (3,1) dB", m.partials[1].2), ("level (4,1) dB", m.partials[2].2), ("level (5,1) dB", m.partials[3].2),
                ("env @0.15 s dB", m.env_015), ("env @0.40 s dB", m.env_040), ("attack >1k dB", m.attack_hf1k), ("attack >3k dB", m.attack_hf3k),
                ("attack centroid Hz", m.attack_centroid), ("sustain centroid Hz", m.sustain_centroid),
                ("ratio (2,1)", m.partials[0].1), ("ratio (3,1)", m.partials[1].1), ("ratio (4,1)", m.partials[2].1), ("ratio (5,1)", m.partials[3].1)];
            let mut line = format!("  {dn:>4}");
            for (k, v) in rows {
                if let Some(t) = TARGETS.iter().find(|t| t.metric == k && t.dynamic == dn) {
                    total += 1; let ok = v >= t.lo && v <= t.hi; if !ok { outside += 1; }
                    if names.contains(&k) { line += &format!("  {}: {v:.1} [{:.0}–{:.0}]{}", k.split(' ').take(2).collect::<Vec<_>>().join(""), t.lo, t.hi, if ok { "" } else { "×" }); }
                }
            }
            println!("{line}");
        }
        println!("  outside the targets: {outside} / {total}");
    }
}
