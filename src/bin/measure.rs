//! Objective check of the sound against the reference-recording targets (PHYSICS.md §8).
//!
//!   cargo run --release --bin measure                 render the standard test and compare with targets
//!   cargo run --release --bin measure -- --baseline   ... and save it as docs/measure_baseline.txt
//!   cargo run --release --bin measure -- file.wav [--f11 131]   measure any WAV (e.g. a recording)
//!
//! Standard test: 26" drum, Pedal mode tuned to TEST_F11 (the (1,1) of the reference recordings,
//! ≈ 114.85 Hz = A#2 −26 cent), Medium mallet, normal position, humanize 0,
//! single strikes p / mf / f / ff / fff (TEST_VELOCITIES), 6 s each.
use timpani_core::instrument::*;
use timpani_core::measure::*;
use timpani_core::targets::*;
use timpani_core::*;

fn render(vel: f32) -> Vec<f64> {
    let sr = 48000.0;
    let mut d = Drum::new(DrumParams::drum_26(), sr); d.out_gain = OUT_GAIN;
    let mut inst = Instrument::new(d);
    let mut s = Settings::default(); s.pedal_note = 69.0 + 12.0 * (TEST_F11 / 440.0).log2(); s.humanize = 0.0; s.mallet = MalletSel::Medium;
    let n = (6.5 * sr) as usize; let blk = 256;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    // let the pedal settle at the test pitch first (0.5 s), then strike
    let t_on = (0.5 * sr) as usize; let t_off = t_on + (0.3 * sr) as usize;
    let mut pos = 0;
    while pos < n {
        let len = blk.min(n - pos);
        if t_on >= pos && t_on < pos + len { inst.push_event(Event::NoteOn { t: (t_on - pos) as u32, key: 60, vel }); }
        if t_off >= pos && t_off < pos + len { inst.push_event(Event::NoteOff { t: (t_off - pos) as u32, key: 60 }); }
        inst.process(&s, &mut l[pos..pos + len], &mut r[pos..pos + len]);
        pos += len;
    }
    let st = (0.45 * sr) as usize;
    std::fs::create_dir_all("out/measure").ok();
    let lf: Vec<f64> = l[st..].iter().map(|&v| v as f64).collect(); let rf: Vec<f64> = r[st..].iter().map(|&v| v as f64).collect();
    wav::write_stereo(&format!("out/measure/synth_v{:.0}.wav", vel * 127.0), &lf, &rf, 48000, Some(1.0)).ok();
    lf.iter().zip(&rf).map(|(a, b)| 0.5 * (a + b)).collect()
}

fn rows(m: &Metrics) -> Vec<(&'static str, f64)> {
    vec![
        ("ratio (2,1)", m.partials[0].1), ("ratio (3,1)", m.partials[1].1), ("ratio (4,1)", m.partials[2].1), ("ratio (5,1)", m.partials[3].1),
        ("level (2,1) dB", m.partials[0].2), ("level (3,1) dB", m.partials[1].2), ("level (4,1) dB", m.partials[2].2), ("level (5,1) dB", m.partials[3].2),
        ("T60 (1,1) s", m.t60[0]), ("T60 (2,1) s", m.t60[1]), ("T60 (3,1) s", m.t60[2]), ("T60 (4,1) s", m.t60[3]),
        ("env @0.15 s dB", m.env_015), ("env @0.40 s dB", m.env_040),
        ("attack >1k dB", m.attack_hf1k), ("attack >3k dB", m.attack_hf3k), ("attack centroid Hz", m.attack_centroid),
        ("sustain centroid Hz", m.sustain_centroid), ("glide (1,1) cent", m.glide_cents),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(f) = args.iter().find(|a| a.ends_with(".wav") || a.ends_with(".WAV")) {
        let hint = args.iter().position(|a| a == "--f11").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok());
        let (x, sr) = read_wav_mono(f).unwrap_or_else(|e| { eprintln!("{f}: {e}"); std::process::exit(1) });
        let m = measure(&x, sr, hint);
        println!("{f}\n  f11 {:.2} Hz", m.f11);
        for (k, v) in rows(&m) { println!("  {k:<20} {v:>9.3}"); }
        return;
    }
    let mut report = String::new();
    let mut outside = 0;
    for (dynname, vel) in TEST_VELOCITIES {
        let m = measure(&render(vel), 48000.0, Some(TEST_F11));
        report += &format!("\n== {dynname} (velocity {:.0}/127), f11 {:.2} Hz\n", vel * 127.0, m.f11);
        report += &format!("  {:<20} {:>9} {:>21}  {}\n", "metric", "synth", "target range", "");
        for (k, v) in rows(&m) {
            match TARGETS.iter().find(|t| t.metric == k && t.dynamic == dynname) {
                Some(t) => {
                    let ok = v >= t.lo && v <= t.hi;
                    if !ok { outside += 1; }
                    report += &format!("  {k:<20} {v:>9.3} {:>9.3} .. {:>9.3}  {}\n", t.lo, t.hi, if ok { "ok" } else if v < t.lo { "LOW" } else { "HIGH" });
                }
                None => report += &format!("  {k:<20} {v:>9.3} {:>21}\n", "(no target)"),
            }
        }
    }
    report += &format!("\n{outside} metric(s) outside the target range. Targets: src/targets.rs (from reference recordings, numbers only).\n");
    print!("{report}");
    if let Ok(old) = std::fs::read_to_string("docs/measure_baseline.txt") {
        println!("\n(baseline exists: compare with `diff docs/measure_baseline.txt out/measure/last.txt`)");
        let _ = old;
    }
    std::fs::create_dir_all("out/measure").ok();
    std::fs::write("out/measure/last.txt", &report).ok();
    if args.iter().any(|a| a == "--baseline") { std::fs::write("docs/measure_baseline.txt", &report).ok(); println!("saved docs/measure_baseline.txt"); }
}
