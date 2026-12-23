//! Several drums in one instrument (owner's spec 2026-11-27, CLAUDE.md "複数台"): 2–5 drums, each with its own size,
//! range, MIDI channel, pedal and pan. Strike notes go to one drum: on a drum's own channel to that drum, on the
//! combined channel to the drum whose range holds the key (nearest range if none). Keyswitches, CCs and the roll
//! state are common to all drums (every drum gets them). Output: one stereo pair, each drum panned.
//! Built (allocates) in `new`; `process` never allocates.
use crate::instrument::{Event, Instrument, Settings, STRIKE_LOW};
use crate::{Drum, DrumParams};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// One drum's work for a block, handed to a worker thread (raw pointers: each worker touches only its own drum and
/// buffers, and the audio thread waits until every worker is done before it reads them).
#[derive(Clone, Copy)]
struct Job { inst: *mut Instrument, s: Settings, l: *mut f32, r: *mut f32, n: usize }
unsafe impl Send for Job {}
struct Shared { gen: [AtomicU64; MAX_DRUMS], done: AtomicUsize, quit: AtomicBool, jobs: std::cell::UnsafeCell<[Option<Job>; MAX_DRUMS]> }
unsafe impl Sync for Shared {}

/// Persistent worker threads, one per drum after the first (the audio thread renders drum 0 itself). They are created
/// in `Ensemble::new` (outside the audio thread); per block the audio thread only writes the jobs, bumps the counter of
/// each worker it needs, wakes those and waits (spinning) for them. Workers without a job stay asleep. No allocation, no locks.
/// Ask macOS to run this thread on a performance core with the highest non-real-time priority (QoS user-interactive);
/// otherwise a worker may land on an efficiency core and finish its drum late.
fn set_realtime_qos() {
    #[cfg(target_os = "macos")]
    unsafe {
        extern "C" { fn pthread_set_qos_class_self_np(qos: u32, rel: i32) -> i32; }
        const QOS_CLASS_USER_INTERACTIVE: u32 = 0x21;
        let _ = pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0);
    }
}

/// Spins (a few ns each) a worker waits for the next block before it sleeps; the audio thread wakes it anyway (unpark),
/// so a short spin only saves the wake-up time (tens of µs) and a long one burns a core while the host does other
/// work (was 200 000, owner 2026-11-27 "入れて").
const SPIN_BEFORE_PARK: u32 = 2_000;

struct Pool { shared: Arc<Shared>, threads: Vec<std::thread::JoinHandle<()>> }
impl Pool {
    fn new(workers: usize) -> Pool {
        let shared = Arc::new(Shared { gen: std::array::from_fn(|_| AtomicU64::new(0)), done: AtomicUsize::new(0), quit: AtomicBool::new(false), jobs: std::cell::UnsafeCell::new([None; MAX_DRUMS]) });
        let threads = (0..workers).map(|w| {
            let sh = shared.clone();
            std::thread::Builder::new().name(format!("timpani-drum-{}", w + 1)).spawn(move || {
                set_realtime_qos();
                let mut seen = 0u64;
                loop {
                    // wait for the next block: spin briefly, then sleep until woken
                    let mut spins = 0u32;
                    while sh.gen[w + 1].load(Ordering::Acquire) == seen && !sh.quit.load(Ordering::Relaxed) {
                        if spins < SPIN_BEFORE_PARK { std::hint::spin_loop(); spins += 1; } else { std::thread::park(); }
                    }
                    if sh.quit.load(Ordering::Relaxed) { return; }
                    seen = sh.gen[w + 1].load(Ordering::Acquire);
                    let job = unsafe { (*sh.jobs.get())[w + 1] };
                    if let Some(j) = job {
                        unsafe {
                            let (l, r) = (std::slice::from_raw_parts_mut(j.l, j.n), std::slice::from_raw_parts_mut(j.r, j.n));
                            (*j.inst).process(&j.s, l, r);
                        }
                    }
                    sh.done.fetch_add(1, Ordering::AcqRel);
                }
            }).expect("worker thread")
        }).collect();
        Pool { shared, threads }
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Relaxed);
        for t in &self.threads { t.thread().unpark(); }
        for t in self.threads.drain(..) { let _ = t.join(); }
    }
}

