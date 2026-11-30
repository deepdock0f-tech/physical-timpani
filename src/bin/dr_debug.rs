//! Dynamic range: peak of single strokes through Instrument (humanize 0), natural and 40 dB.
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let sr = 48000.0;
    for &dr in &[0.0, 40.0] { for &v in &[1.0f32 / 127.0, 0.3, 1.0] {
        let mut pp = DrumParams::drum_26(); if std::env::var("NOPUMP").is_ok() { pp.pump_k = 0.0; } if std::env::var("NOBERGER").is_ok() { pp.nonlinear = false; } if std::env::var("NONOISE").is_ok() { pp.contact_noise = 0.0; } let mut i = Instrument::new(Drum::new(pp, sr));
        let mut s = Settings::default(); s.dyn_range_db = dr; s.humanize = 0.0;
        i.push_event(Event::NoteOn { t: 0, key: 48, vel: v });
        let (mut l, mut r) = (vec![0f32; 256], vec![0f32; 256]); let mut pk = 0f32;
        for _ in 0..80 { i.process(&s, &mut l, &mut r); pk = pk.max(l.iter().fold(0f32, |a, &b| a.max(b.abs()))); }
        println!("dr {dr} vel {:.0}: peak {:.1} dB, gain asked {:.1} dB", v * 127.0, 20.0 * (pk as f64).log10(), 20.0 * dyn_range_gain(v as f64, dr).log10());
    } }
}
