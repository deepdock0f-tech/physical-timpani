//! Renderer for analysis/fit_mallet.py: five Medium-type strikes, each from silence, 1.6 s each, mono (L+R)/2 as f32.
//!   fit_render out.f32 k_c alpha lambda mass speed_p speed_mf speed_f speed_ff speed_fff casc(0|1) [mic_z m] [gamma_int] [gamma_int_f2] [gamma_int_exp] [rad_output 0|1] [rad_m] [pick_r] [pick_th] [edge_gain] [contact_noise] [noise_beta] [base mallet medium|wood|hard|soft] [r_contact m] [hf_j_max] [hf_min_rc] [hf_per_band]
//! k_c is given at the δ = 1 mm scale of α = 2.3 (force at 1 mm stays comparable when α changes).
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;
use std::io::Write;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let v: Vec<f64> = a[2..11].iter().map(|x| x.parse().unwrap()).collect();
    let casc = a.get(11).map(|x| x == "1").unwrap_or(false);
    let sr = 48000.0;
    let mut p = DrumParams::drum_26(); if !casc { p.casc_k = 0.0; }
    if let Some(z) = a.get(12) { p.mic_z = z.parse().unwrap(); } // microphone height above the head, m
    if let Some(g) = a.get(13) { p.gamma_int = g.parse().unwrap(); }   // internal loss, constant part (1/s)
    if let Some(g) = a.get(14) { p.gamma_int_f2 = g.parse().unwrap(); } // internal loss, (f/1 kHz)^exp part (1/s)
    if let Some(g) = a.get(15) { p.gamma_int_exp = g.parse().unwrap(); }
    if let Some(g) = a.get(16) { p.rad_output = g == "1"; }   // output = radiated power of each mode (radiation table)
    if let Some(g) = a.get(17) { p.rad_m = g.parse().unwrap(); }
    if let Some(g) = a.get(18) { p.pick_r = g.parse().unwrap(); }
    if let Some(g) = a.get(19) { let t: f64 = g.parse().unwrap(); p.pick_th = [t, t]; } // one pickup angle for both channels
    if let Some(g) = a.get(20) { p.edge_gain = g.parse().unwrap(); }
    if let Some(g) = a.get(21) { p.contact_noise = g.parse().unwrap(); }
    if let Some(g) = a.get(22) { p.noise_beta = g.parse().unwrap(); }
    let base = match a.get(23).map(|x| x.as_str()) { Some("wood") => MalletType::WOOD, Some("hard") => MalletType::HARD, Some("soft") => MalletType::SOFT, _ => MalletType::MEDIUM };
    let mut m = MalletType { k_c: v[0] * (1e-3f64).powf(2.3 - v[1]), alpha: v[1], lambda: v[2], mass: v[3], ..base };
    if let Some(rc) = a.get(24) { m.r_contact = rc.parse().unwrap(); }
    let _ = &mut p;
    if let Some(h) = a.get(25) { p.hf_j_max = h.parse().unwrap(); }
    if let Some(h) = a.get(26) { p.hf_min_rc = h.parse().unwrap(); }
    if let Some(h) = a.get(27) { p.hf_per_band = h.parse().unwrap(); }
    if let Ok(v) = std::env::var("PUMP") { p.pump_k = v.parse().unwrap(); p.pump_beta = 0.5; p.pump_eta = std::env::var("PUMPE").ok().and_then(|x| x.parse().ok()).unwrap_or(0.02); }
    if let Ok(v) = std::env::var("RAYLEIGH") { p.rayleigh = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("STICK") { let c: Vec<f64> = v.split(',').map(|x| x.parse().unwrap()).collect(); p.stick_gain = c[0]; p.stick_f1 = c[1]; p.stick_q = c[2]; }
    if std::env::var("NOGRP").is_ok() { p.pick_grp = false; }
    if let Ok(v) = std::env::var("JMAX") { p.j_max = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("MICZ") { p.mic_z = v.parse().unwrap(); }
    let mut d = Drum::new(p, sr);
    let n = (1.6 * sr) as usize;
    let mut out: Vec<f32> = Vec::with_capacity(5 * n);
    for k in 0..5 {
        d.silence(); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
        let sp = v[4 + k]; d.set_strike_intent(sp);
        for _ in 0..480 { let (l, r) = d.tick(); out.push((0.5 * (l + r)) as f32); }
        d.strike(Strike { mallet: m, velocity: sp, r: 0.75, theta: 0.18 });
        for _ in 480..n { let (l, r) = d.tick(); out.push((0.5 * (l + r)) as f32); }
    }
    let mut f = std::fs::File::create(&a[1]).unwrap();
    let bytes: Vec<u8> = out.iter().flat_map(|x| x.to_le_bytes()).collect();
    f.write_all(&bytes).unwrap();
}
