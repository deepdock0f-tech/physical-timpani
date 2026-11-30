//! How much changes between ff and fff (R3 settings, Medium, single strikes at TEST_F11): peak, RMS 0–0.5 s, glide,
//! (1,1) share 0.1–0.6 s, high band (2.5–10 kHz) share of the first 30 ms, strike-component level, contact time.
//!   cargo run --release --bin fff_step [-- r3|now]
use timpani_core::instrument::*;
use timpani_core::measure::measure;
use timpani_core::targets::*;
use timpani_core::*;
const SR: f64 = 48000.0;
fn spec_share(x: &[f64], a: f64, b: f64, lo: f64, hi: f64, tlo: f64, thi: f64) -> f64 {
    let (ia, ib) = ((a * SR) as usize, (b * SR) as usize); let seg = &x[ia..ib]; let n = seg.len();
    let nf = (n.next_power_of_two()).max(4096); let df = SR / nf as f64;
    let mut re = vec![0.0; nf]; let mut im = vec![0.0; nf];
    for k in 0..n { re[k] = seg[k] * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / n as f64).cos()); }
    let mut j = 0;
    for i in 1..nf { let mut bb = nf >> 1; while j & bb != 0 { j ^= bb; bb >>= 1; } j |= bb; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= nf { let ang = -2.0 * std::f64::consts::PI / size as f64;
        for st in (0..nf).step_by(size) { for k in 0..size / 2 { let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin()); let (u, v) = (st + k, st + k + size / 2);
            let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr); re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti; } } size <<= 1; }
    let e = |l: f64, h: f64| (((l / df) as usize)..((h / df) as usize).min(nf / 2)).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f64>();
    10.0 * (e(lo, hi) / e(tlo, thi)).log10()
}
fn main() {
    let r3 = { let mut p = DrumParams::drum_26(); p.local_k3_ff = 1e8; p.local_k3_v_lo = vel_to_speed(102.0 / 127.0); p.local_k3_v_hi = vel_to_speed(120.0 / 127.0); p.casc_lvl_cap = 2e-3; p };
    let mut p = if std::env::args().any(|a| a == "now") { DrumParams::drum_26() } else { r3 };
    if let Ok(v) = std::env::var("GATE") { let g: Vec<f64> = v.split(',').map(|x| x.parse().unwrap()).collect(); p.casc_v_lo = vel_to_speed(g[0] / 127.0); p.casc_v_hi = vel_to_speed(g[1] / 127.0); }
    if let Ok(v) = std::env::var("K3V") { let g: Vec<f64> = v.split(',').map(|x| x.parse().unwrap()).collect(); p.local_k3_v_lo = vel_to_speed(g[0] / 127.0); p.local_k3_v_hi = vel_to_speed(g[1] / 127.0); }
    if let Ok(v) = std::env::var("TMS") { p.casc_time_ms = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("PEXP") { p.casc_p = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("KC") { p.casc_k = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("CAP") { p.casc_lvl_cap = v.parse().unwrap(); }
    println!("{:>4} {:>6} {:>8} {:>9} {:>8} {:>10} {:>11} {:>10} {:>9}", "vel", "m/s", "peak dB", "RMS 0.5s", "glide c", "(1,1) sh", "2.5-10k 30ms", "casc lvl", "contact");
    for vel in [102.0, 110.0, 114.0, 118.0, 122.0, 127.0] {
        let v = vel / 127.0; let sp = vel_to_speed(v);
        let mut d = Drum::new(p.clone(), SR); d.out_gain = OUT_GAIN; d.log_contacts = true; d.set_pitch(TEST_F11, 0.0);
        for _ in 0..2400 { d.tick(); }
        d.set_strike_intent(sp);
        d.strike(Strike { mallet: MalletType::MEDIUM, velocity: sp, r: 0.75, theta: 0.18 });
        let x: Vec<f64> = (0..(2.0 * SR) as usize).map(|_| { let (a, b) = d.tick(); 0.5 * (a + b) }).collect();
        let pk = x.iter().fold(0f64, |m, &y| m.max(y.abs()));
        let rms = 10.0 * (x[..(0.5 * SR) as usize].iter().map(|y| y * y).sum::<f64>() / (0.5 * SR)).log10();
        let g = measure(&x, SR, Some(TEST_F11)).glide_cents;
        let sh = spec_share(&x, 0.1, 0.6, TEST_F11 * 0.97, TEST_F11 * 1.03, 40.0, 10000.0);
        let hb = spec_share(&x, 0.0, 0.03, 2500.0, 10000.0, 40.0, 20000.0);
        let c = d.contact_log.first().map(|c| c.0 as f64 / SR * 1e3).unwrap_or(0.0);
        println!("{vel:>4.0} {sp:>6.2} {:>8.1} {rms:>9.1} {g:>8.1} {sh:>10.1} {hb:>11.1} {:>10.2e} {c:>7.2}ms", 20.0 * pk.log10(), d.casc_lvl_max);
    }
}
