//! Diagnosis only: band energies over time, recordings vs synth, per dynamic (p, f, fff).
//!   cargo run --release --bin diag_bands
//! For each time window after the onset: energy in octave-ish bands, dB re the total energy of the 0–1 s window
//! of the same file (so the level of the file does not matter). Recordings: median of the 8 close-mic takes.
//! Synth: Instrument (current defaults), Medium, TEST_F11, TEST_VELOCITIES.
use timpani_core::instrument::*;
use timpani_core::measure::read_wav_mono;
use timpani_core::targets::*;
use timpani_core::*;

const BANDS: [(f64, f64); 7] = [(40.0, 150.0), (150.0, 300.0), (300.0, 600.0), (600.0, 1200.0), (1200.0, 2500.0), (2500.0, 5000.0), (5000.0, 12000.0)];
const WINS: [(f64, f64); 5] = [(0.0, 0.02), (0.02, 0.1), (0.1, 0.3), (0.3, 1.0), (1.0, 2.5)];

fn synth(vel: f32) -> (Vec<f64>, f64) {
    let sr = 48000.0;
    let mut d = Drum::new(DrumParams::drum_26(), sr); d.out_gain = OUT_GAIN;
    let mut inst = Instrument::new(d);
    let mut s = Settings::default(); s.pedal_note = 69.0 + 12.0 * (TEST_F11 / 440.0).log2(); s.humanize = 0.0;
    let n = (3.5 * sr) as usize; let blk = 256;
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

fn analyse(x: &[f64], sr: f64) -> Vec<Vec<f64>> {
    let peak = x.iter().fold(0f64, |a, &b| a.max(b.abs()));
    let on = x.iter().position(|v| v.abs() > 0.1 * peak).unwrap_or(0).saturating_sub((0.002 * sr) as usize);
    let tot: f64 = x[on..(on + sr as usize).min(x.len())].iter().map(|v| v * v).sum();
    let n = 1 << 17;
    WINS.iter().map(|&(a, b)| {
        let seg = &x[on + (a * sr) as usize..(on + (b * sr) as usize).min(x.len())];
        let ps = power(seg, n); let df = sr / n as f64;
        let e: f64 = ps.iter().sum(); let scale = seg.iter().map(|v| v * v).sum::<f64>() / e.max(1e-300);
        BANDS.iter().map(|&(lo, hi)| 10.0 * (ps[(lo / df) as usize..((hi / df) as usize).min(ps.len())].iter().sum::<f64>() * scale / tot).max(1e-30).log10()).collect()
    }).collect()
}

fn med(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }

fn main() {
    let dir = std::fs::read_to_string(".ref_dir").expect(".ref_dir").trim().to_string();
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    for (dn, vel) in [TEST_VELOCITIES[0], TEST_VELOCITIES[2], TEST_VELOCITIES[4]] {
        let pre = format!("A#_Mall_cls_{dn}_");
        let rec: Vec<Vec<Vec<f64>>> = names.iter().filter(|n| n.starts_with(&pre) && n.ends_with(".wav"))
            .map(|n| { let (x, sr) = read_wav_mono(&format!("{dir}/{n}")).unwrap(); analyse(&x, sr) }).collect();
        let (xs, sr) = synth(vel); let syn = analyse(&xs, sr);
        println!("\n== {dn}: dB re the file's 0–1 s energy, recording / synth (diff = synth − rec)");
        print!("{:>10}", "window");
        for (lo, hi) in BANDS { print!(" {:>17}", format!("{lo:.0}-{hi:.0} Hz")); }
        println!();
        for (w, &(a, b)) in WINS.iter().enumerate() {
            print!("{:>10}", format!("{:.0}-{:.0}ms", a * 1e3, b * 1e3));
            for k in 0..BANDS.len() {
                let r = med(rec.iter().map(|t| t[w][k]).collect());
                print!(" {:>17}", format!("{r:.0}/{:.0} ({:+.0})", syn[w][k], syn[w][k] - r));
            }
            println!();
        }
    }
}
