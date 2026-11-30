//! A/B for the reverb-like wash in loud rolls (owner 2026-11-28: "Fのロール、リバーブかけたみたいになってる").
//! 29" at F2 through the Instrument: a 3 s roll crescendo (CC11 60 → 120), 1.5 s to ring, then a steady ff roll of
//! 2 s and an fff stroke. ETAS sets pump_eta_s. Usage: ab_roll <out.wav> [distance m]
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dist: f64 = a.get(2).map(|v| v.parse().unwrap()).unwrap_or(0.0);
    let sr = 48000.0;
    let blk = 256;
    let mut p = DrumParams::drum(29);
    if let Ok(v) = std::env::var("PATCH") { p.patch_gain = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("PATCHR") { p.patch_r = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("EGAIN") { p.edge_gain *= v.parse::<f64>().unwrap(); }
    if std::env::var("NOCASC").is_ok() { p.casc_k = 0.0; }
    if std::env::var("NOPUMP").is_ok() { p.pump_k = 0.0; }
    if std::env::var("NOBERGER").is_ok() { p.nonlinear = false; }
    if let Ok(v) = std::env::var("ETAS") { p.pump_eta_s = v.parse().unwrap(); }
    let mut i = Instrument::new(Drum::new(p, sr));
    let (lo, hi) = timpani_core::ensemble::size_range(29);
    i.pedal_min = lo as f64 - 1.0;
    i.pedal_max = hi as f64 + 1.0;
    let mut s = Settings::default();
    s.pedal_note = 41.0;
    s.distance_m = dist;
    let (mut l, mut r) = (vec![0f32; blk], vec![0f32; blk]);
    if std::env::var("HANDR").is_ok() { i.push_event(Event::Cc { t: 0, cc: 21, value: 1.0 }); }
    i.stroke_log = Some(Vec::with_capacity(4096)); i.drum.log_contacts = true;
    for _ in 0..40 { i.process(&s, &mut l, &mut r); }
    let (mut ol, mut or) = (vec![], vec![]);
    let total = 11.0;
    for b in 0..(total * sr) as usize / blk {
        let t = (b * blk) as f64 / sr;
        let at = |x: f64| t <= x && x < t + blk as f64 / sr;
        let lastonly = std::env::var("LASTONLY").is_ok();
        if lastonly && t < 7.9 { i.process(&s, &mut l, &mut r); ol.extend(l.iter().map(|&x| x as f64)); or.extend(r.iter().map(|&x| x as f64)); continue; }
        if at(0.0) { i.push_event(Event::Cc { t: 0, cc: 11, value: 60.0 / 127.0 }); i.push_event(Event::NoteOn { t: 0, key: KS_ROLL, vel: 0.2 }); i.push_event(Event::NoteOn { t: 0, key: 60, vel: 60.0 / 127.0 }); }
        if t < 3.0 { i.push_event(Event::Cc { t: 0, cc: 11, value: ((60.0 + 60.0 * t / 3.0) / 127.0) as f32 }); }
        if at(3.0) { i.push_event(Event::NoteOff { t: 0, key: 60 }); i.push_event(Event::NoteOff { t: 0, key: KS_ROLL }); }
        if at(4.5) { i.push_event(Event::Cc { t: 0, cc: 11, value: 110.0 / 127.0 }); i.push_event(Event::NoteOn { t: 0, key: KS_ROLL, vel: 0.2 }); i.push_event(Event::NoteOn { t: 0, key: 60, vel: 110.0 / 127.0 }); }
        if at(6.5) { i.push_event(Event::NoteOff { t: 0, key: 60 }); i.push_event(Event::NoteOff { t: 0, key: KS_ROLL }); }
        if at(8.0) { i.push_event(Event::NoteOn { t: 0, key: 60, vel: 1.0 }); }
        if at(8.1) { i.push_event(Event::NoteOff { t: 0, key: 60 }); }
        i.process(&s, &mut l, &mut r);
        ol.extend(l.iter().map(|&x| x as f64));
        or.extend(r.iter().map(|&x| x as f64));
    }
    if let Some(lg) = &i.stroke_log { if let Some(e) = lg.last() { eprintln!("last stroke: t {:.3} s vel {:.3} hand {} contact {:?}", e.0 as f64 / sr, e.1, e.2, i.drum.contact_log.last()); } }
    timpani_core::wav::write_stereo(&a[1], &ol, &or, sr as u32, Some(std::env::var("OUTG").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0))).unwrap();
}
