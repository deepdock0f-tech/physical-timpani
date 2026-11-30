//! Reproduce the owner's report (2026-11-25): 8 single notes, then fast notes with a velocity swell — a "プチッ" at the
//! start of the fast notes. Renders through Instrument (as the plugin) with block sizes 64 and 512 and reports
//! sample-to-sample jumps and short-window high-frequency bursts around each note-on.
//!   cargo run --release --bin pop_test [-- <tempo bpm> <fast note per beat>]
use timpani_core::instrument::*;
use timpani_core::*;

fn render(blk: usize, evs: &[(usize, u8, f32, usize)], n: usize, sr: f64) -> (Vec<f32>, Vec<f32>) {
    let mut inst = Instrument::new(Drum::new(DrumParams::drum_26(), sr));
    let s = Settings::default();
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let mut pos = 0;
    while pos < n {
        let len = blk.min(n - pos);
        for &(t, key, vel, dur) in evs {
            if t >= pos && t < pos + len { inst.push_event(Event::NoteOn { t: (t - pos) as u32, key, vel }); }
            let to = t + dur;
            if to >= pos && to < pos + len { inst.push_event(Event::NoteOff { t: (to - pos) as u32, key }); }
        }
        inst.process(&s, &mut l[pos..pos + len], &mut r[pos..pos + len]);
        pos += len;
    }
    (l, r)
}

fn main() {
    if std::env::args().any(|a| a == "--strike-cost") {
        // cost of one strike() call (it runs on the audio thread inside one sample)
        let mut d = Drum::new(DrumParams::drum_26(), 48000.0);
        let t = std::time::Instant::now();
        for k in 0..200 { d.strike(Strike { mallet: MalletType::MEDIUM, velocity: 2.0, r: 0.7 + 0.001 * k as f64, theta: 0.1 }); }
        let us = t.elapsed().as_secs_f64() / 200.0 * 1e6;
        println!("strike(): {us:.0} µs per call (one 64-sample buffer at 48 kHz = 1333 µs)");
        return;
    }
    if std::env::args().any(|a| a == "--alt") {
        // four fff notes 1 s apart (hands alternate): 2.5–5 kHz share of the first 30 ms of each strike
        let sr = 48000.0; let n = (4.5 * sr) as usize;
        let evs: Vec<(usize, u8, f32, usize)> = (0..4).map(|k| (24000 + k * 48000, 48u8, 1.0f32, 24000)).collect();
        let (l, _) = render(64, &evs, n, sr);
        for (k, &(t, _, _, _)) in evs.iter().enumerate() {
            let seg: Vec<f64> = l[t..t + 1440].iter().map(|&x| x as f64).collect();
            let tot: f64 = seg.iter().map(|x| x * x).sum();
            // crude band energy by first-difference (high-pass) twice: share of the 2nd difference ≈ high band
            let hp: f64 = (2..seg.len()).map(|i| (seg[i] - 2.0 * seg[i - 1] + seg[i - 2]).powi(2)).sum();
            println!("strike {} ({} hand): high-band share {:.1} dB", k + 1, if k % 2 == 0 { "right" } else { "left" }, 10.0 * (hp / tot).log10());
        }
        return;
    }
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|v| v.parse().ok()).collect();
    let bpm = *a.first().unwrap_or(&120.0); let per_beat = *a.get(1).unwrap_or(&8.0);
    let sr = 48000.0; let beat = (60.0 / bpm * sr) as usize;
    let mut evs = vec![];
    for k in 0..8 { evs.push((beat / 2 + k * beat, 48u8, 90.0 / 127.0, beat * 9 / 10)); }
    let t0 = beat / 2 + 8 * beat; let step = (beat as f64 / per_beat) as usize; let nf = (per_beat * 8.0) as usize;
    for k in 0..nf {
        let x = k as f64 / (nf - 1) as f64; let v = 60.0 + 50.0 * (1.0 - (2.0 * x - 1.0).abs());
        evs.push((t0 + k * step, 48u8, (v / 127.0) as f32, step / 2));
    }
    let n = t0 + nf * step + 2 * beat;
    std::fs::create_dir_all("out/proto").unwrap();
    for blk in [64usize, 512] {
        let (l, r) = render(blk, &evs, n, sr);
        let lf: Vec<f64> = l.iter().map(|&x| x as f64).collect(); let rf: Vec<f64> = r.iter().map(|&x| x as f64).collect();
        wav::write_stereo(&format!("out/proto/pop_blk{blk}.wav"), &lf, &rf, sr as u32, Some(1.0)).unwrap();
        // second difference (a click shows up as a spike) — report the largest values and where they are
        let mut d2: Vec<(f64, usize)> = (2..n).map(|i| ((lf[i] - 2.0 * lf[i - 1] + lf[i - 2]).abs(), i)).collect();
        d2.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
        let med = { let mut v: Vec<f64> = d2.iter().map(|x| x.0).collect(); v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] };
        println!("block {blk}: peak {:.1} dBFS, |2nd difference| median {med:.2e}", 20.0 * lf.iter().fold(0f64, |m, &x| m.max(x.abs())).log10());
        for &(v, i) in d2.iter().take(8) {
            let near = evs.iter().map(|e| e.0 as i64 - i as i64).min_by_key(|d| d.abs()).unwrap();
            println!("   {v:.3e} at {:.4} s (nearest note-on {near:+} samples)", i as f64 / sr);
        }
        // per fast note: 2nd-difference energy in the first 2 ms vs the mean of the others
        let e: Vec<f64> = evs.iter().map(|&(t, _, _, _)| (t..(t + 96).min(n)).map(|i| (lf[i] - 2.0 * lf[i - 1] + lf[i - 2]).powi(2)).sum::<f64>()).collect();
        let mean = e[8..].iter().sum::<f64>() / (e.len() - 8) as f64;
        print!("   first-2 ms HF energy of the fast notes re their mean (dB):");
        for k in 8..(14.min(e.len())) { print!(" {:+.1}", 10.0 * (e[k] / mean).log10()); }
        println!();
    }
}
