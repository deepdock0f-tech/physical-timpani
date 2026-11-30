//! "トレモロのあとの単打" (2026-11-25): a roll, then a single strike — compared with the same strike on a quiet drum.
//!   cargo run --release --bin roll_test      prints the 1–2.5 / 2.5–5 / 5–10 kHz energy of the 30 ms after the strike
//!   (dB re the same strike on a quiet drum, same window, absolute level) for several cases, with and without the
//!   strike component (casc_k). Writes out/proto/roll_*.wav.
use timpani_core::instrument::*;
use timpani_core::*;

const SR: f64 = 48000.0;

enum Ev { On(f64, u8, f32), Off(f64, u8), Cc(f64, u8, f32) }

static mut WORST: f64 = 0.0;
static mut TIMES: Vec<(f64, f64)> = Vec::new();
fn render(p: &DrumParams, evs: &[Ev], secs: f64) -> Vec<f64> {
    let mut inst = Instrument::new(Drum::new(p.clone(), SR));
    let mut s = Settings::default(); s.humanize = 0.0;
    let n = (secs * SR) as usize; let blk = 64;
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let mut pos = 0;
    while pos < n {
        let len = blk.min(n - pos);
        for e in evs {
            let (t, ev) = match *e { Ev::On(t, k, v) => (t, Event::NoteOn { t: 0, key: k, vel: v }), Ev::Off(t, k) => (t, Event::NoteOff { t: 0, key: k }), Ev::Cc(t, c, v) => (t, Event::Cc { t: 0, cc: c, value: v }) };
            let i = (t * SR) as usize;
            if i >= pos && i < pos + len {
                let off = (i - pos) as u32;
                let ev = match ev { Event::NoteOn { key, vel, .. } => Event::NoteOn { t: off, key, vel }, Event::NoteOff { key, .. } => Event::NoteOff { t: off, key }, Event::Cc { cc, value, .. } => Event::Cc { t: off, cc, value } };
                inst.push_event(ev);
            }
        }
        let tb = std::time::Instant::now();
        inst.process(&s, &mut l[pos..pos + len], &mut r[pos..pos + len]);
        let frac = tb.elapsed().as_secs_f64() / (len as f64 / SR);
        unsafe { if frac > WORST { WORST = frac; } TIMES.push((frac, pos as f64 / SR)); }
        pos += len;
    }
    l.iter().zip(&r).map(|(a, b)| 0.5 * (*a as f64 + *b as f64)).collect()
}

fn band_energy(x: &[f64], t0: f64) -> [f64; 3] {
    // 2nd-order resonant band-pass bank would be overkill: use an FFT of the 30 ms window
    let i0 = (t0 * SR) as usize; let n = 1440; let seg = &x[i0..i0 + n];
    let nf = 4096; let mut re = vec![0.0; nf]; let mut im = vec![0.0; nf];
    for k in 0..n { re[k] = seg[k] * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / n as f64).cos()); }
    let mut j = 0;
    for i in 1..nf { let mut b = nf >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= nf { let ang = -2.0 * std::f64::consts::PI / size as f64;
        for st in (0..nf).step_by(size) { for k in 0..size / 2 { let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin()); let (u, v) = (st + k, st + k + size / 2);
            let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr); re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti; } }
        size <<= 1; }
    let df = SR / nf as f64;
    let b = |lo: f64, hi: f64| (((lo / df) as usize)..((hi / df) as usize)).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f64>();
    [b(1000.0, 2500.0), b(2500.0, 5000.0), b(5000.0, 10000.0)]
}

