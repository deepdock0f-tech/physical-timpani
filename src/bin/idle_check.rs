//! CPU load while nothing sounds, and the renders to compare before / after a change (docs/DEVLOG.md 2026-12-23).
//!   idle_check bench            compute load in % of one core (serial), and with worker threads at real-time pace
//!   idle_check render DIR       write the comparison scenarios as raw f32 (interleaved stereo)
//!                               (ONLY=name: scenarios whose name contains it; NOISE0=1: without the felt's random force)
//!   idle_check diff DIR1 DIR2   largest sample difference of each scenario, dBFS
//! Uses only the public API, so the same file builds against an older version.
use std::time::{Duration, Instant};
use timpani_core::ensemble::*;
use timpani_core::instrument::*;

const SR: f64 = 48000.0;
const BLK: usize = 256;
const SIZES: [u32; 5] = [32, 29, 26, 23, 20];
const KEYS: [u8; 5] = [40, 44, 47, 52, 58];
const PEDALS: [f64; 5] = [40.0, 44.0, 48.0, 52.0, 56.0];
const PANS: [f64; 5] = [-0.3, -0.15, 0.0, 0.15, 0.3];

/// Flush denormals to zero, as nice-plug does around `process` (without it the last of a decay is many times slower on x86).
fn ftz() {
    #[cfg(target_arch = "x86_64")]
    #[allow(deprecated)]
    unsafe { use std::arch::x86_64::*; _mm_setcsr(_mm_getcsr() | 0x8040); }
    #[cfg(target_arch = "aarch64")]
    unsafe { let mut f: u64; std::arch::asm!("mrs {}, fpcr", out(reg) f); f |= 1 << 24; std::arch::asm!("msr fpcr, {}", in(reg) f); }
}
extern "C" { fn clock() -> std::os::raw::c_long; }
fn cpu_s() -> f64 { // CPU time of all threads; CLOCKS_PER_SEC is 1e6 on Linux and macOS
    unsafe { clock() as f64 / 1e6 }
}
fn on(key: u8, vel: f32) -> Event { Event::NoteOn { t: 0, key, vel } }
fn off(key: u8) -> Event { Event::NoteOff { t: 0, key } }
fn ens(n: usize) -> Ensemble { Ensemble::new(EnsembleConfig::new(&SIZES[..n]), SR, BLK) }
fn blocks(secs: f64) -> usize { (secs * SR) as usize / BLK }

fn load(e: &mut Ensemble, s: &Settings, secs: f64, cc: bool) -> f64 {
    let (mut l, mut r) = ([0f32; BLK], [0f32; BLK]);
    let n = e.inst.len(); let t = Instant::now();
    for b in 0..blocks(secs) {
        if cc { e.push_event(0, Event::Cc { t: 0, cc: 11, value: (b % 128) as f32 / 127.0 }); }
        e.process(s, &PEDALS[..n], &PANS[..n], &mut l, &mut r);
    }
    t.elapsed().as_secs_f64() / (blocks(secs) as f64 * BLK as f64 / SR) * 100.0
}
fn bench() {
    ftz();
    for n in [1usize, 4] { for dist in [0.0, 8.0] {
        let s = Settings { distance_m: dist, ..Settings::default() };
        let d = if dist == 0.0 { "close" } else { "8 m  " };
        let mut e = ens(n); load(&mut e, &s, 0.1, false);
        println!("{n} drums, {d}: never played        {:8.3} %", load(&mut e, &s, 2.0, false));
        println!("{n} drums, {d}: never played, CC11  {:8.3} %", load(&mut e, &s, 2.0, true));
        e.push_event(0, on(KEYS[0], 0.8)); load(&mut e, &s, 1.0, false); e.push_event(0, off(KEYS[0]));
        println!("{n} drums, {d}: one hit, 1–5 s      {:8.3} %", load(&mut e, &s, 4.0, false));
        for k in 0..n { e.push_event(k as u8, on(KEYS[k], 0.8)); } load(&mut e, &s, 1.0, false);
        println!("{n} drums, {d}: all hit, 1–3 s      {:8.3} %", load(&mut e, &s, 2.0, false));
        load(&mut e, &s, 27.0, false); // the longest decay (32", close) is over well before
        println!("{n} drums, {d}: all hit, 30–32 s    {:8.3} %", load(&mut e, &s, 2.0, false));
    } }
    // the plugin's way: worker threads, one block at a time at real-time pace; CPU time of the whole process
    for dist in [0.0, 8.0] {
        let s = Settings { distance_m: dist, ..Settings::default() };
        let mut e = ens(4); e.enable_threads();
        let (mut l, mut r) = ([0f32; BLK], [0f32; BLK]);
        let (t0, c0) = (Instant::now(), cpu_s()); let nb = blocks(4.0);
        for b in 0..nb {
            e.process(&s, &PEDALS[..4], &PANS[..4], &mut l, &mut r);
            let due = Duration::from_secs_f64((b + 1) as f64 * BLK as f64 / SR);
            if let Some(w) = due.checked_sub(t0.elapsed()) { std::thread::sleep(w); }
        }
        println!("4 drums with threads, {} m, real-time pace, never played: {:.3} % CPU", dist, (cpu_s() - c0) / t0.elapsed().as_secs_f64() * 100.0);
    }
}

