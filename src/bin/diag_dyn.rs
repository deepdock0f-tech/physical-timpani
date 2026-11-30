//! Diagnosis only: how the sound changes from p to fff, synth vs the reference recordings (numbers only).
//!   cargo run --release --bin diag_dyn
//! Recordings: .ref_dir "A#_Mall_cls_<dyn>_<take>" (median of the 8 takes). Synth: the `measure` standard test
//! (Instrument, Medium, TEST_F11, TEST_VELOCITIES). Levels are relative to p of the same source, because the
//! recordings' absolute gain is unknown (assumes the takes were recorded at one fixed gain — a guess).
use timpani_core::instrument::*;
use timpani_core::measure::*;
use timpani_core::targets::*;
use timpani_core::*;

const SR: f64 = 48000.0;

fn synth(vel: f32) -> Vec<f64> {
    let mut d = Drum::new(DrumParams::drum_26(), SR); d.out_gain = OUT_GAIN;
    let mut inst = Instrument::new(d);
    let mut s = Settings::default(); s.pedal_note = 69.0 + 12.0 * (TEST_F11 / 440.0).log2(); s.humanize = 0.0;
    let n = (4.0 * SR) as usize; let blk = 256;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let t_on = (0.5 * SR) as usize;
    let mut i = 0;
    while i < n {
        let len = blk.min(n - i);
        if t_on >= i && t_on < i + len { inst.push_event(Event::NoteOn { t: (t_on - i) as u32, key: 60, vel }); }
        inst.process(&s, &mut l[i..i + len], &mut r[i..i + len]);
        i += len;
    }
    l[t_on - 480..].iter().zip(&r[t_on - 480..]).map(|(a, b)| 0.5 * (*a as f64 + *b as f64)).collect()
}

/// (peak dB, RMS dB of 0–0.5 s after onset, RMS dB 0.5–2 s, (1,1) amplitude dB 0.1–0.6 s via Goertzel)
fn levels(x: &[f64], sr: f64, f11: f64) -> [f64; 4] {
    let peak = x.iter().fold(0f64, |a, &b| a.max(b.abs()));
    let on = x.iter().position(|v| v.abs() > 0.1 * peak).unwrap_or(0);
    let rms = |a: f64, b: f64| { let (i, j) = (on + (a * sr) as usize, (on + (b * sr) as usize).min(x.len()));
        10.0 * (x[i..j].iter().map(|v| v * v).sum::<f64>() / (j - i) as f64).max(1e-30).log10() };
    let (i, j) = (on + (0.1 * sr) as usize, on + (0.6 * sr) as usize);
    let w = 2.0 * std::f64::consts::PI * f11 / sr;
    let (mut re, mut im) = (0.0, 0.0);
    for k in i..j.min(x.len()) { let h = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * (k - i) as f64 / (j - i) as f64).cos();
        re += x[k] * h * (w * k as f64).cos(); im += x[k] * h * (w * k as f64).sin(); }
    [20.0 * peak.max(1e-30).log10(), rms(0.0, 0.5), rms(0.5, 2.0), 10.0 * (re * re + im * im).max(1e-30).log10()]
}

/// instantaneous pitch of (1,1): zero-crossing period of a narrow band-pass (2nd-order resonator) output,
/// averaged in windows; returns cents at 0.05–0.15 s and 0.15–0.3 s relative to 1.0–1.5 s
fn glide(x: &[f64], sr: f64, f11: f64) -> (f64, f64) {
    let peak = x.iter().fold(0f64, |a, &b| a.max(b.abs()));
    let on = x.iter().position(|v| v.abs() > 0.1 * peak).unwrap_or(0);
    // resonator band-pass, bandwidth ~ 8 Hz
    let r = (-std::f64::consts::PI * 8.0 / sr).exp(); let c = 2.0 * r * (2.0 * std::f64::consts::PI * f11 / sr).cos();
    let (mut y1, mut y2) = (0.0, 0.0); let mut y = vec![0.0; x.len()];
    for k in 0..x.len() { let v = x[k] + c * y1 - r * r * y2; y2 = y1; y1 = v; y[k] = v; }
    let zc: Vec<f64> = (1..y.len()).filter(|&k| y[k - 1] < 0.0 && y[k] >= 0.0).map(|k| (k - 1) as f64 + y[k - 1] / (y[k - 1] - y[k])).collect();
    let f_in = |a: f64, b: f64| { let (ia, ib) = (on as f64 + a * sr, on as f64 + b * sr);
        let z: Vec<f64> = zc.iter().cloned().filter(|&t| t >= ia && t <= ib).collect();
        if z.len() < 3 { f64::NAN } else { (z.len() - 1) as f64 * sr / (z[z.len() - 1] - z[0]) } };
    let fr = f_in(1.0, 1.5);
    (1200.0 * (f_in(0.05, 0.15) / fr).log2(), 1200.0 * (f_in(0.15, 0.3) / fr).log2())
}

fn median(mut v: Vec<f64>) -> f64 { v.retain(|x| x.is_finite()); v.sort_by(|a, b| a.partial_cmp(b).unwrap()); if v.is_empty() { f64::NAN } else { v[v.len() / 2] } }

fn main() {
    let dir = std::fs::read_to_string(".ref_dir").expect(".ref_dir").trim().to_string();
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    println!("{:<5} {:>22} {:>22} {:>22} {:>22} {:>24} {:>22}", "dyn", "peak dB re p", "RMS 0–0.5 s re p", "RMS 0.5–2 s re p", "(1,1) 0.1–0.6 s re p", "glide 0.05–0.15 s cent", "glide 0.15–0.3 s");
    println!("{:<5} {:>22} {:>22} {:>22} {:>22} {:>24} {:>22}", "", "rec / synth", "rec / synth", "rec / synth", "rec / synth", "rec / synth", "rec / synth");
    let mut p_rec = [0.0; 4]; let mut p_syn = [0.0; 4];
    for (k, (dn, vel)) in TEST_VELOCITIES.iter().enumerate() {
        let pre = format!("A#_Mall_cls_{dn}_");
        let mut lv: Vec<[f64; 4]> = vec![]; let mut g1 = vec![]; let mut g2 = vec![];
        for n in names.iter().filter(|n| n.starts_with(&pre) && n.ends_with(".wav")) {
            let (x, sr) = read_wav_mono(&format!("{dir}/{n}")).unwrap();
            lv.push(levels(&x, sr, TEST_F11)); let g = glide(&x, sr, TEST_F11); g1.push(g.0); g2.push(g.1);
        }
        let rec: Vec<f64> = (0..4).map(|i| median(lv.iter().map(|l| l[i]).collect())).collect();
        let xs = synth(*vel);
        let syn = levels(&xs, SR, TEST_F11); let gs = glide(&xs, SR, TEST_F11);
        if k == 0 { for i in 0..4 { p_rec[i] = rec[i]; p_syn[i] = syn[i]; } }
        print!("{dn:<5}");
        for i in 0..4 { print!(" {:>22}", format!("{:+.1} / {:+.1}", rec[i] - p_rec[i], syn[i] - p_syn[i])); }
        println!(" {:>24} {:>22}", format!("{:+.0} / {:+.0}", median(g1), gs.0), format!("{:+.0} / {:+.0}", median(g2), gs.1));
    }
}
