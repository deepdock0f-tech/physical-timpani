//! Block time of the multi-drum layer with worker threads: 5 drums rolling at ff, block sizes 64 / 256 / 512.
use timpani_core::ensemble::*;
use timpani_core::instrument::*;
fn main() {
    let sr = 48000.0; let mut s = Settings::default(); s.distance_m = std::env::var("DIST").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let p5 = [40.0, 44.0, 48.0, 52.0, 56.0]; let pan5 = [-0.8, -0.4, 0.0, 0.4, 0.8];
    for &blk in &[64usize, 256, 512] { for &thr in &[false, true] {
        let mut e = Ensemble::new(EnsembleConfig::new(&[32, 29, 26, 23, 20]), sr, blk); if thr { e.enable_threads(); }
        e.push_event(0, Event::NoteOn { t: 0, key: KS_ROLL, vel: 0.2 }); for k in 0..5u8 { e.push_event(k, Event::NoteOn { t: 0, key: 48, vel: 0.85 }); }
        let (mut l, mut r) = (vec![0f32; blk], vec![0f32; blk]); let mut ts = vec![];
        for _ in 0..(3.0 * sr) as usize / blk { let t0 = std::time::Instant::now(); e.process(&s, &p5, &pan5, &mut l, &mut r); ts.push(t0.elapsed().as_secs_f64() / (blk as f64 / sr) * 100.0); }
        ts.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("block {blk:3}, {}: median {:.0} %, 99.5th {:.0} %, worst {:.0} %", if thr { "threads" } else { "one after another" }, ts[ts.len() / 2], ts[ts.len() * 995 / 1000], ts[ts.len() - 1]);
    } }
}
