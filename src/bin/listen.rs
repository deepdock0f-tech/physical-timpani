//! Listening set of the CURRENT default sound (no parameter changes), for the owner's
//! basic sound check. Writes out/listen/*.wav at the engine's own output level
//! (OUT_GAIN, no normalisation), so loudness differences between velocities are kept.
//!
//! Pitch: A#2 tuned to the close-mic reference "A#_Mall_cls" ((1,1) measured 114.83 Hz,
//! about 26 cent below A#2), so the two can be compared directly.
//! usage: cargo run --release --bin listen
use timpani_core::instrument::*;
use timpani_core::*;

const SR: f64 = 48000.0;
/// (1,1) of the reference A# recordings, as a fractional MIDI note.
fn ref_a_sharp() -> f64 { 69.0 + 12.0 * (114.83f64 / 440.0).log2() }

enum Ev { On(f64, u8, f32), Off(f64, u8), Cc(f64, u8, f32), Pedal(f64, f64) }

fn render(name: &str, secs: f64, s0: Settings, evs: &[Ev]) {
    let mut inst = Instrument::new(Drum::new(DrumParams::drum_26(), SR));
    let mut s = s0;
    let n = (secs * SR) as usize;
    let blk = 64;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let at = |t: f64| (t * SR) as usize;
    let mut pos = 0;
    while pos < n {
        let len = blk.min(n - pos);
        for e in evs {
            let (t, ev) = match *e {
                Ev::On(t, key, vel) => (t, Some(Event::NoteOn { t: 0, key, vel })),
                Ev::Off(t, key) => (t, Some(Event::NoteOff { t: 0, key })),
                Ev::Cc(t, cc, value) => (t, Some(Event::Cc { t: 0, cc, value })),
                Ev::Pedal(t, note) => { if at(t) >= pos && at(t) < pos + len { s.pedal_note = note; } (t, None) }
            };
            let i = at(t);
            if let Some(mut ev) = ev {
                if i >= pos && i < pos + len {
                    let off = (i - pos) as u32;
                    match &mut ev { Event::NoteOn { t, .. } | Event::NoteOff { t, .. } | Event::Cc { t, .. } => *t = off }
                    inst.push_event(ev);
                }
            }
        }
        inst.process(&s, &mut l[pos..pos + len], &mut r[pos..pos + len]);
        pos += len;
    }
    let lf: Vec<f64> = l.iter().map(|&x| x as f64).collect();
    let rf: Vec<f64> = r.iter().map(|&x| x as f64).collect();
    let peak = lf.iter().chain(rf.iter()).fold(0f64, |a, &b| a.max(b.abs()));
    wav::write_stereo(&format!("out/listen/{name}.wav"), &lf, &rf, SR as u32, Some(1.0)).unwrap();
    println!("{name:<40} {secs:5.1} s  peak {:6.1} dBFS", 20.0 * peak.max(1e-12).log10());
}

fn main() {
    std::fs::create_dir_all("out/listen/single").unwrap();
    let a = ref_a_sharp();
    let base = || { let mut s = Settings::default(); s.pedal_note = a; s.humanize = 0.0; s };
    let dyns: [(&str, f32); 5] = [("p", 0.45), ("mf", 0.60), ("f", 0.80), ("ff", 0.90), ("fff", 1.0)];

    // 1. Medium, p..fff, one strike every 5 s
    let mut ev = vec![Ev::Pedal(0.0, a)];
    for (k, (_, v)) in dyns.iter().enumerate() { let t = 0.5 + 5.0 * k as f64; ev.push(Ev::On(t, 60, *v)); ev.push(Ev::Off(t + 0.3, 60)); }
    render("1_medium_p-mf-f-ff-fff", 25.5, base(), &ev);

    // single files (for measure and for 1:1 comparison with the recordings)
    for (d, v) in dyns {
        render(&format!("single/medium_{d}"), 6.0, base(), &[Ev::Pedal(0.0, a), Ev::On(0.1, 60, v), Ev::Off(0.4, 60)]);
    }

    // 2. mallets Soft / Medium / Hard / Wood at f, every 4 s
    let mut ev = vec![Ev::Pedal(0.0, a)];
    for (k, ks) in [KS_SOFT, KS_MEDIUM, KS_HARD, KS_WOOD].iter().enumerate() {
        let t = 0.5 + 4.0 * k as f64;
        ev.push(Ev::On(t - 0.1, *ks, 0.8)); ev.push(Ev::Off(t - 0.05, *ks));
        ev.push(Ev::On(t, 60, 0.8)); ev.push(Ev::Off(t + 0.3, 60));
    }
    render("2_mallets_soft-medium-hard-wood_f", 16.5, base(), &ev);

    // 3. roll: 8 s crescendo pp -> ff (CC11), then the keyswitch is released -> closing stroke
    let mut ev = vec![Ev::Pedal(0.0, a), Ev::Cc(0.0, 11, 25.0 / 127.0), Ev::On(0.4, KS_ROLL, 0.2), Ev::On(0.5, 60, 0.3)];
    for i in 0..=80 { let t = 0.5 + 0.1 * i as f64; ev.push(Ev::Cc(t, 11, (25.0 + 95.0 * i as f32 / 80.0) / 127.0)); }
    ev.push(Ev::Off(8.5, KS_ROLL)); ev.push(Ev::Off(9.0, 60));
    let mut s = base(); s.humanize = 0.35;
    render("3_roll_crescendo_then_stroke", 14.0, s, &ev);

    // 4. pitches across the 26" range (Medium mf), every 3.5 s: G#2, A#2, C3, D#3, G3
    let mut ev = vec![];
    for (k, n) in [44.0, 46.0, 48.0, 51.0, 55.0].iter().enumerate() {
        let t = 0.5 + 3.5 * k as f64;
        ev.push(Ev::Pedal(t - 0.4, *n)); ev.push(Ev::On(t, 60, 0.6)); ev.push(Ev::Off(t + 0.3, 60));
    }
    render("4_pitches_G#2-A#2-C3-D#3-G3_mf", 18.5, base(), &ev);

    println!("A#2 = MIDI {a:.2} (reference (1,1) 114.83 Hz)");
}