pub const MAX_DRUMS: usize = 5;

/// Samples of the reflections computed at a time
const ER_BLOCK: usize = 32;

/// Early reflections for the Distance control (owner 2026-11-27: with reverb alone a close drum only gets a longer tail).
/// Image sources of a shoebox stage up to order 3: the drum and every mirrored copy of it in the floor, walls and ceiling
/// reach the listener with their own delay R/c and spreading 1/R (relative to the direct sound), times the reflection
/// coefficients of the surfaces they bounced off (broadband). The long tail stays the user's reverb.
pub mod room {
    pub const W: f64 = 20.0;  // stage width (x, centred on 0), m
    pub const L: f64 = 15.0;  // depth (y: 0 = back wall, audience towards +y), m
    pub const H: f64 = 12.0;  // height (z), m
    pub const SRC_Y: f64 = 1.5;  // timpani on the back riser, 1.5 m in front of the back wall (shell)
    pub const SRC_Z: f64 = 0.9;  // height of the heads
    pub const LIS_Z: f64 = 2.5;  // listener / main microphone height
    pub const MIC_SPACING: f64 = 0.6; // the reflections are picked up by a spaced omni pair (left / right channel), m
    // pressure reflection coefficients, broadband, class D (estimates). The floor reflection that reaches the listener
    // grazes over the orchestra in front of the timpani (players, chairs, stands), which take much of it: 0.6.
    pub const R_FLOOR: f64 = 0.6; pub const R_WALL: f64 = 0.8; pub const R_CEIL: f64 = 0.7;
    pub const MAX_IMAGES: usize = 64;
    /// Above this frequency a surface scatters more and more of the sound instead of reflecting it like a mirror
    /// (scattering grows with frequency once the wavelength nears the size of the surface's relief; stage shells,
    /// risers, chairs). Each bounce passes the specular part through a one-pole low-pass at this corner; the scattered
    /// part arrives late and diffuse and belongs to the reverb. Class D (estimate), Hz.
    pub const SCATTER_HZ: f64 = 1500.0;
    pub const ORDER: i32 = 3;
    /// Image position along one axis with walls at a < b: i = 0 the source, ±1 one bounce (first off b / a), ±2 two, ±3 three.
    fn img(s: f64, i: i32, a: f64, b: f64) -> f64 {
        let w = b - a;
        match i { 1 => 2.0 * b - s, -1 => 2.0 * a - s, 2 => s - 2.0 * w, -2 => s + 2.0 * w, 3 => 2.0 * b - s + 2.0 * w, -3 => 2.0 * a - s - 2.0 * w, _ => s }
    }
    /// (delay in s relative to the direct sound, broadband gain relative to the direct sound, number of bounces) of each
    /// image up to order `ORDER`, heard by an omni microphone at `lis_x` across the stage, `dist` in front of the drums
    /// (the hall side does not reflect).
    pub fn images(src_x: f64, dist: f64, lis_x: f64, out: &mut [(f64, f64, f64); MAX_IMAGES]) -> usize {
        let (sx, sy, sz) = (src_x, SRC_Y, SRC_Z);
        let (lx, ly, lz) = (lis_x, SRC_Y + dist, LIS_Z);
        // delays and levels relative to the direct sound at the centre of the microphone pair
        let direct = ((sx).powi(2) + (sy - ly).powi(2) + (sz - lz).powi(2)).sqrt().max(0.1);
        let mut n = 0;
        for ix in -3i32..=3 { for iy in -1i32..=0 { for iz in -3i32..=3 {
            let order = ix.abs() + iy.abs() + iz.abs();
            if order == 0 || order > ORDER { continue; }
            let x = img(sx, ix, -W / 2.0, W / 2.0);
            let y = if iy == 0 { sy } else { -sy }; // back wall at y = 0
            let z = img(sz, iz, 0.0, H);
            let r = ((x - lx).powi(2) + (y - ly).powi(2) + (z - lz).powi(2)).sqrt();
            let (floors, ceils) = match iz { 1 => (0, 1), 2 | -2 => (1, 1), 3 => (1, 2), -1 => (1, 0), -3 => (2, 1), _ => (0, 0) };
            let g = R_WALL.powi(ix.abs() + iy.abs()) * R_FLOOR.powi(floors) * R_CEIL.powi(ceils) * direct / r;
            if n < MAX_IMAGES { out[n] = ((r - direct) / 343.0, g, order as f64); n += 1; }
        } } }
        n
    }
}

