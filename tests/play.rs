//! The fast loops while playing: no allocation on the audio thread, and the same output however the host cuts its blocks
//! (docs/DEVLOG.md 2026-12-23). The loops themselves are checked against the plain formulas in src/fast.rs.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use timpani_core::ensemble::*;
use timpani_core::instrument::*;

struct Count;
thread_local! { static N: Cell<usize> = const { Cell::new(0) }; }
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { let _ = N.try_with(|n| n.set(n.get() + 1)); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { let _ = N.try_with(|n| n.set(n.get() + 1)); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static A: Count = Count;

const SR: f64 = 48000.0;
fn on(key: u8, vel: f32) -> Event { Event::NoteOn { t: 0, key, vel } }
fn off(key: u8) -> Event { Event::NoteOff { t: 0, key } }

#[test]
fn the_output_does_not_depend_on_the_block_length() {
    let s = Settings { distance_m: 8.0, ..Settings::default() };
    let run = |cuts: &[usize]| -> Vec<f32> {
        let mut e = Ensemble::new(EnsembleConfig::new(&[29, 23]), SR, 512);
        e.push_event(0, on(44, 0.9)); e.push_event(0, on(54, 0.6));
        let (mut l, mut r) = (vec![0f32; 512], vec![0f32; 512]); let mut out = vec![]; let mut k = 0;
        while out.len() < 2 * 24000 {
            let n = cuts[k % cuts.len()].min(24000 - out.len() / 2); k += 1;
            e.process(&s, &[44.0, 52.0], &[-0.2, 0.3], &mut l[..n], &mut r[..n]);
            for i in 0..n { out.push(l[i]); out.push(r[i]); }
        }
        out
    };
    let a = run(&[32]);
    assert!(a.iter().any(|x| x.abs() > 0.01));
    for cuts in [&[1usize][..], &[7, 1, 19], &[64], &[500, 3]] { assert!(run(cuts) == a, "blocks {cuts:?}"); }
}

#[test]
fn playing_does_not_allocate() {
    let mut e = Ensemble::new(EnsembleConfig::new(&[26, 23]), SR, 256);
    let (mut l, mut r) = ([0f32; 256], [0f32; 256]); let mut s = Settings::default();
    let before = N.with(|n| n.get());
    for b in 0..1500 {
        match b { 5 | 700 | 900 => e.push_event(0, on(48, 0.95)), 6 | 701 => e.push_event(0, off(48)), 20 => e.push_event(0, on(KS_ROLL, 0.8)), 25 => e.push_event(0, on(54, 0.7)), 200 => e.push_event(0, off(54)), _ => {} }
        s.distance_m = if b < 300 { 0.0 } else if b < 600 { 8.0 } else { 3.0 }; s.cloth = if b > 800 { 0.5 } else { 0.0 }; s.hand_mute = if b > 1000 { 0.4 } else { 0.0 };
        if b == 1200 { for i in e.inst.iter_mut() { i.drum.silence(); } }
        let p = 48.0 + 3.0 * (b as f64 * 0.01).sin();
        e.process(&s, &[p, 52.0], &[0.0, 0.2], &mut l, &mut r);
    }
    assert_eq!(N.with(|n| n.get()) - before, 0, "allocations in process");
}
