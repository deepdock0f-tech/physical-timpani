//! Strokes on a 26" through the Ensemble (with the early reflections) at A#2, to compare with the `_Rm_` recordings and
//! for the owner's A/B. Usage: er_render <distance m> <velocity 0..1 | "phrase"> <out.wav> [pan] ; NOER=1 = no reflections
use timpani_core::ensemble::*;
use timpani_core::instrument::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dist: f64 = a[1].parse().unwrap(); let pan: f64 = a.get(4).map(|v| v.parse().unwrap()).unwrap_or(0.0);
    let sr = 48000.0; let blk = 256;
    let mut e = Ensemble::new(EnsembleConfig::new(&[26]), sr, blk);
    if std::env::var("NOER").is_ok() { e.er_off = true; }
    let mut s = Settings::default(); s.distance_m = dist; s.humanize = 0.0; s.pedal_note = 46.0;
    // (time s, velocity, length s)
    let hits: Vec<(f64, f32, f64)> = if a[2] == "phrase" {
        let mut h = vec![(0.0, 0.45, 0.3), (2.0, 0.75, 0.3), (4.0, 0.95, 0.3)];
        for k in 0..8 { h.push((6.0 + k as f64 * 0.25, if k % 4 == 0 { 0.85 } else { 0.6 }, 0.2)); }
        h.push((8.5, 0.9, 0.3)); h
    } else if a[2] == "dyn" {
        timpani_core::targets::TEST_VELOCITIES.iter().enumerate().map(|(k, v)| (0.2 + 2.5 * k as f64, v.1 as f32, 0.1)).collect()
    } else { vec![(0.0, a[2].parse().unwrap(), 0.1)] };
    let total = hits.iter().map(|h| h.0).fold(0.0, f64::max) + 3.0;
    let (mut l, mut r) = (vec![0f32; blk], vec![0f32; blk]);
    if a[2] == "dyn" { e.push_event(0, Event::Cc { t: 0, cc: 21, value: 1.0 }); } // right hand only, like dyn_render
    for _ in 0..40 { e.process(&s, &[46.0], &[pan], &mut l, &mut r); }
    let (mut ol, mut or) = (vec![], vec![]);
    for b in 0..(total * sr) as usize / blk {
        let (t0, t1) = ((b * blk) as f64 / sr, ((b + 1) * blk) as f64 / sr);
        for &(t, v, len) in &hits {
            if t >= t0 && t < t1 { e.push_event(0, Event::NoteOn { t: ((t - t0) * sr) as u32, key: 60, vel: v }); }
            if t + len >= t0 && t + len < t1 { e.push_event(0, Event::NoteOff { t: ((t + len - t0) * sr) as u32, key: 60 }); }
        }
        e.process(&s, &[46.0], &[pan], &mut l, &mut r);
        ol.extend(l.iter().map(|&x| x as f64)); or.extend(r.iter().map(|&x| x as f64));
    }
    timpani_core::wav::write_stereo(&a[3], &ol, &or, sr as u32, Some(1.0)).unwrap();
}
