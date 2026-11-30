//! Clicks in fast single notes (owner 2026-11-26: "16分音符の連打のところで、時々カチカチなる…かなり大きなクリック音").
//! Renders 16th notes through Instrument (as the plugin, one sample per call so the contact force can be logged)
//! and reports, per note: the number of separate contact episodes (a mallet that touches the head again = chatter),
//! and the > 4 kHz level of 0.5 ms frames re the median of the note (a click stands out).
//!   cargo run --release --bin click_test [-- bpm vel(0..1) seconds]
use timpani_core::instrument::*;
use timpani_core::*;
fn roll(cc11: f32, secs: f64) {
    // owner: "カチカチ言ってるの、トレモロの途中だ" — a momentary roll; strokes found from strike_count
    let sr = 48000.0; let n = (secs * sr) as usize;
    let mut inst = Instrument::new(Drum::new(DrumParams::drum_26(), sr));
    let s = Settings::default();
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let mut force = vec![0f64; n]; let mut strokes = vec![];
    inst.push_event(Event::Cc { t: 0, cc: 11, value: cc11 / 127.0 });
    for t in 0..n {
        if t == 4800 { inst.push_event(Event::NoteOn { t: 0, key: KS_ROLL, vel: 0.2 }); inst.push_event(Event::NoteOn { t: 0, key: 48, vel: cc11 / 127.0 }); }
        if t == n - 9600 { inst.push_event(Event::NoteOff { t: 0, key: 48 }); inst.push_event(Event::NoteOff { t: 0, key: KS_ROLL }); }
        let c0 = inst.drum.strike_count();
        inst.process(&s, &mut l[t..t + 1], &mut r[t..t + 1]);
        if inst.drum.strike_count() != c0 { strokes.push(t); }
        force[t] = inst.drum.last_force;
    }
    let x: Vec<f64> = l.iter().map(|&v| v as f64).collect();
    let mut h = x.clone(); for _ in 0..3 { let p = h.clone(); for i in 1..n { h[i] = p[i] - p[i - 1]; } }
    let fr = 24; let nf = n / fr;
    let e: Vec<f64> = (0..nf).map(|k| 10.0 * ((h[k * fr..(k + 1) * fr].iter().map(|v| v * v).sum::<f64>() / fr as f64) + 1e-30).log10()).collect();
    // local outliers: a 0.5 ms frame > 8 dB above the median of the 20 ms around it
    let mut clicks = vec![];
    for k in 20..nf.saturating_sub(20) { let mut w: Vec<f64> = e[k - 20..k + 20].to_vec(); w.sort_by(|a, b| a.partial_cmp(b).unwrap()); if e[k] - w[20] > 8.0 && e[k] >= e[k - 1] && e[k] >= e[k + 1] { clicks.push((k * fr, e[k] - w[20])); } }
    let rate = strokes.len() as f64 / ((n - 9600 - 4800) as f64 / sr);
    println!("roll CC11 {cc11}: {} strokes ({rate:.1}/s); frames > 8 dB above their 20 ms neighbourhood: {}", strokes.len(), clicks.len());
    for &(t, d) in clicks.iter().take(12) {
        let near = strokes.iter().map(|&s| t as i64 - s as i64).filter(|d| *d >= 0).min().unwrap_or(-1);
        let eps = { let mut c = 0; let mut on = false; for i in t.saturating_sub(2400)..t { let o = force[i] > 0.0; if o && !on { c += 1; } on = o; } c };
        println!("   {:.4} s  +{d:.1} dB   {:.2} ms after the last stroke, contact episodes in the 50 ms before: {eps}", t as f64 / sr, near as f64 / sr * 1e3);
    }
    let rf: Vec<f64> = r.iter().map(|&v| v as f64).collect();
    std::fs::create_dir_all("out/proto").ok(); wav::write_stereo(&format!("out/proto/click_roll{cc11}.wav"), &x, &rf, sr as u32, Some(1.0)).unwrap();
}

fn roll_cpu(cc11: f32, cc19: Option<f32>) {
    // processing time per 64-sample block during a roll, as in the plugin
    let sr = 48000.0; let n = (4.0 * sr) as usize; let blk = 64;
    let mut inst = Instrument::new(Drum::new(DrumParams::drum_26(), sr));
    let s = Settings::default();
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    inst.push_event(Event::Cc { t: 0, cc: 11, value: cc11 / 127.0 });
    if let Some(c) = cc19 { inst.push_event(Event::Cc { t: 0, cc: 19, value: c / 127.0 }); }
    let mut fr = vec![]; let mut pos = 0;
    while pos < n {
        if pos == 4800 / blk * blk { inst.push_event(Event::NoteOn { t: 0, key: KS_ROLL, vel: 0.2 }); inst.push_event(Event::NoteOn { t: 0, key: 48, vel: cc11 / 127.0 }); }
        let t0 = std::time::Instant::now();
        inst.process(&s, &mut l[pos..pos + blk], &mut r[pos..pos + blk]);
        fr.push(t0.elapsed().as_secs_f64() / (blk as f64 / sr)); pos += blk;
    }
    let mut v = fr.clone(); v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("roll CC11 {cc11} CC19 {:?}: 64-sample blocks: median {:.0}%, 90th {:.0}%, 95th {:.0}%, 99th {:.0}%, worst {:.0}% of real time, blocks over 100%: {}",
        cc19, v[v.len() / 2] * 100.0, v[v.len() * 90 / 100] * 100.0, v[v.len() * 95 / 100] * 100.0, v[v.len() * 99 / 100] * 100.0, v[v.len() - 1] * 100.0, v.iter().filter(|&&x| x > 1.0).count());
}

