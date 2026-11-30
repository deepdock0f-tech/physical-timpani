//! Offline renderer / test scenarios for timpani_core.
//! usage: render <info|calibrate|single|roll|gliss|mute|bench|all> [outdir]
use std::time::Instant;
use timpani_core::*;

const SR: f64 = 48000.0;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 { // uniform [-1,1)
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

fn render(d: &mut Drum, secs: f64, mut ev: impl FnMut(&mut Drum, usize)) -> (Vec<f64>, Vec<f64>) {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for t in 0..n { ev(d, t); let (a, b) = d.tick(); l.push(a); r.push(b); }
    (l, r)
}

fn strike(m: MalletType, v: f64) -> Strike { Strike { mallet: m, velocity: v, r: 0.75, theta: 0.0 } }

fn info() {
    let d = Drum::new(DrumParams::drum_26(), SR);
    println!("modes: {}", d.n_modes());
    let i11 = d.find_mode(1, 1);
    let f11 = d.mode_freq(i11);
    println!("tension for A2 (110 Hz): {:.0} N/m", d.tension);
    println!("{:>6} {:>9} {:>7} {:>8}", "(m,n)", "f [Hz]", "f/f11", "ideal");
    let mut list: Vec<(u32, u32)> = vec![(0,1),(1,1),(2,1),(0,2),(3,1),(1,2),(4,1),(2,2),(0,3),(5,1),(3,2),(6,1)];
    list.sort_by(|a, b| d.mode_freq(d.find_mode(a.0, a.1)).partial_cmp(&d.mode_freq(d.find_mode(b.0, b.1))).unwrap());
    for (m, n) in list {
        let i = d.find_mode(m, n);
        println!("({},{})  {:9.1} {:7.3} {:8.3}", m, n, d.mode_freq(i), d.mode_freq(i) / f11, d.j[i] / d.j[i11]);
    }
    let mut csv = String::from("m,n,sin,j,f_hz\n");
    for i in 0..d.n_modes() { csv += &format!("{},{},{},{:.6},{:.3}\n", d.m[i], d.n[i], d.is_sin[i] as u8, d.j[i], d.mode_freq(i)); }
    std::fs::write("out/modes.csv", csv).unwrap();
}

fn calibrate() {
    println!("{:>7} {:>6} {:>10} {:>10}", "mallet", "v m/s", "contact ms", "peak N");
    for m in MalletType::all() {
        for v in [0.5, 2.0, 4.0] {
            let mut d = Drum::new(DrumParams::drum_26(), SR); d.log_contacts = true;
            render(&mut d, 0.1, |d, t| if t == 0 { d.strike(strike(m, v)) });
            let (c, f) = d.contact_log.first().copied().unwrap_or((0, 0.0));
            println!("{:>7} {:6.1} {:10.2} {:10.1}", m.name, v, c as f64 / SR * 1000.0, f);
        }
    }
}

fn write_set(outdir: &str, set: Vec<(String, Vec<f64>, Vec<f64>)>) {
    let peak = set.iter().flat_map(|(_, l, r)| l.iter().chain(r.iter())).fold(0.0f64, |a, &b| a.max(b.abs()));
    let g = 0.89 / peak;
    for (name, l, r) in set {
        wav::write_stereo(&format!("{}/{}.wav", outdir, name), &l, &r, SR as u32, Some(g)).unwrap();
    }
}

fn single(outdir: &str) {
    let mut set = vec![];
    for m in MalletType::all() {
        for (dyn_name, v) in [("pp", 0.4), ("mf", 1.5), ("ff", 4.5)] {
            let mut d = Drum::new(DrumParams::drum_26(), SR);
            let (l, r) = render(&mut d, 4.0, |d, t| if t == 100 { d.strike(strike(m, v)) });
            set.push((format!("single_{}_{}", m.name, dyn_name), l, r));
        }
    }
    // linear (no tension modulation) ff reference for the pitch-glide comparison
    let mut p = DrumParams::drum_26(); p.nonlinear = false;
    let mut d = Drum::new(p, SR);
    let (l, r) = render(&mut d, 4.0, |d, t| if t == 100 { d.strike(strike(MalletType::HARD, 4.5)) });
    set.push(("single_hard_ff_linear".into(), l, r));
    write_set(outdir, set);
}

/// Roll schedule: (sample, hand, velocity m/s, r, θ)
fn roll_events(secs: f64, seed: u64) -> Vec<(usize, u8, f64, f64, f64)> {
    let mut rng = Rng(seed);
    let mut ev = vec![];
    let mut t = 0.05;
    let mut hand = 0u8;
    while t < secs - 0.3 {
        let x = t / secs;
        let rate = 9.0 + 9.0 * (x * std::f64::consts::PI).sin();     // strokes/s: 9 → 18 → 9
        let dynamic = 0.25 + 2.5 * (x * std::f64::consts::PI).sin().powf(1.5); // m/s: p → ff → p
        let hand_gain = if hand == 0 { 1.0 } else { 0.9 };            // weaker left hand
        let v = dynamic * hand_gain * (1.0 + 0.08 * rng.next());
        let r = 0.74 + 0.02 * rng.next() + if hand == 0 { 0.0 } else { 0.02 };
        let th = if hand == 0 { -0.18 } else { 0.18 } + 0.05 * rng.next();
        ev.push(((t * SR) as usize, hand, v, r, th));
        t += 1.0 / rate * (1.0 + 0.06 * rng.next());
        hand ^= 1;
    }
    ev
}

fn roll_params() -> DrumParams {
    let mut p = DrumParams::drum_26();
    if std::env::var("TIMPANI_LINEAR").is_ok() { p.nonlinear = false; }
    p
}

fn roll(outdir: &str) {
    let secs = 7.0;
    let ev = roll_events(secs, 0x1234_5678);
    let m = MalletType::MEDIUM;
    // (a) physical: one membrane, state kept across strokes
    let mut d = Drum::new(roll_params(), SR);
    let mut k = 0;
    let (l, r) = render(&mut d, secs, |d, t| {
        while k < ev.len() && ev[k].0 == t { let e = ev[k]; d.strike(Strike { mallet: m, velocity: e.2, r: e.3, theta: e.4 }); k += 1; }
    });
    // (b) "sample-like": each stroke rendered on a fresh, resting membrane and summed
    let n = (secs * SR) as usize;
    let (mut ls, mut rs) = (vec![0.0; n], vec![0.0; n]);
    for e in &ev {
        let mut d = Drum::new(roll_params(), SR);
        let len = (n - e.0).min((3.0 * SR) as usize);
        let (a, b) = render(&mut d, len as f64 / SR, |d, t| if t == 0 { d.strike(Strike { mallet: m, velocity: e.2, r: e.3, theta: e.4 }) });
        for i in 0..a.len().min(n - e.0) { ls[e.0 + i] += a[i]; rs[e.0 + i] += b[i]; }
    }
    let num: f64 = l.iter().zip(&ls).map(|(a, b)| (a - b).powi(2)).sum();
    let den: f64 = l.iter().map(|a| a * a).sum();
    println!("roll strokes: {}, physical vs superposed-isolated difference: {:.1} dB rel. signal",
             ev.len(), 10.0 * (num / den).log10());
    let el: f64 = l.iter().map(|a| a * a).sum(); let es: f64 = ls.iter().map(|a| a * a).sum();
    println!("energy ratio physical/superposed: {:.2} dB", 10.0 * (el / es).log10());
    let mut csv = String::from("t,hand,v,r,theta\n");
    for e in &ev { csv += &format!("{:.5},{},{:.4},{:.4},{:.4}\n", e.0 as f64 / SR, e.1, e.2, e.3, e.4); }
    std::fs::write(format!("{}/roll_events.csv", outdir), csv).unwrap();
    let sfx = if std::env::var("TIMPANI_LINEAR").is_ok() { "_linear" } else { "" };
    write_set(outdir, vec![(format!("roll_physical{}", sfx), l, r), (format!("roll_superposed_isolated{}", sfx), ls, rs)]);
}

fn gliss(outdir: &str) {
    let mut d = Drum::new(DrumParams::drum_26(), SR);
    let (l, r) = render(&mut d, 5.0, |d, t| {
        if t == 100 { d.strike(strike(MalletType::MEDIUM, 2.5)) }
        if t == (0.8 * SR) as usize { d.set_pitch(82.41, 1.2) }   // A2 -> E2
        if t == (2.6 * SR) as usize { d.set_pitch(116.54, 0.6) }  // -> Bb2
    });
    let mut d2 = Drum::new(DrumParams::drum_26(), SR);
    d2.set_pitch(73.42, 0.001);
    let (l2, r2) = render(&mut d2, 4.0, |d, t| {
        if t == 2000 { d.strike(strike(MalletType::MEDIUM, 1.5)) }
        if t == (0.4 * SR) as usize { d.set_pitch(110.0, 2.5) }   // D2 -> A2 slow
    });
    write_set(outdir, vec![("gliss_down_up".into(), l, r), ("gliss_slow_up".into(), l2, r2)]);
}

fn mute(outdir: &str) {
    let mut set = vec![];
    // hand mute (rank-1 local damper) 1.0 s after strike
    let mut d = Drum::new(DrumParams::drum_26(), SR);
    let (l, r) = render(&mut d, 3.0, |d, t| {
        if t == 100 { d.strike(strike(MalletType::MEDIUM, 2.5)) }
        if t == (1.0 * SR) as usize { d.set_hand(1.0, 0.04) }
    });
    set.push(("mute_hand".into(), l, r));
    // partial hand touch
    let mut d = Drum::new(DrumParams::drum_26(), SR);
    let (l, r) = render(&mut d, 3.0, |d, t| {
        if t == 100 { d.strike(strike(MalletType::MEDIUM, 2.5)) }
        if t == (1.0 * SR) as usize { d.set_hand(0.15, 0.04) }
    });
    set.push(("mute_hand_light".into(), l, r));
    // cloth: 0, 0.5, 1.0
    for amt in [0.0, 0.5, 1.0] {
        let mut d = Drum::new(DrumParams::drum_26(), SR);
        d.set_cloth(amt);
        let (l, r) = render(&mut d, 3.0, |d, t| if t == 4800 { d.strike(strike(MalletType::MEDIUM, 2.5)) });
        set.push((format!("mute_cloth_{:.1}", amt), l, r));
    }
    write_set(outdir, set);
}

fn bench() {
    for (label, nl, jmax) in [("full (j<90), nonlinear", true, 90.0), ("full (j<90), linear", false, 90.0), ("reduced (j<60), nonlinear", true, 60.0)] {
        let mut p = DrumParams::drum_26(); p.nonlinear = nl; p.j_max = jmax;
        let mut d = Drum::new(p, SR);
        let secs = 10.0;
        let t0 = Instant::now();
        let ev = roll_events(secs, 7);
        let mut k = 0;
        let mut acc = 0.0;
        for t in 0..(secs * SR) as usize {
            while k < ev.len() && ev[k].0 == t { let e = ev[k]; d.strike(Strike { mallet: MalletType::MEDIUM, velocity: e.2, r: e.3, theta: e.4 }); k += 1; }
            if t == (5.0 * SR) as usize { d.set_hand(0.5, 0.05) }
            acc += d.tick().0;
        }
        let el = t0.elapsed().as_secs_f64();
        println!("{:<28} modes={:5}  {:.2} s for {:.0} s audio -> {:.1}% of one core (checksum {:.3e})",
                 label, d.n_modes(), el, secs, el / secs * 100.0, acc);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("info");
    let out = args.get(2).cloned().unwrap_or("out".into());
    std::fs::create_dir_all(&out).unwrap();
    match cmd {
        "info" => info(), "calibrate" => calibrate(), "single" => single(&out), "roll" => roll(&out),
        "gliss" => gliss(&out), "mute" => mute(&out), "bench" => bench(), "conv" => convergence(),
        "all" => { info(); calibrate(); single(&out); roll(&out); gliss(&out); mute(&out); }
        _ => eprintln!("unknown command"),
    }
}

#[allow(dead_code)]
pub fn convergence() {
    println!("{:>7} {:>6} {:>6} {:>10} {:>10}", "mallet", "j_max", "modes", "contact ms", "peak N");
    for m in [MalletType::HARD, MalletType::WOOD] {
        for jm in [45.0, 60.0, 90.0, 130.0] {
            let mut p = DrumParams::drum_26(); p.j_max = jm;
            let mut d = Drum::new(p, SR); d.log_contacts = true;
            render(&mut d, 0.1, |d, t| if t == 0 { d.strike(strike(m, 3.0)) });
            let (c, f) = d.contact_log.first().copied().unwrap_or((0, 0.0));
            println!("{:>7} {:6.0} {:6} {:10.2} {:10.1}", m.name, jm, d.n_modes(), c as f64 / SR * 1000.0, f);
        }
    }
}
