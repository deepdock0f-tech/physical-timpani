//! Scripted MIDI tests for the instrument layer + demo renders.
use timpani_core::instrument::*;
use timpani_core::*;

const SR: f64 = 48000.0;
const BLOCK: usize = 256;
const LIMIT_ROLL_HF: f64 = -62.0; // v0.5.2: −68.9 dB; a guard against a large rise (it does not tell the v0.5.1 click apart by itself)

struct Run { inst: Instrument, l: Vec<f32>, r: Vec<f32> }
fn new_inst() -> Instrument {
    let mut i = Instrument::new(Drum::new(DrumParams::drum_26(), SR));
    i.stroke_log = Some(Vec::new());
    i
}
/// events: (time s, Event with t ignored)
fn run(mut inst: Instrument, secs: f64, s0: Settings, mut evs: Vec<(f64, Event)>, automation: &dyn Fn(f64, &mut Settings)) -> Run {
    evs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let mut k = 0; let mut pos = 0;
    while pos < n {
        let len = BLOCK.min(n - pos);
        let mut s = s0; automation(pos as f64 / SR, &mut s);
        while k < evs.len() && ((evs[k].0 * SR) as usize) < pos + len {
            let t = ((evs[k].0 * SR) as usize).saturating_sub(pos) as u32;
            let e = match evs[k].1 { Event::NoteOn { key, vel, .. } => Event::NoteOn { t, key, vel },
                Event::NoteOff { key, .. } => Event::NoteOff { t, key }, Event::Cc { cc, value, .. } => Event::Cc { t, cc, value } };
            inst.push_event(e); k += 1;
        }
        let (bl, br) = (&mut l[pos..pos + len], &mut r[pos..pos + len]);
        inst.process(&s, bl, br);
        pos += len;
    }
    Run { inst, l, r }
}
fn on(key: u8, vel: f32) -> Event { Event::NoteOn { t: 0, key, vel } }
fn off(key: u8) -> Event { Event::NoteOff { t: 0, key } }
fn cc(cc: u8, v: u8) -> Event { Event::Cc { t: 0, cc, value: v as f32 / 127.0 } }
fn none(_: f64, _: &mut Settings) {}
fn log(r: &Run) -> &Vec<(u64, f64, u8, MalletSel)> { r.inst.stroke_log.as_ref().unwrap() }
fn check(name: &str, ok: bool, detail: String) { println!("[{}] {} — {}", if ok { "PASS" } else { "FAIL" }, name, detail); if !ok { std::process::exit(1); } }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let st = Settings::default();

    // gain calibration
    let r = run(new_inst(), 1.0, Settings { mallet: MalletSel::Hard, ..st }, vec![(0.01, on(60, 1.0)), (0.5, off(60))], &none);
    let peak = r.l.iter().chain(r.r.iter()).fold(0f32, |a, &b| a.max(b.abs()));
    println!("raw peak, Hard vel 127 (OUT_GAIN={}): {:.4e}  -> OUT_GAIN for -6 dBFS = {:.4e}", OUT_GAIN, peak, OUT_GAIN * 0.5 / peak as f64);
    if args.get(1).map(|s| s == "gain").unwrap_or(false) { return; }

    // 1 pedal mode: any key -> same pitch
    let r = run(new_inst(), 0.6, Settings { pedal_note: 50.0, ..st }, vec![(0.01, on(40, 0.7)), (0.1, off(40)), (0.2, on(72, 0.7)), (0.3, off(72))], &none);
    let p = r.inst.drum.pitch();
    check("pedal mode: pitch from Pedal, keys ignored", (p - note_to_hz(50.0)).abs() < 0.01 && log(&r).len() == 2, format!("pitch {:.2} Hz (D3 = {:.2}), strokes {}", p, note_to_hz(50.0), log(&r).len()));

    // 2 simple mode: note number sets pitch
    let r = run(new_inst(), 0.3, Settings { mode: Mode::Simple, ..st }, vec![(0.01, on(48, 0.7)), (0.1, off(48))], &none);
    let p = r.inst.drum.pitch();
    check("simple mode: note sets pitch", (p - note_to_hz(48.0)).abs() < 0.01, format!("pitch {:.2} Hz (C3 = {:.2})", p, note_to_hz(48.0)));

    // 3 mallet keyswitches
    let r = run(new_inst(), 0.6, st, vec![(0.01, on(KS_WOOD, 0.8)), (0.02, off(KS_WOOD)), (0.05, on(60, 0.6)), (0.1, off(60)),
        (0.2, on(KS_SOFT, 0.8)), (0.21, off(KS_SOFT)), (0.3, on(60, 0.6)), (0.35, off(60))], &none);
    let ms: Vec<_> = log(&r).iter().map(|x| x.3).collect();
    check("mallet keyswitches", ms == vec![MalletSel::Wood, MalletSel::Soft], format!("{:?}", ms));

    // 4 single strike, no roll
    let r = run(new_inst(), 1.0, st, vec![(0.01, on(60, 0.8)), (0.9, off(60))], &none);
    check("single note = one stroke", log(&r).len() == 1, format!("strokes {}", log(&r).len()));

    // 5 momentary roll, CC11 per-stroke velocity, release mid-note -> closing stroke (+ accent CC26)
    let r = run(new_inst(), 2.0, st, vec![(0.0, cc(11, 70)), (0.0, cc(26, 127)), (0.01, on(KS_ROLL, 20.0 / 127.0)), (0.01, on(60, 1.0)),
        (1.0, off(KS_ROLL)), (1.8, off(60))], &none);
    let lg = log(&r);
    let first = lg[0].1; let mid = lg[3].1; let last = *lg.last().unwrap();
    check("roll: first stroke = note velocity", first > 0.85, format!("first vel {:.3} (note 1.0, ±humanize/left hand)", first));
    check("roll: later strokes = CC11", (mid * 127.0 - 70.0).abs() < 10.0, format!("4th stroke vel {:.1} (CC11 = 70)", mid * 127.0));
    let closing_ok = (last.0 as f64 / SR - 1.0).abs() < 0.01 && last.1 * 127.0 > 95.0;
    check("roll: keyswitch release mid-note -> closing stroke with accent", closing_ok, format!("last stroke at {:.3} s, vel {:.1} (70 + 40)", last.0 as f64 / SR, last.1 * 127.0));
    // the closing accent as a parameter: the same as CC26 (0 = CC26 64); a CC26 sent later wins
    let closing = |evs: Vec<(f64, Event)>, a: f64| {
        let mut e = vec![(0.0, cc(11, 70)), (0.01, on(KS_ROLL, 20.0 / 127.0)), (0.01, on(60, 1.0)), (0.5, off(KS_ROLL)), (0.6, off(60))]; e.extend(evs);
        log(&run(new_inst(), 0.7, Settings { accent: (64.0 + 63.0 * a / 40.0) / 127.0, ..st }, e, &none)).last().unwrap().1 * 127.0
    };
    let (up, zero, down, c64, won) = (closing(vec![], 40.0), closing(vec![], 0.0), closing(vec![], -40.0), closing(vec![(0.0, cc(26, 64))], 0.0), closing(vec![(0.2, cc(26, 64))], 40.0));
    check("closing accent parameter = CC26 (0 = 64), last writer wins", [(up, 110.0), (zero, 70.0), (down, 30.0), (c64, 70.0), (won, 70.0)].iter().all(|(a, b)| (a - b).abs() < 0.1),
        format!("+40 {up:.1}, 0 {zero:.1}, -40 {down:.1}, CC26 = 64 {c64:.1}, +40 then CC26 = 64 {won:.1}"));
    let after: usize = lg.iter().filter(|x| x.0 as f64 / SR > 1.01).count();
    check("roll: no strokes after closing stroke", after == 0, format!("{} strokes after 1.01 s; total {}", after, lg.len()));
    let rate = (lg.len() - 1) as f64 / 0.99;
    println!("       roll rate {:.1} strokes/s (auto, CC11=70 -> expected ~{:.1})", rate, 9.0 + 7.0 * 70.0 / 127.0);

    // 6 toggle roll: note end stops roll without closing stroke; toggle off returns to single strokes
    let r = run(new_inst(), 3.0, st, vec![(0.0, cc(11, 90)), (0.0, cc(19, 127)), (0.01, on(KS_ROLL, 1.0)), (0.02, off(KS_ROLL)),
        (0.05, on(60, 0.9)), (1.05, off(60)), (1.5, on(KS_ROLL, 1.0)), (1.51, off(KS_ROLL)), (1.6, on(60, 0.5)), (2.5, off(60))], &none);
    let lg = log(&r);
    let in_roll = lg.iter().filter(|x| (x.0 as f64 / SR) < 1.06).count();
    let after = lg.iter().filter(|x| (x.0 as f64 / SR) > 1.06).count();
    check("toggle roll + CC19 speed", in_roll > 20 && after == 1, format!("{} strokes in 1 s roll (CC19 = 127 -> 24/s), {} after toggle off", in_roll, after));

    // 6b CC19 = 0 returns the roll speed to automatic (owner 2026-11-29)
    let r = run(new_inst(), 2.0, st, vec![(0.0, cc(11, 90)), (0.0, cc(19, 127)), (0.0, cc(19, 0)), (0.01, on(KS_ROLL, 0.2)),
        (0.05, on(60, 0.9)), (1.05, off(60)), (1.05, off(KS_ROLL))], &none);
    let lg = log(&r);
    let rate = (lg.len() - 1) as f64 / 1.0;
    let want = 9.0 + 7.0 * 90.0 / 127.0;
    check("CC19 = 0 -> automatic roll speed", (rate - want).abs() < 2.0, format!("{rate:.1} strokes/s after CC19 127 then 0 (auto at CC11 90 ~{want:.1}, 127 would be 24)"));

    // 7 same-timestamp ordering: roll note ends, keyswitch off and single note all at t = 1.0
    let r = run(new_inst(), 2.0, st, vec![(0.0, cc(11, 60)), (0.01, on(KS_ROLL, 1.0)), (0.02, off(KS_ROLL)), (0.05, on(60, 0.8)),
        (1.0, off(60)), (1.0, on(KS_ROLL, 1.0)), (1.0, on(62, 0.9)), (1.0, off(KS_ROLL)), (1.9, off(62))], &none);
    let lg = log(&r);
    let after = lg.iter().filter(|x| (x.0 as f64 / SR) >= 0.999).count();
    check("same time: keyswitch processed before note", after == 1 && !r.inst.is_rolling(), format!("{} stroke(s) from t = 1.0", after));

    // 8 hand CC21
    let mut hands = vec![];
    for v in [10u8, 120, 64] {
        let r = run(new_inst(), 1.0, st, vec![(0.0, cc(21, v)), (0.0, cc(19, 60)), (0.01, on(KS_ROLL, 0.1)), (0.01, on(60, 0.7)), (0.9, off(60)), (0.9, off(KS_ROLL))], &none);
        let hs: Vec<u8> = log(&r).iter().take(6).map(|x| x.2).collect(); hands.push(hs);
    }
    check("hand CC21: low = left, high = right, middle = alternate", hands[0].iter().all(|&h| h == 1) && hands[1].iter().all(|&h| h == 0) && hands[2] == vec![0, 1, 0, 1, 0, 1],
        format!("{:?}", hands));

    // 9 roll keyswitch pressed during a held note starts the roll
    let r = run(new_inst(), 1.5, st, vec![(0.0, cc(11, 80)), (0.01, on(60, 0.9)), (0.5, on(KS_ROLL, 0.1)), (1.2, off(KS_ROLL)), (1.4, off(60))], &none);
    let lg = log(&r);
    check("roll switched on during held note", lg.len() > 5 && (lg[1].0 as f64 / SR - 0.5).abs() < 0.01, format!("strokes {}, second stroke at {:.3} s", lg.len(), lg[1].0 as f64 / SR));

    // 10 pedal automation: glide while ringing
    let r = run(new_inst(), 2.0, st, vec![(0.01, on(60, 0.8)), (0.5, off(60))], &|t, s: &mut Settings| { s.pedal_note = if t < 0.5 { 45.0 } else { 50.0 }; s.pedal_glide_s = 0.8; });
    let p = r.inst.drum.pitch();
    check("pedal automation reaches new pitch", (p - note_to_hz(50.0)).abs() < 0.05, format!("pitch {:.2} Hz after glide (target {:.2})", p, note_to_hz(50.0)));

    // 11 no clicks in rolls and fast single notes (owner 2026-11-26: "カチカチ言ってるの、トレモロの途中だ"): the largest
    //    |2nd difference| re its 10 ms RMS (a click stands out of the strike's own attack); also the processing time of
    //    the worst 64-sample block during a roll must stay well inside real time
    let click = |x: &[f32]| -> f64 {
        let d: Vec<f64> = (2..x.len()).map(|i| (x[i] as f64 - 2.0 * x[i - 1] as f64 + x[i - 2] as f64).abs()).collect();
        let w = 480; let mut acc = 0.0; let mut q = std::collections::VecDeque::new(); let mut worst = 0f64;
        for (i, &v) in d.iter().enumerate() { acc += v * v; q.push_back(v * v); if q.len() > w { acc -= q.pop_front().unwrap(); }
            if i >= w { let rms = (acc / w as f64).sqrt(); if rms > 1e-9 { worst = worst.max(d[i - w / 2] / rms); } } }
        worst
    };
    for &(c11, c19) in &[(70u8, None), (110, None), (100, Some(127u8))] {
        let mut ev = vec![(0.0, cc(11, c11)), (0.05, on(KS_ROLL, 0.2)), (0.05, on(48, c11 as f32 / 127.0)), (2.5, off(48)), (2.5, off(KS_ROLL))];
        if let Some(v) = c19 { ev.push((0.0, cc(19, v))); }
        let r = run(new_inst(), 3.0, st, ev, &none);
        let c = click(&r.l);
        check(&format!("roll CC11 {c11}{}: no click", c19.map(|v| format!(" CC19 {v}")).unwrap_or_default()), c < 8.0, format!("largest 2nd difference {c:.1} × its 10 ms RMS (limit 8)"));
    }
    {
        let mut ev = vec![]; for k in 0..24 { ev.push((0.05 + k as f64 * 0.125, on(48, 0.85))); ev.push((0.05 + k as f64 * 0.125 + 0.06, off(48))); }
        let r = run(new_inst(), 3.3, st, ev, &none);
        let c = click(&r.l);
        check("16th notes at 120 bpm: no click", c < 8.0, format!("largest 2nd difference {c:.1} × its 10 ms RMS (limit 8)"));
    }
    {
        // the high part of a loud fast roll (owner 2026-11-26, the clicks at 20–23 s of the test MIDI came from the local
        // stiffening reacting to the head's own swing): 3rd-difference share of the roll, limit set between v0.5.1 and v0.5.2
        let roll = run(new_inst(), 3.0, st, vec![(0.0, cc(11, 110)), (0.0, cc(19, 100)), (0.05, on(KS_ROLL, 0.2)), (0.05, on(48, 110.0 / 127.0)), (2.8, off(48)), (2.8, off(KS_ROLL))], &none);
        let x = &roll.l[(0.5 * SR) as usize..(2.5 * SR) as usize];
        let mut h: Vec<f64> = x.iter().map(|&v| v as f64).collect();
        for _ in 0..3 { for i in (1..h.len()).rev() { h[i] -= h[i - 1]; } }
        let sh = 10.0 * (h[3..].iter().map(|v| v * v).sum::<f64>() / x.iter().map(|&v| (v as f64).powi(2)).sum::<f64>()).log10();
        check("loud fast roll: high part (no clicks from the local stiffening)", sh < LIMIT_ROLL_HF, format!("{sh:.1} dB (limit {LIMIT_ROLL_HF})"));
    }
    {
        let mut inst = new_inst(); let s = st; let blk = 64; let n = (3.0 * SR) as usize;
        inst.push_event(cc(11, 110)); inst.push_event(cc(19, 127)); inst.push_event(on(KS_ROLL, 0.2)); inst.push_event(on(48, 110.0 / 127.0));
        let (mut l, mut rr) = (vec![0f32; blk], vec![0f32; blk]); let mut ts = vec![]; let mut pos = 0;
        while pos < n { let t0 = std::time::Instant::now(); inst.process(&s, &mut l, &mut rr); ts.push(t0.elapsed().as_secs_f64() / (blk as f64 / SR)); pos += blk; }
        ts.sort_by(|a, b| a.partial_cmp(b).unwrap());
        // 99.5th percentile: a single block stalled by the OS (seen once at 1178 %) is not the engine
        let p = ts[ts.len() * 995 / 1000];
        check("roll: 64-sample blocks under 80 % of real time (one core, 99.5th percentile)", p < 0.8, format!("99.5th percentile {:.0} %, worst {:.0} %", p * 100.0, ts[ts.len() - 1] * 100.0));
    }

    // 11b damp CC64 (owner 2026-11-27: 127 = ringing (default), 63 or below = damp): the ring dies much faster
    {
        let e = |r: &Run| -> f64 { r.l[(0.6 * SR) as usize..(1.0 * SR) as usize].iter().map(|x| (*x as f64).powi(2)).sum() };
        let free = run(new_inst(), 1.0, st, vec![(0.01, on(48, 0.8)), (0.3, off(48))], &none);
        let damped = run(new_inst(), 1.0, st, vec![(0.01, on(48, 0.8)), (0.3, off(48)), (0.4, cc(64, 0))], &none);
        let d = 10.0 * (e(&damped) / e(&free)).log10();
        check("damp CC64 ≤ 63 stops the ring", d < -10.0, format!("0.6–1.0 s energy {d:+.1} dB re undamped"));
        let twice = run(new_inst(), 1.0, st, vec![(0.01, cc(64, 63)), (0.03, cc(64, 64)), (0.05, on(48, 0.8)), (0.3, off(48))], &none);
        check("damp CC64 back to 64 = ringing again", (10.0 * (e(&twice) / e(&free)).log10()).abs() < 3.0, format!("{:+.1} dB re undamped", 10.0 * (e(&twice) / e(&free)).log10()));
    }

    // 11c dynamic range (owner 2026-11-27): 40 dB between velocity 1 and 127, fff unchanged, the sound of a stroke unchanged
    {
        // level = RMS of the stroke (0.4 s): since v0.7.8 the peak is the struck patch's sharp first arrival, which is not
        // what the ear calls loudness, so the dynamic-range table and this check use the RMS
        let pk = |r: &Run| (r.l.iter().map(|&b| (b as f64) * (b as f64)).sum::<f64>() / r.l.len() as f64).sqrt();
        let hf = |r: &Run| { let x: Vec<f64> = r.l[..(0.05 * SR) as usize].iter().map(|&v| v as f64).collect();
            let d: f64 = (1..x.len()).map(|i| (x[i] - x[i - 1]).powi(2)).sum(); let e: f64 = x.iter().map(|v| v * v).sum(); 10.0 * (d / e).log10() };
        let s40 = Settings { dyn_range_db: 40.0, ..st };
        let f_n = run(new_inst(), 0.4, st, vec![(0.01, on(48, 1.0))], &none); let f_d = run(new_inst(), 0.4, s40, vec![(0.01, on(48, 1.0))], &none);
        let p_n = run(new_inst(), 0.4, st, vec![(0.01, on(48, 1.0 / 127.0))], &none); let p_d = run(new_inst(), 0.4, s40, vec![(0.01, on(48, 1.0 / 127.0))], &none);
        let m_n = run(new_inst(), 0.4, st, vec![(0.01, on(48, 0.3))], &none); let m_d = run(new_inst(), 0.4, s40, vec![(0.01, on(48, 0.3))], &none);
        let range = 20.0 * (pk(&f_d) / pk(&p_d)).log10();
        check("dynamic range 40 dB: velocity 1 is 40 dB below 127", (range - 40.0).abs() < 1.0, format!("{range:.1} dB (natural {:.1})", 20.0 * (pk(&f_n) / pk(&p_n)).log10()));
        check("dynamic range: fff level unchanged", (20.0 * (pk(&f_d) / pk(&f_n)).log10()).abs() < 0.5, format!("{:+.2} dB", 20.0 * (pk(&f_d) / pk(&f_n)).log10()));
        check("dynamic range: the sound of a stroke is unchanged (high-band share)", (hf(&m_d) - hf(&m_n)).abs() < 0.5 && (hf(&p_d) - hf(&p_n)).abs() < 1.0,
            format!("vel 38 {:+.2} dB, vel 1 {:+.2} dB", hf(&m_d) - hf(&m_n), hf(&p_d) - hf(&p_n)));
    }

    // 11d distance (owner 2026-11-27): far away the level falls as 1/d when asked, and the sound stays stable
    {
        let pk = |r: &Run| r.l.iter().fold(0f32, |a, &b| a.max(b.abs())) as f64;
        let near = run(new_inst(), 0.6, st, vec![(0.01, on(48, 0.8))], &none);
        let far = run(new_inst(), 0.6, Settings { distance_m: 5.0, ..st }, vec![(0.01, on(48, 0.8))], &none);
        let far_l = run(new_inst(), 0.6, Settings { distance_m: 5.0, distance_level: true, ..st }, vec![(0.01, on(48, 0.8))], &none);
        let d = 20.0 * (pk(&far_l) / pk(&far)).log10();
        let z = timpani_core::DrumParams::drum_26().mic_z;
        check("distance 5 m with level: 1/d (re the close mic height mic_z)", (d - 20.0 * (z / 5.0).log10()).abs() < 1.0, format!("{d:+.1} dB"));
        check("distance 5 m: sound present and finite", far.l.iter().all(|x| x.is_finite()) && pk(&far) > 0.1 * pk(&near), format!("peak {:+.1} dB re close", 20.0 * (pk(&far) / pk(&near)).log10()));
    }

    // 12 stability: every mallet at fff on a high pitch (v0.5.3 diverged at 196 Hz when the high-mode extension reached
    //    close to the Nyquist frequency)
    for m in MalletType::all() { for &(f11, sr) in &[(196.0, 48000.0), (233.1, 44100.0)] {
        let mut d = Drum::new(DrumParams::drum_26(), sr); d.out_gain = OUT_GAIN; d.set_pitch(f11, 0.0);
        let mut ok = true; let mut peak = 0f64;
        for t in 0..(2.0 * sr) as usize {
            if t % (sr as usize / 4) == 100 { d.set_strike_intent(vel_to_speed(1.0)); d.strike(Strike { mallet: m, velocity: vel_to_speed(1.0), r: 0.75, theta: if (t / (sr as usize / 4)) % 2 == 0 { 0.18 } else { -0.18 } }); }
            let (a, b) = d.tick(); if !a.is_finite() || !b.is_finite() || a.abs() > 100.0 { ok = false; break; } peak = peak.max(a.abs());
        }
        check(&format!("stable: {} fff at {f11} Hz, {sr} Hz", m.name), ok && peak < 4.0, format!("peak {:+.1} dBFS", 20.0 * peak.max(1e-12).log10()));
    } }

    println!("\nall control tests passed");
    if args.get(1).map(|s| s == "demo").unwrap_or(false) { demo(); }
}