/// Owner's ranges (2026-11-27), MIDI notes of the (1,1) pitch: 32" D2–B♭2, 29" F2–D♭3, 26" A2–F3, 23" C3–A3, 20" E3–C4
pub fn size_range(size_in: u32) -> (u8, u8) {
    match size_in { 32 => (38, 46), 29 => (41, 49), 26 => (45, 53), 23 => (48, 57), 20 => (52, 60), _ => (45, 53) }
}

/// Default Low–High of each drum (no allocation): the size's range; drums of different sizes whose ranges overlap
/// share the overlap in the middle, whatever the slot order.
pub fn auto_ranges(sizes: &[u32], out: &mut [(u8, u8)]) {
    let n = sizes.len().min(out.len()).min(MAX_DRUMS);
    for k in 0..n { out[k] = size_range(sizes[k]); }
    let mut ord = [0usize, 1, 2, 3, 4];
    let ord = &mut ord[..n];
    ord.sort_by(|&a, &b| sizes[b].cmp(&sizes[a]).then(a.cmp(&b)));
    for w in 1..n {
        let (a, b) = (ord[w - 1], ord[w]); // a larger (lower) than b
        if sizes[b] < sizes[a] && out[b].0 <= out[a].1 {
            let mid = ((out[b].0 as u16 + out[a].1 as u16) / 2) as u8;
            out[a].1 = mid; out[b].0 = mid + 1;
        }
    }
}

#[derive(Clone, Debug)]
pub struct DrumSlot { pub size_in: u32, pub lo: u8, pub hi: u8, pub channel: u8 }

#[derive(Clone, Debug)]
pub struct EnsembleConfig { pub slots: Vec<DrumSlot>, pub combined_channel: u8 }

impl EnsembleConfig {
    /// n drums of the given sizes, ranges from the sizes with overlaps between different sizes split in the middle, channels 1..n (0-based 0..n−1), combined channel 16 (0-based 15).
    pub fn new(sizes: &[u32]) -> Self {
        let mut rg = [(0u8, 0u8); MAX_DRUMS];
        let n = sizes.len().min(MAX_DRUMS);
        auto_ranges(&sizes[..n], &mut rg[..n]);
        let slots: Vec<DrumSlot> = (0..n).map(|k| DrumSlot { size_in: sizes[k], lo: rg[k].0, hi: rg[k].1, channel: k as u8 }).collect();
        EnsembleConfig { slots, combined_channel: 15 }
    }
}

