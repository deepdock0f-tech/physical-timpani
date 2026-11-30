//! A/B for the click in low fff strokes (owner 2026-11-28). Strokes on a 29" at F2 and a 32" at E2 through the
//! Instrument (humanize off, right hand): fff, ff, f, mf one by one, then four fff eighths; the rim pickup as set by
//! the environment (MIX, ARC as in dyn_render). Usage: ab_bachi <out.wav> [distance m]
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dist: f64 = a.get(2).map(|v| v.parse().unwrap()).unwrap_or(0.0);
    let sr = 48000.0;
    let blk = 256;
    let mut out = vec![];
    for &(size, note) in &[(29u32, 41.0), (32, 40.0)] {
        let mut p = DrumParams::drum(size);
        if let Ok(v) = std::env::var("ARC") { p.edge_arc = v.parse().unwrap(); }
        if let Ok(v) = std::env::var("MIX") { p.edge_mix = v.parse().unwrap(); }
        if let Ok(v) = std::env::var("PATCH") { p.patch_gain = v.parse().unwrap(); }
        if let Ok(v) = std::env::var("PATCHR") { p.patch_r = v.parse().unwrap(); }
        if let Ok(v) = std::env::var("EGAIN") { p.edge_gain *= v.parse::<f64>().unwrap(); }
        if let Ok(v) = std::env::var("MICZ") { p.mic_z = v.parse().unwrap(); }
        let mut i = Instrument::new(Drum::new(p, sr));
        let (lo, hi) = timpani_core::ensemble::size_range(size);
        i.pedal_min = lo as f64 - 1.0;
        i.pedal_max = hi as f64 + 1.0;
        let mut s = Settings::default();
        s.pedal_note = note;
        s.humanize = 0.0;
        s.distance_m = dist;
        let (mut l, mut r) = (vec![0f32; blk], vec![0f32; blk]);
        i.push_event(Event::Cc { t: 0, cc: 21, value: 1.0 });
        for _ in 0..40 { i.process(&s, &mut l, &mut r); }
        let mut hits: Vec<(f64, f32)> = vec![(0.0, 1.0), (2.0, 0.9), (4.0, 0.8), (6.0, 0.6)];
        for k in 0..4 { hits.push((8.0 + 0.3 * k as f64, 1.0)); }
        let total = 11.5;
        for b in 0..(total * sr) as usize / blk {
            let (t0, t1) = ((b * blk) as f64 / sr, ((b + 1) * blk) as f64 / sr);
            for &(t, v) in &hits {
                if t >= t0 && t < t1 { i.push_event(Event::NoteOn { t: ((t - t0) * sr) as u32, key: 60, vel: v }); }
                if t + 0.1 >= t0 && t + 0.1 < t1 { i.push_event(Event::NoteOff { t: ((t + 0.1 - t0) * sr) as u32, key: 60 }); }
            }
            i.process(&s, &mut l, &mut r);
            for k in 0..blk { out.push((l[k] as f64, r[k] as f64)); }
        }
    }
    let (ol, or): (Vec<f64>, Vec<f64>) = out.into_iter().unzip();
    timpani_core::wav::write_stereo(&a[1], &ol, &or, sr as u32, Some(std::env::var("OUTG").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0))).unwrap();
}