fn write(name: &str, r: &Run) {
    let l: Vec<f64> = r.l.iter().map(|&x| x as f64).collect(); let rr: Vec<f64> = r.r.iter().map(|&x| x as f64).collect();
    let peak = l.iter().chain(rr.iter()).fold(0f64, |a, &b| a.max(b.abs()));
    wav::write_stereo(&format!("out/plugin/{}.wav", name), &l, &rr, SR as u32, Some(1.0)).unwrap();
    println!("wrote out/plugin/{}.wav  (peak {:.1} dBFS, no normalisation)", name, 20.0 * peak.log10());
}

fn demo() {
    std::fs::create_dir_all("out/plugin").unwrap();
    let st = Settings::default();
    let b = 60.0 / 96.0; // beat at 96 bpm
    // Phrase in pedal mode: A2 strokes p/mf/f, roll crescendo (CC11 ramp) with accented release, pedal retune to D3,
    // single strokes, roll with keyswitch release mid-note, then a pedal glissando on a ringing note.
    let mut e: Vec<(f64, Event)> = vec![];
    e.push((0.0, cc(11, 30))); e.push((0.0, cc(26, 100)));
    for (i, v) in [40u8, 75, 110].iter().enumerate() { e.push((0.2 + i as f64 * b, on(60, *v as f32 / 127.0))); e.push((0.2 + i as f64 * b + 0.3, off(60))); }
    let t0 = 0.2 + 3.0 * b;
    e.push((t0, on(KS_ROLL, 0.1))); e.push((t0, on(60, 45.0 / 127.0)));
    for k in 0..=40 { e.push((t0 + k as f64 * 4.0 * b / 40.0, cc(11, (30.0 + 90.0 * k as f64 / 40.0) as u8))); }
    e.push((t0 + 4.0 * b, off(KS_ROLL))); e.push((t0 + 6.0 * b, off(60)));
    let t1 = t0 + 8.0 * b; // pedal moves to D3 at t0 + 6.5 b
    for i in 0..4 { e.push((t1 + i as f64 * b * 0.5, on(60, 0.75 - 0.08 * i as f32))); e.push((t1 + i as f64 * b * 0.5 + 0.2, off(60))); }
    let t2 = t1 + 3.0 * b;
    e.push((t2, cc(11, 100))); e.push((t2, cc(26, 64))); e.push((t2, on(KS_ROLL, 0.1))); e.push((t2, on(60, 0.9)));
    for k in 0..=30 { e.push((t2 + k as f64 * 3.0 * b / 30.0, cc(11, (100.0 - 70.0 * k as f64 / 30.0) as u8))); }
    e.push((t2 + 3.0 * b, off(KS_ROLL))); e.push((t2 + 5.0 * b, off(60)));
    let t3 = t2 + 6.0 * b;
    e.push((t3, on(KS_HARD, 0.8))); e.push((t3 + 0.01, off(KS_HARD))); e.push((t3 + 0.05, on(60, 0.95))); e.push((t3 + 0.5, off(60)));
    let (ta, tb) = (t0 + 6.5 * b, t3 + 0.4);
    let r = run(new_inst(), t3 + 4.0, st, e, &move |t, s: &mut Settings| {
        s.pedal_glide_s = 0.25;
        s.pedal_note = if t < ta { 45.0 } else if t < tb { 50.0 } else { 50.0 - 5.0 * ((t - tb) / 1.5).min(1.0) };
    });
    write("demo_phrase_pedal_mode", &r);
    // Simple mode: a short timpani bass line, Medium mallet, with a tuned roll at the end
    let mut e = vec![(0.0, cc(11, 70))];
    let line = [(45u8, 0.8f32), (50, 0.7), (45, 0.75), (52, 0.85), (50, 0.7), (45, 0.9)];
    for (i, (n, v)) in line.iter().enumerate() { e.push((0.1 + i as f64 * b, on(*n, *v))); e.push((0.1 + i as f64 * b + 0.25, off(*n))); }
    let t = 0.1 + 6.0 * b;
    e.push((t, on(KS_ROLL, 0.1))); e.push((t, on(45, 0.6)));
    for k in 0..=20 { e.push((t + k as f64 * 2.0 * b / 20.0, cc(11, (60.0 + 60.0 * k as f64 / 20.0) as u8))); }
    e.push((t + 2.0 * b, off(KS_ROLL))); e.push((t + 4.0 * b, off(45)));
    let r = run(new_inst(), t + 4.5, Settings { mode: Mode::Simple, ..st }, e, &none);
    write("demo_simple_mode", &r);
}