pub struct Ensemble {
    pub inst: Vec<Instrument>,
    pub cfg: EnsembleConfig,
    owner: [u8; 128], // which drum got the strike note-on of each key (255 = none)
    buf_l: Vec<Vec<f32>>, buf_r: Vec<Vec<f32>>,
    pool: Option<Pool>, // None = render the drums one after another on the calling thread
    // early reflections (room::images), per drum: a delay line of its mono sound and the taps
    // er_buf[k] holds three delay lines (len each): the sound after 1, 2 and 3 bounces' scattering low-passes
    er_buf: Vec<Vec<f32>>, er_mask: usize, er_pos: usize, er_lp: Vec<[f32; 3]>, er_a: f32,
    er_taps: Vec<[(usize, f32, f32); 2 * room::MAX_IMAGES]>, er_n: Vec<usize>, er_key: Vec<(f64, f64)>, sr: f64,
    er_tail: Vec<usize>, // samples drum k's reflections still have to run after the drum went to rest (0 = its delay lines are empty)
    er_energy: Vec<f64>, // Σ g² of drum k's reflections (one microphone), relative to the direct sound
    /// true = no early reflections (comparison only)
    pub er_off: bool,
}
/// Where a drum stands across the stage for its pan (m; pan ±1 = ±3 m from the centre)
pub const PAN_TO_X: f64 = 3.0;
/// The drums stand on an arc around the player (owner 2026-11-30: "通常、ティンパニは奏者を中心に半円状に並べる"):
/// radius from the player to the drums' centres (m) and the gap between neighbouring kettles (m). Estimates (class D).
pub const ARC_RADIUS: f64 = 0.8;
pub const DRUM_GAP: f64 = 0.05;
/// Kettle diameter of a size (m): the head plus the bowl's rim
pub fn kettle_diameter(size_in: u32) -> f64 { size_in as f64 * 0.0254 + 0.05 }
/// Distance used for the stereo angle of the close microphone (Distance 0) and the nearest one, m. Estimate (was 1 m;
/// owner 2026-11-28 "パンの幅はその方向で少し縮めて").
pub const CLOSE_ANGLE_D: f64 = 1.3; // 2026-11-30: 1.3 with the arc keeps the close-mic width of v0.7.4 (outer of 4 at 0.72)

/// Default positions (pan units, −1 left .. +1 right, seen from the audience) of a set (owner 2026-11-27, on an arc since
/// 2026-11-30): German =
/// the player's left hand on the small drums, which from the audience is the right; American = the other way round.
/// Drums of the same size keep their slot order.
pub fn layout_positions(sizes: &[u32], german: bool, out: &mut [f64]) {
    let n = sizes.len().min(out.len());
    let mut order: [usize; MAX_DRUMS] = [0, 1, 2, 3, 4];
    let ord = &mut order[..n];
    ord.sort_by(|&a, &b| sizes[b].cmp(&sizes[a]).then(a.cmp(&b))); // large first
    // on the arc, neighbours are (d_a + d_b)/2 + gap apart along it: angle step = that / ARC_RADIUS; the set is centred
    // on the player's axis, and only the side-to-side position x = R sin φ is used (the owner: depth not needed). The
    // outer drums turn towards the player, so they move less to the side than the inner ones (1–2 closer than 2–3)
    // a set too long for a half circle at ARC_RADIUS (five drums) stands on a wider arc, at most 0.9·180° around
    let mut s_len = [0.0f64; MAX_DRUMS];
    for w in 1..n {
        let step = (kettle_diameter(sizes[ord[w - 1]]) + kettle_diameter(sizes[ord[w]])) / 2.0 + DRUM_GAP;
        s_len[w] = s_len[w - 1] + step;
    }
    let total = if n > 0 { s_len[n - 1] } else { 0.0 };
    let radius = ARC_RADIUS.max(total / (0.9 * std::f64::consts::PI));
    for (rank, &k) in ord.iter().enumerate() {
        let x = radius * ((s_len[rank] - total / 2.0) / radius).sin(); // large drum at x < 0
        out[k] = if german { x } else { -x } / PAN_TO_X;
    }
}

/// Stereo pan of the direct sound of a drum at stage position `pos` (pan units) heard from `dist` m in front: the
/// angle it is seen at, ±45° = fully left / right. Close drums spread wide, far ones gather near the centre.
pub fn direct_pan(pos: f64, dist: f64) -> f64 {
    let d = if dist < 0.2 { CLOSE_ANGLE_D } else { dist.max(CLOSE_ANGLE_D) };
    ((pos * PAN_TO_X).atan2(d) / std::f64::consts::FRAC_PI_4).clamp(-1.0, 1.0)
}

