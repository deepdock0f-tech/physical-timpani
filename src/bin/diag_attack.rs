//! Diagnosis only: what the high-frequency part of the attack is, in the recordings and in the synth.
//!   cargo run --release --bin diag_attack
//! For p and fff: energy above 1 kHz and above 3 kHz in short windows after the onset (dB re the total energy
//! of the 0–100 ms window), and the "peakiness" of the 1–4 kHz spectrum (max / median of the power spectrum, dB):
//! broadband impact noise gives a flat spectrum (low peakiness) that dies within a few ms; membrane modes give
//! peaks (high peakiness) that last longer. Recordings: median over the 8 close-mic takes. Synth: Instrument,
//! Medium, TEST_F11, velocity as `measure`, speed curve = current default.
use timpani_core::instrument::*;
use timpani_core::measure::read_wav_mono;
use timpani_core::targets::*;
use timpani_core::*;

fn synth(vel: f32) -> (Vec<f64>, f64) {
    let sr = 48000.0;
    let mut d = Drum::new(DrumParams::drum_26(), sr); d.out_gain = OUT_GAIN;
    let mut inst = Instrument::new(d);
    let mut s = Settings::default(); s.pedal_note = 69.0 + 12.0 * (TEST_F11 / 440.0).log2(); s.humanize = 0.0;
    let n = (1.5 * sr) as usize; let blk = 256;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let t_on = (0.5 * sr) as usize; let mut i = 0;
    while i < n {
        let len = blk.min(n - i);
        if t_on >= i && t_on < i + len { inst.push_event(Event::NoteOn { t: (t_on - i) as u32, key: 60, vel }); }
        inst.process(&s, &mut l[i..i + len], &mut r[i..i + len]); i += len;
    }
    (l[t_on - 480..].iter().zip(&r[t_on - 480..]).map(|(a, b)| 0.5 * (*a as f64 + *b as f64)).collect(), sr)
}

fn power(x: &[f64], n: usize) -> Vec<f64> {
    let mut re = vec![0.0; n]; let mut im = vec![0.0; n];
    let len = x.len().min(n);
    for k in 0..len { re[k] = x[k] * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / len as f64).cos()); }
    let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= n {
        let ang = -2.0 * std::f64::consts::PI / size as f64;
        for st in (0..n).step_by(size) { for k in 0..size / 2 {
            let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin()); let (u, v) = (st + k, st + k + size / 2);
            let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr);
            re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti; } }
        size <<= 1;
    }
    (0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
}

/// rows: per window (a, b ms): [>1k dB, >3k dB re total 0–100 ms energy, peakiness 1–4 kHz dB]
fn analyse(x: &[f64], sr: f64) -> Vec<[f64; 3]> {
    let peak = x.iter().fold(0f64, |a, &b| a.max(b.abs()));
    let on = x.iter().position(|v| v.abs() > 0.1 * peak).unwrap_or(0).saturating_sub((0.002 * sr) as usize);
    let tot: f64 = x[on..on + (0.1 * sr) as usize].iter().map(|v| v * v).sum();
    let n = 1 << 14; let df = sr / n as f64;
    WINDOWS.iter().map(|&(a, b)| {
        let seg = &x[on + (a * 1e-3 * sr) as usize..on + (b * 1e-3 * sr) as usize];
        let ps = power(seg, n);
        let e: f64 = ps.iter().sum(); let scale = seg.iter().map(|v| v * v).sum::<f64>() / e.max(1e-300);
        let band = |lo: f64, hi: f64| ps[(lo / df) as usize..((hi / df) as usize).min(ps.len())].iter().sum::<f64>() * scale;
        let mut mid: Vec<f64> = ps[(1000.0 / df) as usize..(4000.0 / df) as usize].to_vec();
        mid.sort_by(|p, q| p.partial_cmp(q).unwrap());
        let pk = 10.0 * (mid[mid.len() - 1] / mid[mid.len() / 2].max(1e-300)).log10();
        [10.0 * (band(1000.0, 20000.0) / tot).max(1e-30).log10(), 10.0 * (band(3000.0, 20000.0) / tot).max(1e-30).log10(), pk]
    }).collect()
}

const WINDOWS: [(f64, f64); 5] = [(0.0, 5.0), (5.0, 15.0), (15.0, 40.0), (40.0, 80.0), (80.0, 150.0)];

fn med(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }

fn main() {
    let dir = std::fs::read_to_string(".ref_dir").expect(".ref_dir").trim().to_string();
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    for (dn, vel) in [TEST_VELOCITIES[0], TEST_VELOCITIES[2], TEST_VELOCITIES[4]] {
        let pre = format!("A#_Mall_cls_{dn}_");
        let rec: Vec<Vec<[f64; 3]>> = names.iter().filter(|n| n.starts_with(&pre) && n.ends_with(".wav"))
            .map(|n| { let (x, sr) = read_wav_mono(&format!("{dir}/{n}")).unwrap(); analyse(&x, sr) }).collect();
        let (xs, sr) = synth(vel);
        let syn = analyse(&xs, sr);
        println!("\n== {dn}: window ms | >1k dB rec / synth | >3k dB rec / synth | peakiness 1–4k dB rec / synth");
        for (w, &(a, b)) in WINDOWS.iter().enumerate() {
            let r: Vec<f64> = (0..3).map(|i| med(rec.iter().map(|t| t[w][i]).collect())).collect();
            println!("  {a:>4.0}–{b:<4.0} | {:>7.1} / {:>7.1} | {:>7.1} / {:>7.1} | {:>6.1} / {:>6.1}", r[0], syn[w][0], r[1], syn[w][1], r[2], syn[w][2]);
        }
    }
}
