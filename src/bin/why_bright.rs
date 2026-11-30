//! Where does a soft strike's 1–2.5 kHz come from? p strike (Medium, TEST_F11, defaults without the strike component):
//! output split by the frequency of the modes; and the spectrum of the contact force itself.
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;
const SR: f64 = 48000.0;
fn spec(x: &[f64]) -> (Vec<f64>, f64) {
    let n = x.len(); let nf = 8192; let df = SR / nf as f64;
    let mut re = vec![0.0; nf]; let mut im = vec![0.0; nf];
    for k in 0..n.min(nf) { re[k] = x[k] * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / n as f64).cos()); }
    let mut j = 0;
    for i in 1..nf { let mut b = nf >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); im.swap(i, j); } }
    let mut size = 2;
    while size <= nf { let ang = -2.0 * std::f64::consts::PI / size as f64;
        for st in (0..nf).step_by(size) { for k in 0..size / 2 { let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin()); let (u, v) = (st + k, st + k + size / 2);
            let (tr, ti) = (re[v] * wr - im[v] * wi, re[v] * wi + im[v] * wr); re[v] = re[u] - tr; im[v] = im[u] - ti; re[u] += tr; im[u] += ti; } } size <<= 1; }
    ((0..nf / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect(), df)
}
fn band(ps: &[f64], df: f64, lo: f64, hi: f64) -> f64 { ps[(lo / df) as usize..((hi / df) as usize).min(ps.len())].iter().sum() }
fn main() {
    let mut p = DrumParams::drum_26(); p.casc_k = 0.0;
    for (dn, vel) in [("p", TEST_VELOCITIES[0].1), ("fff", TEST_VELOCITIES[4].1)] {
        let mut d = Drum::new(p.clone(), SR); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
        for _ in 0..2400 { d.tick(); }
        let sp = vel_to_speed(vel as f64); d.set_strike_intent(sp);
        d.strike(Strike { mallet: MalletType::MEDIUM, velocity: sp, r: 0.75, theta: 0.18 });
        let nm = d.n_modes(); let n = (0.03 * SR) as usize;
        let edges = [0.0, 300.0, 1000.0, 2500.0, 5000.0, 1e9];
        let mut groups = vec![vec![0.0; n]; 5]; let mut force = vec![0.0; n]; let mut total = vec![0.0; n];
        for t in 0..n {
            d.tick(); force[t] = d.last_force;
            for i in 0..nm {
                let f = d.mode_freq(i); let g = (0..5).find(|&k| f >= edges[k] && f < edges[k + 1]).unwrap();
                let y = d.pick_weight(0, i) * d.mode_vel(i); groups[g][t] += y; total[t] += y;
            }
        }
        let (pt, df) = spec(&total); let tot = band(&pt, df, 40.0, 20000.0);
        println!("== {dn}: share of the output's 1–2.5 kHz (first 30 ms) by the modes' own frequency, dB re all bands");
        for (k, g) in groups.iter().enumerate() {
            let (ps, _) = spec(g);
            println!("  modes {:>5.0}–{:<5.0} Hz: output 1–2.5 kHz {:6.1} dB, output 40–300 Hz {:6.1} dB", edges[k], edges[k + 1].min(99999.0), 10.0 * (band(&ps, df, 1000.0, 2500.0) / tot).log10(), 10.0 * (band(&ps, df, 40.0, 300.0) / tot).log10());
        }
        let (pf, _) = spec(&force); let ft = band(&pf, df, 0.0, 20000.0);
        let contact = force.iter().filter(|&&f| f > 0.0).count() as f64 / SR * 1e3;
        println!("  contact force: {contact:.2} ms; 1–2.5 kHz {:.1} dB, 2.5–5 kHz {:.1} dB re its total", 10.0 * (band(&pf, df, 1000.0, 2500.0) / ft).log10(), 10.0 * (band(&pf, df, 2500.0, 5000.0) / ft).log10());
    }
}