impl Ensemble {
    pub fn new(cfg: EnsembleConfig, sr: f64, max_block: usize) -> Self {
        let inst: Vec<Instrument> = cfg.slots.iter().map(|sl| {
            let mut i = Instrument::new(Drum::new(DrumParams::drum(sl.size_in), sr));
            let (lo, hi) = size_range(sl.size_in);
            i.pedal_min = lo as f64 - 1.0; i.pedal_max = hi as f64 + 1.0; // a semitone of slack each way
            i
        }).collect();
        let n = inst.len();
        let len = ((0.2 * sr) as usize).next_power_of_two();
        Ensemble { inst, cfg, owner: [255; 128], buf_l: vec![vec![0.0; max_block]; n], buf_r: vec![vec![0.0; max_block]; n], pool: None,
            er_buf: vec![vec![0.0; 3 * len]; n], er_mask: len - 1, er_pos: 0, er_lp: vec![[0.0; 3]; n],
            er_a: (1.0 - (-2.0 * std::f64::consts::PI * room::SCATTER_HZ / sr).exp()) as f32, er_taps: vec![[(0, 0.0, 0.0); 2 * room::MAX_IMAGES]; n], er_n: vec![0; n],
            er_key: vec![(f64::NAN, f64::NAN); n], sr, er_off: false, er_tail: vec![0; n], er_energy: vec![0.0; n] }
    }

    /// Which drum a strike note goes to (owner 2026-11-27, "Pedalモードの時も、その横のLow/Highで指定した範囲だと特定のチャンネルに
    /// 信号送るようしたい"): on any channel, the drum whose Low–High range holds the key (where ranges overlap, the
    /// one on this channel, else the first). A key outside every range: the drum on this channel, else the nearest range.
    fn drum_for(&self, ch: u8, key: u8) -> Option<usize> {
        let sl = &self.cfg.slots;
        let inr = |k: usize| key >= sl[k].lo && key <= sl[k].hi;
        if let Some(k) = (0..sl.len()).find(|&k| inr(k) && sl[k].channel == ch) { return Some(k); }
        if let Some(k) = (0..sl.len()).find(|&k| inr(k)) { return Some(k); }
        if let Some(k) = sl.iter().position(|s| s.channel == ch) { return Some(k); }
        (0..sl.len()).min_by_key(|&k| { let s = &sl[k]; if key < s.lo { s.lo - key } else { key.saturating_sub(s.hi) } })
    }

    /// Queue an event that arrived on MIDI channel `ch` (0-based).
    pub fn push_event(&mut self, ch: u8, e: Event) {
        match e {
            Event::Cc { .. } => for i in self.inst.iter_mut() { i.push_event(e); },
            Event::NoteOn { key, .. } | Event::NoteOff { key, .. } if key < STRIKE_LOW => for i in self.inst.iter_mut() { i.push_event(e); },
            Event::NoteOn { key, .. } => {
                if let Some(k) = self.drum_for(ch, key) { self.owner[key as usize] = k as u8; self.inst[k].push_event(e); }
            }
            Event::NoteOff { key, .. } => {
                let k = self.owner[key as usize];
                if (k as usize) < self.inst.len() { self.inst[k as usize].push_event(e); self.owner[key as usize] = 255; }
            }
        }
    }

    /// Change ranges / channels without rebuilding (same number of drums, same sizes). No allocation.
    pub fn set_routing(&mut self, lo: &[u8], hi: &[u8], ch: &[u8], combined: u8) {
        for (k, sl) in self.cfg.slots.iter_mut().enumerate() {
            if let Some(&v) = lo.get(k) { sl.lo = v; } if let Some(&v) = hi.get(k) { sl.hi = v; } if let Some(&v) = ch.get(k) { sl.channel = v; }
        }
        self.cfg.combined_channel = combined;
    }
    pub fn sizes(&self) -> impl Iterator<Item = u32> + '_ { self.cfg.slots.iter().map(|s| s.size_in) }

    /// Render the drums in parallel (one worker thread per drum after the first). Call outside the audio thread.
    pub fn enable_threads(&mut self) { if self.pool.is_none() && self.inst.len() > 1 { self.pool = Some(Pool::new(self.inst.len() - 1)); } }

    pub fn reset(&mut self) {
        for i in self.inst.iter_mut() { i.reset(); } self.owner = [255; 128];
        for b in self.er_buf.iter_mut() { for x in b.iter_mut() { *x = 0.0; } }
        for z in self.er_lp.iter_mut() { *z = [0.0; 3]; }
        self.er_tail.fill(0);
    }

