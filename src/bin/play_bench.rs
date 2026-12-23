//! CPU load while playing, in % of one core (one drum unless said; the smallest of REPEAT runs), and the time of the
//! block in which a stroke falls. Usage: play_bench [repeats]. Public API only, so it also builds against older versions.
use std::time::Instant;
use timpani_core::ensemble::*;
use timpani_core::instrument::*;
const SR: f64 = 48000.0; const BLK: usize = 64;
fn ftz() {
    #[cfg(target_arch = "x86_64")] #[allow(deprecated)]
    unsafe { use std::arch::x86_64::*; _mm_setcsr(_mm_getcsr() | 0x8040); }
    #[cfg(target_arch = "aarch64")]
    unsafe { let mut f: u64; std::arch::asm!("mrs {}, fpcr", out(reg) f); f |= 1 << 24; std::arch::asm!("msr fpcr, {}", in(reg) f); }
}
fn on(key: u8, vel: f32) -> Event { Event::NoteOn { t: 0, key, vel } }
fn off(key: u8) -> Event { Event::NoteOff { t: 0, key } }
struct B { e: Ensemble, s: Settings, ped: Vec<f64> }
impl B {
    fn new(sizes: &[u32], dist: f64) -> B {
        let mut b = B { e: Ensemble::new(EnsembleConfig::new(sizes), SR, BLK), s: Settings { distance_m: dist, ..Settings::default() }, ped: sizes.iter().map(|&z| { let (a, b) = size_range(z); ((a + b) / 2) as f64 }).collect() };
        b.run(0.05); b
    }
    /// (load %, longest block in µs)
    fn run(&mut self, secs: f64) -> (f64, f64) { self.gliss(secs, 0.0) }
    fn gliss(&mut self, secs: f64, semis: f64) -> (f64, f64) {
        let (mut l, mut r) = ([0f32; BLK], [0f32; BLK]); let pan = [0.0; 5]; let n = (secs * SR) as usize / BLK; let (mut sum, mut max) = (0.0, 0.0f64); let p0 = self.ped[0];
        for b in 0..n { self.ped[0] = p0 + semis * b as f64 / n as f64; let t = Instant::now();
            self.e.process(&self.s, &self.ped, &pan[..self.ped.len()], &mut l, &mut r); let d = t.elapsed().as_secs_f64(); sum += d; max = max.max(d); }
        self.ped[0] = p0; (sum / secs * 100.0, max * 1e6)
    }
    fn hit(&mut self, k: u8, v: f32) { self.e.push_event(0, on(k, v)); self.e.push_event(0, off(k)); }
}
fn main() {
    ftz(); let rep: usize = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(5);
    println!("modes: 26\" {}", B::new(&[26], 0.0).e.inst[0].drum.n_modes());
    let mut names: Vec<String> = vec![]; let mut best: Vec<f64> = vec![];
    for q in 0..rep {
        let mut i = 0; let mut put = |n: &str, v: f64| { if q == 0 { names.push(n.into()); best.push(v); } else { best[i] = best[i].min(v); } i += 1; };
        for d in [0.0, 8.0] {
            let t = if d == 0.0 { "close" } else { "8 m" };
            let mut b = B::new(&[26], d); b.hit(50, 0.8); let first = b.run(BLK as f64 / SR).1; if d == 0.0 { put("block of the first stroke ever, µs (1333 = real time)", first); }
            b.run(0.05); put(&format!("one stroke, 0.05–1 s, {t}, %"), b.run(0.95).0);
            put(&format!("one stroke, 1–3 s, {t}, %"), b.run(2.0).0); put(&format!("one stroke, 3–6 s, {t}, %"), b.run(3.0).0);
            b.hit(50, 0.8); let again = b.run(BLK as f64 / SR).1; if d == 0.0 { put("block of a later stroke, µs", again); }
            let mut b = B::new(&[26], d); b.e.push_event(0, on(KS_ROLL, 0.8)); b.e.push_event(0, on(50, 0.7)); b.run(0.3); put(&format!("roll, {t}, %"), b.run(2.0).0);
            let mut b = B::new(&[26], d); b.hit(50, 0.8); b.run(0.1); put(&format!("glissando while sounding, {t}, %"), b.gliss(0.8, 4.0).0);
        }
        let mut b = B::new(&[26], 0.0); put("glissando at rest, close, %", { b.hit(50, 0.8); b.run(0.05); b.e.inst[0].drum.silence(); b.gliss(0.8, 4.0).0 });
        let mut b = B::new(&[26], 0.0); b.s.hand_mute = 0.3; b.hit(50, 0.8); b.run(0.1); put("hand on the head, close, %", b.run(0.5).0);
        let mut b = B::new(&[32, 29, 26, 23], 8.0); for k in [40, 45, 49, 54] { b.hit(k, 0.8); } b.run(0.05); put("4 drums struck, 0.05–1 s, 8 m, one thread, %", b.run(0.95).0);
    }
    for (n, v) in names.iter().zip(&best) { println!("{n:58} {v:8.1}"); }
}
