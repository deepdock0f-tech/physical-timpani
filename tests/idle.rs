//! Rest: a drum that has died away stops computing, and starts again exactly as if it had gone on (docs/DEVLOG.md 2026-12-23).
use timpani_core::ensemble::*;
use timpani_core::instrument::*;
use timpani_core::REST_LEVEL;

const SR: f64 = 48000.0;
const BLK: usize = 256;
fn on(key: u8, vel: f32) -> Event { Event::NoteOn { t: 0, key, vel } }
fn off(key: u8) -> Event { Event::NoteOff { t: 0, key } }
fn ens(sizes: &[u32]) -> Ensemble { Ensemble::new(EnsembleConfig::new(sizes), SR, BLK) }
/// Render; the last `keep` samples of the left channel, and the largest |sample|.
fn run(e: &mut Ensemble, s: &Settings, pedals: &[f64], secs: f64) -> (Vec<f32>, f32) {
    let (mut l, mut r) = ([0f32; BLK], [0f32; BLK]); let mut out = vec![]; let mut pk = 0f32;
    let pans = [-0.2, 0.1, 0.2, 0.3, 0.4];
    for _ in 0..(secs * SR) as usize / BLK {
        e.process(s, pedals, &pans[..e.inst.len()], &mut l, &mut r); out.extend(l);
        for x in l.iter().chain(&r) { pk = pk.max(x.abs()); }
    }
    (out, pk)
}
/// Blocks until everything is idle (at most `max` s): (time, peak of the last block that was not idle)
fn until_idle(e: &mut Ensemble, s: &Settings, pedals: &[f64], max: f64) -> (f64, f32) {
    let mut t = 0.0; let mut last = 0f32;
    while !e.is_idle() { let (_, p) = run(e, s, pedals, BLK as f64 / SR); last = p; t += BLK as f64 / SR; assert!(t < max, "still sounding after {max} s"); }
    (t, last)
}

#[test]
fn a_drum_that_was_never_played_is_idle() {
    let mut e = ens(&[29, 26]);
    assert!(e.is_idle());
    let (_, pk) = run(&mut e, &Settings { distance_m: 8.0, ..Settings::default() }, &[44.0, 48.0], 0.2);
    assert!(pk == 0.0 && e.is_idle());
}

#[test]
fn it_rests_after_a_stroke_and_the_cut_is_inaudible() {
    for (dist, size) in [(0.0, 26), (8.0, 23)] {
        let s = Settings { distance_m: dist, ..Settings::default() };
        let mut e = ens(&[size]);
        e.push_event(0, on(50, 1.0)); let (_, pk) = run(&mut e, &s, &[50.0], 0.5); e.push_event(0, off(50));
        let (t, last) = until_idle(&mut e, &s, &[50.0], 40.0);
        println!("{size}\", {dist} m: at rest {t:.1} s after the stroke, last block {last:.1e}");
        assert!(pk > 0.05 && t > 3.0);
        assert!((last as f64) < 10.0 * REST_LEVEL, "cut at {last:e}");
        // and it sounds again, with nothing left over in the delay lines
        assert!(run(&mut e, &s, &[50.0], 0.2).1 == 0.0);
        e.push_event(0, on(50, 1.0));
        let (_, again) = run(&mut e, &s, &[50.0], 0.5);
        assert!(again > 0.5 * pk && again < 2.0 * pk, "{pk} then {again}");
    }
}

/// The reflections still on their way when the drum itself has come to rest are played to the end.
#[test]
fn reflections_ring_out_and_none_are_left_for_the_next_stroke() {
    let s = Settings { distance_m: 8.0, humanize: 0.0, ..Settings::default() };
    let mut b = ens(&[26]);
    // struck and cut off dead (as a rest right after a loud sound would be), then left until its reflections are over
    b.push_event(0, on(50, 1.0)); b.push_event(0, off(50)); run(&mut b, &s, &[50.0], 0.3);
    b.inst[0].drum.silence();
    assert!(!b.is_idle());
    let (_, pk) = run(&mut b, &s, &[50.0], 0.05);
    assert!(pk > 1e-4, "the reflections were cut ({pk:e})");
    let (t, _) = until_idle(&mut b, &s, &[50.0], 1.0);
    println!("reflections over after {t:.2} s more");
    assert!(run(&mut b, &s, &[50.0], 0.1).1 == 0.0);
}