    /// Nothing sounds and nothing is on its way: every drum at rest, every reflection gone, no event queued.
    pub fn is_idle(&self) -> bool { self.inst.iter().all(|i| i.is_idle()) && self.er_tail.iter().all(|&t| t == 0) }
    /// Samples of silence after which drum k's delay lines are empty: their full length, and 20 ms for the scattering
    /// low-passes in front of them (three poles at 1500 Hz: e^−188 after 20 ms).
    fn drain(&self) -> usize { self.er_mask + 1 + (0.02 * self.sr).ceil() as usize }

    /// Recompute drum k's reflection taps when its distance or pan changed (no allocation).
    fn update_taps(&mut self, k: usize, dist: f64, pan: f64) {
        if self.er_key[k] == (dist, pan) { return; }
        self.er_key[k] = (dist, pan);
        if dist < 0.2 || self.er_off { self.er_n[k] = 0; self.er_energy[k] = 0.0; return; } // close microphone: no room
        if self.er_n[k] == 0 { // the delay lines were not fed while off: start them silent
            for x in self.er_buf[k].iter_mut() { *x = 0.0; } self.er_lp[k] = [0.0; 3];
        }
        let mut im = [(0.0, 0.0, 0.0); room::MAX_IMAGES];
        let mut c = 0; let mut e = 0.0;
        for side in 0..2 {
            let m = room::images(pan * PAN_TO_X, dist, (side as f64 - 0.5) * room::MIC_SPACING, &mut im);
            for &(dt, g, order) in im[..m].iter() {
                let d = (dt * self.sr).round() as usize;
                if d == 0 || d > self.er_mask - ER_BLOCK { continue; } // (the longest image path is some 0.18 s, the line at least 0.2 s)
                // index into the delay line of this bounce count: (order − 1)·len + delay
                let d = d + (order as usize - 1) * (self.er_mask + 1);
                self.er_taps[k][c] = if side == 0 { (d, g as f32, 0.0) } else { (d, 0.0, g as f32) };
                if side == 0 { e += g * g; }
                c += 1;
            }
        }
        self.er_n[k] = c; self.er_energy[k] = e;
    }

