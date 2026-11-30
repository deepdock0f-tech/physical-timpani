//! Contact force sample by sample around the mallet's release (owner 2026-11-28: "低いFの強打、アタックにかすかにバチっ").
use timpani_core::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let size: u32 = a.get(1).map(|v| v.parse().unwrap()).unwrap_or(32);
    let hz: f64 = a.get(2).map(|v| v.parse().unwrap()).unwrap_or(87.31);
    let speed: f64 = a.get(3).map(|v| v.parse().unwrap()).unwrap_or(9.45);
    let sr: f64 = std::env::var("SR").ok().and_then(|v| v.parse().ok()).unwrap_or(48000.0);
    let mut pp = DrumParams::drum(size);
    if std::env::var("NOCASC").is_ok() { pp.casc_k = 0.0; }
    if std::env::var("NOPUMP").is_ok() { pp.pump_k = 0.0; }
    if std::env::var("NONOISE").is_ok() { pp.contact_noise = 0.0; }
    if std::env::var("NOBERGER").is_ok() { pp.nonlinear = false; }
    if let Ok(v) = std::env::var("EDGE") { pp.edge_gain = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("HFJ") { pp.hf_j_max = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("ETAS") { pp.pump_eta_s = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("PATCH") { pp.patch_gain = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("PATCHR") { pp.patch_r = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("MICZ") { pp.mic_z = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("MIX") { pp.edge_mix = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("WIN") { pp.edge_win = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("EGAIN") { pp.edge_gain *= v.parse::<f64>().unwrap(); }
    if let Ok(v) = std::env::var("ARC") { pp.edge_arc = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("HCEPS") { pp.hc_eps = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("BTAU") { pp.berger_tau_s = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("BJ") { pp.berger_j_max = v.parse().unwrap(); }
    let mut d = Drum::new(pp, sr);
    d.set_pitch(hz, 0.0);
    for _ in 0..2000 { d.tick(); }
    d.strike(Strike { mallet: MalletType::MEDIUM, velocity: speed, r: 0.75, theta: 0.18 });
    let mut prev = 0.0;
    if let Ok(path) = std::env::var("OUTWAV") {
        let o: Vec<f64> = (0..(1.0 * sr) as usize).map(|_| d.tick().0).collect();
        timpani_core::wav::write_stereo(&path, &o, &o, sr as u32, Some(1.0)).unwrap();
        return;
    }
    let nmax = (420.0 * sr / 48000.0) as usize;
    for n in 0..nmax {
        let (l, _r) = d.tick();
        let f = d.last_force;
        if n % 16 == 0 { eprintln!("{n} strain ΔT/T {:.3}", d.strain()); }
        if n % 8 == 0 || (f == 0.0 && prev > 0.0) || (n as f64 * 48000.0 / sr > 250.0 && (n as f64 * 48000.0 / sr) < 400.0) {
            if n % 4 == 0 || (f == 0.0 && prev > 0.0) { println!("{n:4} {:7.3} ms  F {f:10.3} N  out {l:+.5}", n as f64 / sr * 1000.0); }
        }
        prev = f;
    }
}
