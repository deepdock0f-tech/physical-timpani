//! A roll on one drum through the Ensemble, for looking at what rings on after it (owner 2026-11-28: 29", velocity
//! 100+, "変な残響"). Usage: roll_probe <size> <pedal note> <velocity 1-127> <out.wav> [roll s]; DIST=m for distance.
use timpani_core::ensemble::*;
use timpani_core::instrument::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let size: u32 = a[1].parse().unwrap();
    let note: f64 = a[2].parse().unwrap();
    let vel: f32 = a[3].parse::<f32>().unwrap() / 127.0;
    let len: f64 = a.get(5).map(|v| v.parse().unwrap()).unwrap_or(2.0);
    let sr: f64 = std::env::var("SR").ok().and_then(|v| v.parse().ok()).unwrap_or(48000.0);
    let blk = 256;
    let _ = 0;
    let mut e = Ensemble::new(EnsembleConfig::new(&[size]), sr, blk);
    if let Ok(v) = std::env::var("LIFT") { for i in e.inst.iter_mut() { i.roll_lift_m = v.parse().unwrap(); } }
    let mut s = Settings::default();
    s.pedal_note = note;
    if let Ok(v) = std::env::var("DIST") { s.distance_m = v.parse().unwrap(); }
    // MALLETSEL=soft|hard|wood
    match std::env::var("MALLETSEL").as_deref() { Ok("soft") => s.mallet = MalletSel::Soft, Ok("hard") => s.mallet = MalletSel::Hard, Ok("wood") => s.mallet = MalletSel::Wood, _ => {} }
    let (mut l, mut r) = (vec![0f32; blk], vec![0f32; blk]);
    e.push_event(0, Event::Cc { t: 0, cc: 11, value: vel });
    for _ in 0..20 { e.process(&s, &[note], &[0.0], &mut l, &mut r); }
    let single = std::env::var("SINGLE").is_ok(); // one stroke, held `len` s
    if !single { e.push_event(0, Event::NoteOn { t: 0, key: KS_ROLL, vel: 0.2 }); }
    e.push_event(0, Event::NoteOn { t: 0, key: 60, vel });
    let (mut ol, mut or) = (vec![], vec![]);
    let nb = ((len + 4.0) * sr) as usize / blk;
    let off = (len * sr) as usize / blk;
    for b in 0..nb {
        if b == off {
            e.push_event(0, Event::NoteOff { t: 0, key: 60 });
            e.push_event(0, Event::NoteOff { t: 0, key: KS_ROLL });
        }
        // GLIDE=semitones: the pedal moves up by that much over the roll (as in the owner's 10 m passage)
        let g: f64 = std::env::var("GLIDE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let pn = note + g * ((b as f64) / (off as f64)).min(1.0);
        s.pedal_note = pn;
        if std::env::var("CRESC").is_ok() && b < off { e.push_event(0, Event::Cc { t: 0, cc: 11, value: (40.0 / 127.0 + (vel - 40.0 / 127.0) * b as f32 / off as f32).max(0.0) }); }
        e.process(&s, &[pn], &[0.0], &mut l, &mut r);
        ol.extend(l.iter().map(|&x| x as f64));
        or.extend(r.iter().map(|&x| x as f64));
    }
    timpani_core::wav::write_stereo(&a[4], &ol, &or, sr as u32, Some(1.0)).unwrap();
}
