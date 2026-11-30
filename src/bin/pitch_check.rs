//! Pedal value vs the pitch that sounds: one stroke per size at three pedal notes, through the Ensemble; writes
//! pitch_<size>_<note>.wav (close mic) into the directory given, to be measured by analysis/pitch_check.py.
use timpani_core::ensemble::*;
use timpani_core::instrument::*;
fn main() {
    let dir = std::env::args().nth(1).unwrap_or(".".into());
    let sr = 48000.0; let blk = 256;
    for &sz in &[32u32, 29, 26, 23, 20] {
        let (lo, hi) = size_range(sz);
        for &note in &[lo, (lo + hi) / 2, hi] {
            let mut e = Ensemble::new(EnsembleConfig::new(&[sz]), sr, blk);
            let mut s = Settings::default(); s.humanize = 0.0; s.pedal_note = note as f64;
            let (mut l, mut r) = (vec![0f32; blk], vec![0f32; blk]);
            for _ in 0..80 { e.process(&s, &[note as f64], &[0.0], &mut l, &mut r); }
            e.push_event(0, Event::NoteOn { t: 0, key: 60, vel: 0.6 });
            let mut out = vec![];
            for b in 0..(2.0 * sr) as usize / blk { if b == 10 { e.push_event(0, Event::NoteOff { t: 0, key: 60 }); } e.process(&s, &[note as f64], &[0.0], &mut l, &mut r); out.extend(l.iter().map(|&x| x as f64)); }
            println!("{sz}\" pedal {} ({note}) engine pitch {:.2} Hz, target {:.2} Hz", note_name(note as f64), e.inst[0].drum.pitch(), note_to_hz(note as f64));
            timpani_core::wav::write_stereo(&format!("{dir}/pitch_{sz}_{note}.wav"), &out, &out, sr as u32, None).unwrap();
        }
    }
}