fn main() {
    if std::env::args().any(|a| a == "--roll-cpu") {
        for &(c, s) in &[(60.0, None), (100.0, None), (120.0, None), (100.0, Some(127.0)), (120.0, Some(127.0))] { roll_cpu(c, s); }
        return;
    }
    if let Some(i) = std::env::args().position(|a| a == "--roll") {
        let v: f32 = std::env::args().nth(i + 1).and_then(|x| x.parse().ok()).unwrap_or(90.0);
        roll(v, 4.0); return;
    }
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|v| v.parse().ok()).collect();
    let bpm = *a.first().unwrap_or(&120.0); let vel = *a.get(1).unwrap_or(&0.75) as f32; let secs = *a.get(2).unwrap_or(&3.0);
    let sr = 48000.0; let step = (60.0 / bpm / 4.0 * sr) as usize; let n = (secs * sr) as usize;
    let mut inst = Instrument::new(Drum::new(DrumParams::drum_26(), sr));
    let s = Settings::default();
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let mut force = vec![0f64; n];
    let notes: Vec<usize> = (0..).map(|k| 4800 + k * step).take_while(|&t| t + step < n).collect();
    for t in 0..n {
        if let Some(_) = notes.iter().position(|&x| x == t) { inst.push_event(Event::NoteOn { t: 0, key: 48, vel }); }
        if notes.iter().any(|&x| x + step / 2 == t) { inst.push_event(Event::NoteOff { t: 0, key: 48 }); }
        inst.process(&s, &mut l[t..t + 1], &mut r[t..t + 1]);
        force[t] = inst.drum.last_force;
    }
    // > 4 kHz by a 4th-order-ish difference filter (repeated first differences), 0.5 ms frames
    let x: Vec<f64> = l.iter().map(|&v| v as f64).collect();
    let mut h = x.clone(); for _ in 0..3 { let p = h.clone(); for i in 1..n { h[i] = p[i] - p[i - 1]; } }
    let fr = 24; let nf = n / fr;
    let e: Vec<f64> = (0..nf).map(|k| 10.0 * ((h[k * fr..(k + 1) * fr].iter().map(|v| v * v).sum::<f64>() / fr as f64) + 1e-30).log10()).collect();
    let mut worst = (f64::MIN, 0usize);
    println!("{bpm} bpm 16ths, velocity {:.0}: note | contact episodes (start ms after note-on) | max > 4 kHz frame re note median dB @ ms", vel * 127.0);
    for (k, &t0) in notes.iter().enumerate() {
        let t1 = (t0 + step).min(n);
        let mut eps = vec![]; let mut on = false;
        for t in t0..t1 { let c = force[t] > 0.0; if c && !on { eps.push((t - t0) as f64 / sr * 1e3); } on = c; }
        let (f0, f1) = (t0 / fr, t1 / fr);
        let mut es: Vec<f64> = e[f0..f1].to_vec(); es.sort_by(|a, b| a.partial_cmp(b).unwrap()); let med = es[es.len() / 2];
        let (km, vm) = (f0..f1).map(|k| (k, e[k])).fold((0, f64::MIN), |m, x| if x.1 > m.1 { x } else { m });
        if vm - med > worst.0 { worst = (vm - med, k); }
        println!("  {k:3} | {:2} {:?} | {:+5.1} dB @ {:5.1} ms", eps.len(), eps.iter().map(|v| (v * 10.0).round() / 10.0).collect::<Vec<_>>(), vm - med, (km * fr - t0) as f64 / sr * 1e3);
    }
    println!("worst: note {} {:+.1} dB", worst.1, worst.0);
    // sporadic clicks: each note's largest > 4 kHz frame (absolute) re the median of those over all notes
    let pk: Vec<f64> = notes.iter().map(|&t0| { let (f0, f1) = (t0 / fr, ((t0 + step).min(n)) / fr); e[f0..f1].iter().cloned().fold(f64::MIN, f64::max) }).collect();
    let mut sp = pk.clone(); sp.sort_by(|a, b| a.partial_cmp(b).unwrap()); let m = sp[sp.len() / 2];
    let out: Vec<String> = pk.iter().enumerate().filter(|(_, &v)| v - m > 6.0).map(|(k, &v)| format!("note {k} {:+.1} dB", v - m)).collect();
    println!("outliers (> 6 dB above the notes' median > 4 kHz peak): {}", if out.is_empty() { "none".to_string() } else { out.join(", ") });
    let lf: Vec<f64> = x; let rf: Vec<f64> = r.iter().map(|&v| v as f64).collect();
    std::fs::create_dir_all("out/proto").ok(); wav::write_stereo("out/proto/click_test.wav", &lf, &rf, sr as u32, Some(1.0)).unwrap();
}