fn main() {
    if std::env::args().any(|a| a == "--cc110") {
        // the owner's case: roll at CC11 = 110, released mid-note -> closing stroke; does the strike component enter?
        let dflt = DrumParams::drum_26(); let mut nocasc = DrumParams::drum_26(); nocasc.casc_k = 0.0;
        for acc in [64.0f32, 90.0, 110.0] {
            let evs = [Ev::Cc(0.05, 26, acc / 127.0), Ev::Cc(0.1, 11, 110.0 / 127.0), Ev::On(0.2, KS_ROLL, 0.2), Ev::On(0.2, 48, 110.0 / 127.0), Ev::Off(2.2, KS_ROLL), Ev::Off(2.8, 48)];
            let a = render(&dflt, &evs, 3.0); let b = render(&nocasc, &evs, 3.0);
            let i0 = (2.2 * SR) as usize; let i1 = i0 + (0.1 * SR) as usize;
            let d: f64 = (i0..i1).map(|i| (a[i] - b[i]).powi(2)).sum(); let e: f64 = (i0..i1).map(|i| b[i].powi(2)).sum();
            println!("CC26 = {acc}: closing stroke velocity {:.0}; strike component share in the 100 ms after it {:.1} dB", (110.0 + (acc - 64.0) / 63.0 * 40.0).min(127.0), 10.0 * (d / e).max(1e-30).log10());
        }
        return;
    }
    std::fs::create_dir_all("out/proto").unwrap();
    let dflt = DrumParams::drum_26();
    let mut nocasc = DrumParams::drum_26(); nocasc.casc_k = 0.0;
    for (pname, p) in [("default", &dflt), ("no strike component", &nocasc)] {
        for &(vel_single, label) in &[(110.0f32, "single vel 110"), (127.0, "single vel 127")] {
            let v = vel_single / 127.0;
            // reference: the single strike on a quiet drum
            let q = render(p, &[Ev::On(0.5, 48, v), Ev::Off(0.8, 48)], 1.2);
            let eq = band_energy(&q, 0.5);
            // case A: a 2 s momentary roll at CC11 = 100, the roll note ends, then the single 0.25 s later
            let a = render(p, &[Ev::Cc(0.1, 11, 100.0 / 127.0), Ev::On(0.2, KS_ROLL, 0.2), Ev::On(0.2, 48, 100.0 / 127.0), Ev::Off(2.2, 48), Ev::Off(2.25, KS_ROLL),
                                Ev::On(2.45, 48, v), Ev::Off(2.75, 48)], 3.2);
            let ea = band_energy(&a, 2.45);
            // case B: roll at CC11 = 115, then the roll is released mid-note -> closing stroke (CC26 = 64, no accent)
            let b = render(p, &[Ev::Cc(0.1, 11, 115.0 / 127.0), Ev::On(0.2, KS_ROLL, 0.2), Ev::On(0.2, 48, v), Ev::Off(2.2, KS_ROLL), Ev::Off(2.6, 48)], 3.0);
            // the closing stroke happens at the release (2.2 s)
            let eb = band_energy(&b, 2.2);
            let d = |e: [f64; 3]| e.iter().zip(&eq).map(|(x, y)| format!("{:+.1}", 10.0 * (x / y).log10())).collect::<Vec<_>>().join(" / ");
            let worst = unsafe { let w = WORST; WORST = 0.0; w };
            unsafe {
                #[allow(static_mut_refs)]
                { TIMES.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
                  let top: Vec<String> = TIMES.iter().take(6).map(|(f, t)| format!("{:.0}%@{:.3}s", f * 100.0, t)).collect();
                  let mut v: Vec<f64> = TIMES.iter().map(|x| x.0).collect(); v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                  println!("    top blocks: {}   median {:.0}%, 99th {:.0}%", top.join(" "), v[v.len() / 2] * 100.0, v[v.len() * 99 / 100] * 100.0);
                  TIMES.clear(); }
            }
            println!("{pname:>20}, {label}: worst 64-sample block {:.0}% of real time;", worst * 100.0);
            println!("{pname:>20}, {label}: after a roll (A) {}   closing stroke (B) {}   [dB re the same strike alone: 1–2.5 / 2.5–5 / 5–10 kHz]", d(ea), d(eb));
            let w = |name: &str, x: &[f64]| wav::write_stereo(&format!("out/proto/roll_{name}.wav"), x, x, SR as u32, Some(1.0)).unwrap();
            if pname == "default" && vel_single == 127.0 { w("A_default", &a); w("B_default", &b); w("single_default", &q); }
        }
    }
}