    /// Render one block: `pedals[k]` is drum k's pedal (fractional MIDI note), `pans[k]` its position across the stage,
    /// −1 (left) .. +1 (right) = ±PAN_TO_X m, seen from the audience.
    pub fn process(&mut self, s: &Settings, pedals: &[f64], pans: &[f64], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(self.buf_l.first().map(|b| b.len()).unwrap_or(0));
        let nd = self.inst.len();
        // drums at rest only follow their settings (here, on this thread); the others are rendered
        let mut busy = [0usize; MAX_DRUMS]; let mut nb = 0; let mut sounding = [false; MAX_DRUMS];
        for k in 0..nd {
            if !self.inst[k].may_sound() {
                let mut sk = *s; sk.pedal_note = pedals.get(k).copied().unwrap_or(s.pedal_note);
                self.inst[k].process(&sk, &mut self.buf_l[k][..n], &mut self.buf_r[k][..n]);
            } else { busy[nb] = k; nb += 1; sounding[k] = true; }
        }
        if let (Some(pool), true) = (self.pool.as_ref(), nb > 1) {
            let sh = &pool.shared;
            unsafe {
                let jobs = &mut *sh.jobs.get();
                for (j, &k) in busy[..nb].iter().enumerate() {
                    let mut sk = *s; sk.pedal_note = pedals.get(k).copied().unwrap_or(s.pedal_note);
                    jobs[j] = Some(Job { inst: &mut self.inst[k] as *mut _, s: sk, l: self.buf_l[k].as_mut_ptr(), r: self.buf_r[k].as_mut_ptr(), n });
                }
            }
            sh.done.store(0, Ordering::Release);
            for j in 1..nb { sh.gen[j].fetch_add(1, Ordering::AcqRel); pool.threads[j - 1].thread().unpark(); }
            // the first job on this thread
            let j0 = unsafe { (*sh.jobs.get())[0].unwrap() };
            unsafe { (*j0.inst).process(&j0.s, std::slice::from_raw_parts_mut(j0.l, n), std::slice::from_raw_parts_mut(j0.r, n)); }
            while sh.done.load(Ordering::Acquire) < nb - 1 { std::hint::spin_loop(); }
        } else {
            for &k in &busy[..nb] {
                let mut sk = *s; sk.pedal_note = pedals.get(k).copied().unwrap_or(s.pedal_note);
                self.inst[k].process(&sk, &mut self.buf_l[k][..n], &mut self.buf_r[k][..n]);
            }
        }
        for x in out_l.iter_mut() { *x = 0.0; } for x in out_r.iter_mut() { *x = 0.0; }
        let (mask, drain) = (self.er_mask, self.drain());
        for k in 0..self.inst.len() {
            if sounding[k] { self.er_tail[k] = drain; }
            else if self.er_tail[k] == 0 { continue; } // the drum and its reflections are over: nothing to add
            else { self.er_tail[k] = self.er_tail[k].saturating_sub(n); }
            // `pans[k]` is where the drum stands; the direct sound is panned by the angle it is seen at (constant power)
            let pan = pans.get(k).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
            let th = (direct_pan(pan, s.distance_m) + 1.0) * std::f64::consts::FRAC_PI_4;
            let (gl, gr) = ((th.cos() * std::f64::consts::SQRT_2) as f32, (th.sin() * std::f64::consts::SQRT_2) as f32);
            self.update_taps(k, s.distance_m, pan);
            // Distance without the 1/d level: keep the loudness, so direct + reflections together carry the energy the
            // direct sound alone had (on average over frequency)
            let norm = if s.distance_level { 1.0 } else { (1.0 / (1.0 + self.er_energy[k])).sqrt() as f32 };
            let (gl, gr) = (gl * norm, gr * norm);
            let (taps, nt, buf, lp, a) = (&self.er_taps[k], self.er_n[k], &mut self.er_buf[k], &mut self.er_lp[k], self.er_a);
            let nrm = norm;
            let len = mask + 1;
            if nt == 0 {
                self.er_tail[k] = 0; // no reflections; update_taps empties the delay lines when they come back
                for t in 0..n { let m = 0.5 * (self.buf_l[k][t] + self.buf_r[k][t]); out_l[t] += gl * m; out_r[t] += gr * m; }
                continue;
            }
            // ER_BLOCK samples at a time: first the input into the delay lines, then tap by tap (consecutive samples, so SIMD).
            // Every output sample adds its taps in the same order as one sample at a time would: bit-identical.
            let mut at = 0;
            while at < n {
                let c = (n - at).min(ER_BLOCK); let p0 = self.er_pos + at;
                let (mut l, mut r) = ([0f32; ER_BLOCK], [0f32; ER_BLOCK]);
                for t in 0..c {
                    let m = 0.5 * (self.buf_l[k][at + t] + self.buf_r[k][at + t]); let p = (p0 + t) & mask;
                    lp[0] += a * (m - lp[0]); lp[1] += a * (lp[0] - lp[1]); lp[2] += a * (lp[1] - lp[2]);
                    buf[p] = lp[0]; buf[len + p] = lp[1]; buf[2 * len + p] = lp[2];
                    l[t] = gl * m; r[t] = gr * m;
                }
                for &(d, tl, tr) in taps[..nt].iter() {
                    // tap d encodes (bounces − 1)·len + delay; it feeds one side only
                    let line = &buf[d / len * len..(d / len + 1) * len]; let from = (p0 + len - d % len) & mask;
                    let (out, g) = if tl != 0.0 { (&mut l, tl) } else { (&mut r, tr) };
                    if from + ER_BLOCK <= len {
                        let src: &[f32; ER_BLOCK] = line[from..from + ER_BLOCK].try_into().unwrap();
                        for t in 0..ER_BLOCK { out[t] += g * (nrm * src[t]); }
                    } else { for t in 0..c { out[t] += g * (nrm * line[(from + t) & mask]); } }
                }
                for t in 0..c { out_l[at + t] += l[t]; out_r[at + t] += r[t]; }
                at += c;
            }
        }
        self.er_pos = (self.er_pos + n) & mask;
    }
}