/// Pedal, cloth, hand and distance moved during the rest: the next stroke is the same as on a drum that never rested.
#[test]
fn controls_moved_during_the_rest_count_for_the_next_stroke() {
    let s0 = Settings { distance_m: 0.0, humanize: 0.0, hand: 1.0, pedal_glide_s: 0.3, ..Settings::default() };
    let s1 = Settings { distance_m: 5.0, cloth: 0.4, hand_mute: 0.3, ..s0 };
    for wait in [0.05, 2.0] { // while the pedal still glides, and long after
        let mut out = vec![];
        for played in [false, true] {
            let mut e = ens(&[26]);
            run(&mut e, &s0, &[46.0], 0.1);
            // `played`: kept awake by a stroke so weak that it is far below the one compared
            if played { e.push_event(0, on(50, 1.0 / 127.0)); e.push_event(0, off(50)); }
            run(&mut e, &s0, &[46.0], 0.2);
            assert_eq!(e.is_idle(), !played);
            run(&mut e, &s1, &[52.0], wait);
            e.push_event(0, on(50, 0.9));
            let (y, _) = run(&mut e, &s1, &[52.0], 0.6);
            out.push((y, e.inst[0].drum.pitch()));
        }
        let (e2, d2) = out[0].0.iter().zip(&out[1].0).fold((0f64, 0f64), |(e, d), (a, b)| (e + (*a as f64).powi(2), d + (*a as f64 - *b as f64).powi(2)));
        let db = 10.0 * (d2 / e2).log10();
        println!("struck {wait} s after the change: pitch {:.4} / {:.4} Hz, difference {db:.1} dB", out[0].1, out[1].1);
        assert!((out[0].1 - out[1].1).abs() < 1e-9);
        assert!(db < -30.0);
    }
}

#[test]
fn a_roll_never_rests_and_controllers_alone_do_not_wake() {
    let s = Settings { distance_m: 8.0, hand_mute: 1.0, ..Settings::default() };
    let mut e = ens(&[26, 23]);
    e.push_event(0, on(KS_ROLL, 0.8)); e.push_event(0, on(50, 0.3));
    for _ in 0..(3.0 * SR) as usize / BLK { run(&mut e, &s, &[48.0, 52.0], BLK as f64 / SR); assert!(!e.is_idle()); }
    assert!(e.inst[1].strokes == 0 && e.inst[1].drum.is_resting());
    let mut e = ens(&[26, 23]);
    for v in 0..100 {
        e.push_event(0, Event::Cc { t: 0, cc: 11, value: v as f32 / 127.0 });
        assert!(run(&mut e, &s, &[48.0, 52.0], BLK as f64 / SR).1 == 0.0 && e.is_idle());
    }
}

/// Some drums at rest, some not: worker threads give the same output as one after another.
#[test]
fn threads_with_resting_drums() {
    let s = Settings { distance_m: 3.0, ..Settings::default() };
    let p = [40.0, 44.0, 48.0, 52.0];
    let (mut a, mut b) = (ens(&[32, 29, 26, 23]), ens(&[32, 29, 26, 23])); b.enable_threads();
    for keys in [&[52u8][..], &[44, 52], &[], &[40, 44, 47, 52]] {
        for e in [&mut a, &mut b] { for &k in keys { e.push_event(0, on(k, 0.8)); e.push_event(0, off(k)); } }
        assert_eq!(run(&mut a, &s, &p, 0.3).0, run(&mut b, &s, &p, 0.3).0);
    }
    for i in [&mut a, &mut b] { i.inst[1].drum.silence(); }
    assert_eq!(run(&mut a, &s, &p, 0.3).0, run(&mut b, &s, &p, 0.3).0);
}
