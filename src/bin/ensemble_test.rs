//! Routing tests of the multi-drum layer (src/ensemble.rs, owner's spec 2026-11-27). All must PASS.
use timpani_core::ensemble::*;
use timpani_core::instrument::*;
fn check(name: &str, ok: bool, d: String) { println!("[{}] {name} — {d}", if ok { "PASS" } else { "FAIL" }); if !ok { std::process::exit(1); } }
fn on(key: u8, vel: f32) -> Event { Event::NoteOn { t: 0, key, vel } }
fn off(key: u8) -> Event { Event::NoteOff { t: 0, key } }
fn main() {
    let sr = 48000.0; let blk = 256;
    let cfg = EnsembleConfig::new(&[32, 29, 26, 23]);
    let r: Vec<String> = cfg.slots.iter().map(|s| format!("{}\" {}–{} ch{}", s.size_in, note_name(s.lo as f64), note_name(s.hi as f64), s.channel + 1)).collect();
    check("default ranges split overlaps in the middle, no gaps", cfg.slots.windows(2).all(|w| w[1].lo == w[0].hi + 1 || w[1].lo > w[0].hi), r.join(", "));
    let mut e = Ensemble::new(cfg.clone(), sr, blk);
    let s = Settings::default();
    let pedals = [40.0, 44.0, 48.0, 52.0]; let pans = [-0.8, -0.3, 0.3, 0.8];
    let (mut l, mut rr) = (vec![0f32; blk], vec![0f32; blk]);
    let run = |e: &mut Ensemble, l: &mut Vec<f32>, rr: &mut Vec<f32>, blocks: usize| { for _ in 0..blocks { e.process(&s, &pedals, &pans, l, rr); } };
    run(&mut e, &mut l, &mut rr, 4);
    let strokes = |e: &Ensemble| e.inst.iter().map(|i| i.strokes).collect::<Vec<_>>();
    // routing by Low–High on any channel (owner 2026-11-27): B2 (47) is in the 29"'s range G#2–B2, sent on channel 1
    e.push_event(0, on(47, 0.8)); run(&mut e, &mut l, &mut rr, 2); e.push_event(0, off(47)); run(&mut e, &mut l, &mut rr, 1);
    check("a key in drum 2's range strikes only drum 2, whatever the channel", strokes(&e) == vec![0, 1, 0, 0], format!("{:?}", strokes(&e)));
    let pitch: Vec<String> = e.inst.iter().map(|i| format!("{:.1}", i.drum.pitch())).collect();
    check("each drum follows its own pedal", (e.inst[1].drum.pitch() - note_to_hz(44.0)).abs() < 0.5 && (e.inst[3].drum.pitch() - note_to_hz(52.0)).abs() < 0.5, pitch.join(" "));
    e.push_event(15, on(56, 0.8)); run(&mut e, &mut l, &mut rr, 2); e.push_event(15, off(56)); run(&mut e, &mut l, &mut rr, 1);
    check("combined channel: G#3 goes to the 23\" (its range)", strokes(&e) == vec![0, 1, 0, 1], format!("{:?}", strokes(&e)));
    e.push_event(15, on(36, 0.8)); run(&mut e, &mut l, &mut rr, 2); e.push_event(15, off(36)); run(&mut e, &mut l, &mut rr, 1);
    check("combined channel: C2 (below every range) goes to the nearest, the 32\"", strokes(&e) == vec![1, 1, 0, 1], format!("{:?}", strokes(&e)));
    e.push_event(3, on(KS_WOOD, 0.8)); e.push_event(3, off(KS_WOOD)); e.push_event(0, on(40, 0.8)); run(&mut e, &mut l, &mut rr, 2); e.push_event(0, off(40));
    e.push_event(2, on(49, 0.8)); run(&mut e, &mut l, &mut rr, 2); e.push_event(2, off(49));
    run(&mut e, &mut l, &mut rr, 1);
    check("keyswitch from any channel switches every drum", strokes(&e) == vec![2, 1, 1, 1], format!("{:?}", strokes(&e)));
    // roll: the roll keyswitch is common; a held note in drum 2's range rolls that drum only
    let before = strokes(&e);
    e.push_event(4, on(KS_ROLL, 0.2)); e.push_event(0, on(46, 0.7));
    run(&mut e, &mut l, &mut rr, (0.5 * sr) as usize / blk); e.push_event(0, off(46)); e.push_event(4, off(KS_ROLL)); run(&mut e, &mut l, &mut rr, 2);
    let after = strokes(&e);
    check("roll keyswitch is common, the roll plays on drum 2 only", after[1] - before[1] >= 4 && after[0] == before[0] && after[2] == before[2] && after[3] == before[3], format!("{:?} -> {:?}", before, after));
    // pan: a hit on drum 1 (pan −0.8) is louder on the left
    let mut e2 = Ensemble::new(cfg.clone(), sr, blk);
    e2.push_event(0, on(40, 0.9));
    let (mut el, mut er) = (0f64, 0f64);
    for _ in 0..40 { e2.process(&s, &pedals, &pans, &mut l, &mut rr); el += l.iter().map(|x| (*x as f64).powi(2)).sum::<f64>(); er += rr.iter().map(|x| (*x as f64).powi(2)).sum::<f64>(); }
    check("pan: drum 1 at −0.8 sounds on the left", el > 4.0 * er, format!("L/R energy {:.1} dB", 10.0 * (el / er).log10()));
    // threads: the same output as rendering one after another, and the block time with 5 drums rolling
    let cfg5 = EnsembleConfig::new(&[32, 29, 26, 23, 20]);
    let p5 = [40.0, 44.0, 48.0, 52.0, 56.0]; let pan5 = [-0.8, -0.4, 0.0, 0.4, 0.8];
    let mut serial = Ensemble::new(cfg5.clone(), sr, 64); let mut par = Ensemble::new(cfg5.clone(), sr, 64); par.enable_threads();
    let (mut a_l, mut a_r, mut b_l, mut b_r) = (vec![0f32; 64], vec![0f32; 64], vec![0f32; 64], vec![0f32; 64]);
    for e in [&mut serial, &mut par] { e.push_event(0, on(KS_ROLL, 0.2)); for k in 0..5 { e.push_event(k as u8, on(cfg5.slots[k].lo, 0.85)); } }
    let (mut maxdiff, mut ts, mut tp) = (0f32, vec![], vec![]);
    let nb = (2.0 * sr) as usize / 64;
    let mut out_s = vec![0f32; nb * 128];
    for b in 0..nb {
        let t0 = std::time::Instant::now(); serial.process(&s, &p5, &pan5, &mut a_l, &mut a_r); ts.push(t0.elapsed().as_secs_f64() / (64.0 / sr));
        out_s[b * 128..b * 128 + 64].copy_from_slice(&a_l); out_s[b * 128 + 64..b * 128 + 128].copy_from_slice(&a_r);
    }
    for b in 0..nb {
        let t0 = std::time::Instant::now(); par.process(&s, &p5, &pan5, &mut b_l, &mut b_r); tp.push(t0.elapsed().as_secs_f64() / (64.0 / sr));
        for t in 0..64 { maxdiff = maxdiff.max((out_s[b * 128 + t] - b_l[t]).abs()).max((out_s[b * 128 + 64 + t] - b_r[t]).abs()); }
    }
    check("threads give the same output as one after another", maxdiff == 0.0, format!("largest difference {maxdiff:e}"));
    let pct = |v: &mut Vec<f64>, q: f64| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[((v.len() - 1) as f64 * q) as usize] * 100.0 };
    let (s50, s99, p50, p99) = (pct(&mut ts.clone(), 0.5), pct(&mut ts.clone(), 0.995), pct(&mut tp.clone(), 0.5), pct(&mut tp.clone(), 0.995));
    println!("       5 drums rolling, 64-sample blocks (% of real time): one after another median {s50:.0} / 99.5th {s99:.0}; threads median {p50:.0} / 99.5th {p99:.0}");
    // SKIP_CPU=1: report only (when the Mac is busy, e.g. REAPER running)
    if std::env::var("SKIP_CPU").is_ok() { println!("[----] threads real-time check skipped: {p99:.0} %"); } else {
    check("threads: 5 rolling drums stay inside real time (99.5th percentile < 80 %)", p99 < 80.0, format!("{p99:.0} %")); }
    // early reflections (Distance): nothing at the close microphone; at 6 m the first reflection (the floor) comes
    // a few ms after the direct sound, and a drum panned right gets different reflections left and right
    let er = |dist: f64, off: bool, pan: f64| {
        let mut e = Ensemble::new(EnsembleConfig::new(&[26]), sr, blk); e.er_off = off;
        let mut s = Settings::default(); s.distance_m = dist; s.humanize = 0.0; s.distance_level = true; // no loudness normalisation: the direct sound stays as it is
        e.push_event(0, on(60, 0.8));
        let (mut l, mut r) = (vec![0f32; blk], vec![0f32; blk]); let (mut ol, mut or) = (vec![], vec![]);
        for _ in 0..(0.3 * sr) as usize / blk { e.process(&s, &[46.0], &[pan], &mut l, &mut r); ol.extend_from_slice(&l); or.extend_from_slice(&r); }
        (ol, or)
    };
    let (c_on, _) = er(0.0, false, 0.0); let (c_off, _) = er(0.0, true, 0.0);
    check("close microphone: no reflections", c_on == c_off, String::new());
    let (f_on, f_on_r) = er(6.0, false, 0.5); let (f_off, _) = er(6.0, true, 0.5);
    let onset = f_off.iter().position(|x| x.abs() > 1e-4).unwrap_or(0);
    let first = f_on.iter().zip(&f_off).position(|(a, b)| (a - b).abs() > 1e-7).unwrap_or(0);
    let e_dir: f64 = f_off.iter().map(|&x| (x as f64).powi(2)).sum(); let e_ref: f64 = f_on.iter().zip(&f_off).map(|(a, b)| ((a - b) as f64).powi(2)).sum();
    let ms = (first as f64 - onset as f64) / sr * 1000.0;
    let mut im = [(0.0, 0.0, 0.0); room::MAX_IMAGES];
    let ni = room::images(0.5 * PAN_TO_X, 6.0, -0.5 * room::MIC_SPACING, &mut im);
    let geo = 10.0 * im[..ni].iter().map(|x| x.1 * x.1).sum::<f64>().log10();
    check("6 m: reflections start a few ms after the direct sound; their summed energy (Σ g²) within ±6 dB of the direct",
        ms > 0.5 && ms < 10.0 && geo.abs() < 6.0,
        format!("first reflection {ms:.1} ms after the onset, Σ g² {geo:.1} dB ({ni} images), measured on the sustained tone {:.1} dB", 10.0 * (e_ref / e_dir).log10()));
    let lr: f64 = f_on.iter().zip(&f_on_r).map(|(a, b)| ((a - b) as f64).abs()).sum();
    check("6 m, drum panned: left and right differ", lr > 0.0, String::new());
    // pan layout and distance (owner 2026-11-27): German = small drums to the right (from the audience), American = left;
    // the spread of the set narrows with distance
    let mut lay = [0.0; 4];
    layout_positions(&[32, 29, 26, 23], true, &mut lay);
    check("German layout: 32\" leftmost, 23\" rightmost, centred", lay[0] < lay[1] && lay[1] < lay[2] && lay[2] < lay[3] && (lay[0] + lay[3]).abs() < 0.05, format!("{lay:.2?}"));
    // on the arc (owner 2026-11-30): the outer pairs are closer side to side than the middle pair
    check("arc layout: 1–2 and 3–4 closer than 2–3", (lay[1] - lay[0]) < (lay[2] - lay[1]) && (lay[3] - lay[2]) < (lay[2] - lay[1]),
        format!("gaps {:.2} {:.2} {:.2} m", (lay[1] - lay[0]) * PAN_TO_X, (lay[2] - lay[1]) * PAN_TO_X, (lay[3] - lay[2]) * PAN_TO_X));
    let mut am = [0.0; 4]; layout_positions(&[32, 29, 26, 23], false, &mut am);
    check("American layout mirrors the German one", (0..4).all(|k| (am[k] + lay[k]).abs() < 1e-9), format!("{am:.2?}"));
    let (near, far) = (direct_pan(lay[3], 0.0), direct_pan(lay[3], 10.0));
    check("the outer drum's pan is wide at the close microphone and narrow at 10 m", near > 0.6 && far < 0.2 && far > 0.0, format!("close {near:.2}, 10 m {far:.2}"));
    println!("\nall ensemble tests passed");
}