type Auto = fn(f64, &mut Settings, &mut [f64; 5]);
struct Sc { name: String, n: usize, secs: f64, s: Settings, ev: Vec<(f64, Event)>, auto: Auto }
fn keep(_: f64, _: &mut Settings, _: &mut [f64; 5]) {}
fn scenarios() -> Vec<Sc> {
    let st = Settings::default(); let mut v = vec![];
    let hit = |t: f64, k: usize, vel: f32| vec![(t, on(KEYS[k], vel)), (t + 0.2, off(KEYS[k]))];
    let cc = |t: f64, c: u8, x: f32| (t, Event::Cc { t: 0, cc: c, value: x });
    for (m, mn) in [(MalletSel::Soft, "soft"), (MalletSel::Hard, "hard"), (MalletSel::Wood, "wood")] {
        for dist in [0.0, 1.0, 8.0] { v.push(Sc { name: format!("single_{mn}_{dist}m"), n: 1, secs: 40.0, s: Settings { mallet: m, distance_m: dist, ..st }, ev: hit(0.1, 0, 0.9), auto: keep }); }
    }
    let mut all = vec![]; for k in 0..5 { all.extend(hit(0.1 + 0.3 * k as f64, k, 0.95)); } for k in 0..5 { all.extend(hit(38.0 + 0.5 * k as f64, k, 0.6)); }
    for dist in [0.0, 8.0] { v.push(Sc { name: format!("five_restrike_{dist}m"), n: 5, secs: 42.0, s: Settings { distance_m: dist, distance_level: dist > 0.0, ..st }, ev: all.clone(), auto: keep }); }
    // a roll with moving dynamics, again after silence
    let mut roll = vec![(0.0, on(KS_ROLL, 0.8))];
    for t0 in [0.2, 40.0] { roll.push((t0, on(KEYS[1], 0.5))); for i in 0..60 { roll.push(cc(t0 + i as f64 * 0.05, 11, 0.2 + 0.7 * (i as f32 / 60.0))); } roll.push((t0 + 3.0, off(KEYS[1]))); }
    v.push(Sc { name: "roll_cc_8m".into(), n: 3, secs: 46.0, s: Settings { distance_m: 8.0, ..st }, ev: roll, auto: keep });
    // damping by CC64 and release, struck again while damped and after
    let mut damp = hit(0.1, 0, 0.9); damp.extend([cc(1.0, 64, 0.0), cc(12.0, 64, 1.0)]); damp.extend(hit(11.0, 0, 0.8)); damp.extend(hit(20.0, 0, 0.8));
    v.push(Sc { name: "damp_3m".into(), n: 2, secs: 24.0, s: Settings { distance_m: 3.0, ..st }, ev: damp, auto: keep });
    // pedal: gliss while sounding, moved during the silence, and moving at the moment of the stroke
    let mut ped = hit(0.1, 0, 0.9); ped.extend(hit(40.0, 0, 0.8)); ped.extend(hit(80.005, 0, 0.8));
    v.push(Sc { name: "pedal_8m".into(), n: 2, secs: 83.0, s: Settings { distance_m: 8.0, pedal_glide_s: 0.3, ..st }, ev: ped,
        auto: |t, _, p| { p[0] = if t < 0.5 { 40.0 } else if t < 1.5 { 40.0 + 4.0 * (t - 0.5) } else if t < 38.0 { 44.0 } else if t < 80.0 { 38.0 } else { 45.0 }; } });
    // distance changed while sounding and during the silence, through the close microphone; cloth and hand moved in silence
    let mut ds = hit(0.1, 0, 0.9); ds.extend(hit(40.0, 0, 0.8)); ds.extend(hit(80.0, 0, 0.8));
    v.push(Sc { name: "distance_moves".into(), n: 2, secs: 84.0, s: st, ev: ds,
        auto: |t, s, _| { s.distance_m = if t < 0.6 { 8.0 } else if t < 1.2 { 0.0 } else if t < 36.0 { 3.0 } else if t < 37.0 { 0.0 } else if t < 79.0 { 6.0 } else { 1.0 };
            if t > 37.5 { s.cloth = 0.5; } if t > 39.99 && t < 60.0 { s.hand_mute = 0.3; } } });
    if let Ok(o) = std::env::var("ONLY") { v.retain(|c| c.name.contains(&o)); }
    v
}
fn render(dir: &str) {
    ftz(); std::fs::create_dir_all(dir).unwrap();
    let next = std::sync::atomic::AtomicUsize::new(0); let sc = scenarios();
    std::thread::scope(|th| { for _ in 0..4 { th.spawn(|| { ftz(); loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let Some(c) = sc.get(i) else { return };
        let mut e = ens(c.n);
        if std::env::var("NOISE0").is_ok() { for i in e.inst.iter_mut() { i.drum.p.contact_noise = 0.0; } }
        let mut ev = c.ev.clone(); ev.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let (mut l, mut r) = ([0f32; BLK], [0f32; BLK]); let mut out: Vec<u8> = vec![]; let mut k = 0;
        for b in 0..blocks(c.secs) {
            let t = (b * BLK) as f64 / SR; let mut s = c.s; let mut p = PEDALS; (c.auto)(t, &mut s, &mut p);
            while k < ev.len() && (ev[k].0 * SR) as usize / BLK <= b {
                let t = ((ev[k].0 * SR) as usize - b * BLK) as u32;
                e.push_event(0, match ev[k].1 { Event::NoteOn { key, vel, .. } => Event::NoteOn { t, key, vel }, Event::NoteOff { key, .. } => Event::NoteOff { t, key }, Event::Cc { cc, value, .. } => Event::Cc { t, cc, value } }); k += 1;
            }
            e.process(&s, &p[..c.n], &PANS[..c.n], &mut l, &mut r);
            for i in 0..BLK { out.extend(l[i].to_le_bytes()); out.extend(r[i].to_le_bytes()); }
        }
        std::fs::write(format!("{dir}/{}.f32", c.name), out).unwrap();
    } }); } });
}
fn diff(a: &str, b: &str) {
    let rd = |p: String| -> Vec<f32> { std::fs::read(p).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() };
    let mut worst = 0f64;
    for c in scenarios() {
        let (x, y) = (rd(format!("{a}/{}.f32", c.name)), rd(format!("{b}/{}.f32", c.name)));
        assert_eq!(x.len(), y.len());
        let (mut d, mut at) = (0f64, 0); for (i, (p, q)) in x.iter().zip(&y).enumerate() { let e = (*p as f64 - *q as f64).abs(); if e > d { d = e; at = i / 2; } }
        let zero = y.iter().rposition(|v| *v != 0.0).map_or(0.0, |i| (i / 2) as f64 / SR); let pk = x.iter().fold(0f32, |m, v| m.max(v.abs())); worst = worst.max(d);
        println!("{:20} peak {:6.1} dBFS, largest difference {:7.1} dBFS at {:.2} s, last non-zero sample {:.2} s", c.name, 20.0 * pk.log10(), 20.0 * d.max(1e-30).log10(), at as f64 / SR, zero);
    }
    println!("largest difference of all: {:.1} dBFS", 20.0 * worst.max(1e-30).log10());
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) { Some("render") => render(&a[2]), Some("diff") => diff(&a[2], &a[3]), _ => bench() }
}
