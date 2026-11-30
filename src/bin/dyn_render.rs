//! Five Medium strikes p / mf / f / ff / fff (TEST_VELOCITIES) 2.5 s apart from 0.2 s at TEST_F11, current defaults
//! (or a named experiment), for analysis/dyn_targets.py.   cargo run --release --bin dyn_render [-- name]
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;
pub fn render(p: &DrumParams, m: MalletType) -> (Vec<f64>, Vec<f64>) {
    let sr = 48000.0;
    let mut d = Drum::new(p.clone(), sr); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
    let n = (12.8 * sr) as usize;
    let hits: Vec<usize> = (0..5).map(|k| (0.2 * sr) as usize + (k as f64 * 2.5 * sr) as usize).collect();
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for t in 0..n {
        if let Some(k) = hits.iter().position(|&h| h == t) {
            let v = TEST_VELOCITIES[k].1 as f64; d.set_strike_intent(vel_to_speed(v));
            d.strike(Strike { mallet: m, velocity: vel_to_speed(v), r: 0.75, theta: 0.18 });
        }
        let (a, b) = d.tick(); l.push(a); r.push(b);
    }
    (l, r)
}
fn main() {
    std::fs::create_dir_all("out/proto").unwrap();
    let mut p = DrumParams::drum_26();
    let mut name = String::from("dyn_now");
    // experiments by environment: MICZ (m), PICKR, NOCASC, K3
    if let Ok(v) = std::env::var("MICZ") { p.mic_z = v.parse().unwrap(); name += &format!("_z{v}"); }
    if let Ok(v) = std::env::var("PICKR") { p.pick_r = v.parse().unwrap(); name += &format!("_r{v}"); }
    if let Ok(v) = std::env::var("RADM") { p.rad_m = v.parse().unwrap(); name += &format!("_m{v}"); }
    if std::env::var("NOGRP").is_ok() { p.pick_grp = false; name += "_nogrp"; }
    if let Ok(v) = std::env::var("EDGE") { p.edge_gain = v.parse().unwrap(); name += &format!("_edge{v}"); }
    if let Ok(v) = std::env::var("NOISE") { p.contact_noise = v.parse().unwrap(); name += &format!("_n{v}"); }
    if let Ok(v) = std::env::var("DIST") { p.distance = v.parse().unwrap(); name += &format!("_d{v}"); }
    if let Ok(v) = std::env::var("PUMP") { p.pump_k = v.parse().unwrap(); name += &format!("_pump{v}"); }
    if let Ok(v) = std::env::var("PUMPB") { p.pump_beta = v.parse().unwrap(); name += &format!("_b{v}"); }
    if let Ok(v) = std::env::var("PUMPE") { p.pump_eta = v.parse().unwrap(); name += &format!("_e{v}"); }
    if let Ok(v) = std::env::var("PUMPJ") { p.pump_j0 = v.parse().unwrap(); name += &format!("_j{v}"); }
    if let Ok(v) = std::env::var("PATCHR") { p.patch_r = v.parse().unwrap(); name += &format!("_pr{v}"); }
    if let Ok(v) = std::env::var("PATCH") { p.patch_gain = v.parse().unwrap(); name += &format!("_patch{v}"); }
    if let Ok(v) = std::env::var("DIRECT") { p.direct_gain = v.parse().unwrap(); name += &format!("_dir{v}"); }
    if let Ok(v) = std::env::var("SREF") { p.pump_sref = v.parse().unwrap(); name += &format!("_sref{v}"); }
    if let Ok(v) = std::env::var("ETAS") { p.pump_eta_s = v.parse().unwrap(); name += &format!("_es{v}"); }
    if let Ok(v) = std::env::var("ARC") { p.edge_arc = v.parse().unwrap(); name += &format!("_arc{v}"); }
    if let Ok(v) = std::env::var("MIX") { p.edge_mix = v.parse().unwrap(); name += &format!("_mix{v}"); }
    if let Ok(v) = std::env::var("WIN") { p.edge_win = v.parse().unwrap(); name += &format!("_win{v}"); }
    if let Ok(v) = std::env::var("EGAIN") { p.edge_gain *= v.parse::<f64>().unwrap(); name += &format!("_eg{v}"); }
    if let Ok(v) = std::env::var("BETA") { p.rad_beta = v.parse().unwrap(); name += &format!("_b{v}"); }
    if let Ok(v) = std::env::var("IMP") { p.impact_gain = v.parse().unwrap(); name += &format!("_i{v}"); }
    if std::env::var("NOCASC").is_ok() { p.casc_k = 0.0; name += "_nocasc"; }
    if let Ok(v) = std::env::var("K3") { p.local_k3 = v.parse().unwrap(); name += &format!("_k{v}"); }
    let mut m = match std::env::var("MALLET").as_deref() { Ok("soft") => MalletType::SOFT, Ok("hard") => MalletType::HARD, Ok("wood") => MalletType::WOOD, _ => MalletType::MEDIUM };
    if let Ok(v) = std::env::var("MALLET") { name += &format!("_{v}"); }
    if let Ok(v) = std::env::var("CORE") { // "k_c(at δ=1mm scale for α=2.3),alpha,core_mm,core_k,mass"
        let c: Vec<f64> = v.split(',').map(|x| x.parse().unwrap()).collect();
        m = MalletType { k_c: c[0] * (1e-3f64).powf(2.3 - c[1]), alpha: c[1], core_d: c[2] * 1e-3, core_k: c[3], core_alpha: if c.len() > 5 { c[5] } else { 1.5 }, mass: c[4], ..m };
        name += &format!("_core{v}");
    }
    if let Ok(v) = std::env::var("CORE2") { // "core_mm,core_k,core_alpha" on the chosen mallet only
        let c: Vec<f64> = v.split(',').map(|x| x.parse().unwrap()).collect();
        m.core_d = c[0] * 1e-3; m.core_k = c[1]; m.core_alpha = c[2];
        name += &format!("_c2{v}");
    }
    if let Ok(v) = std::env::var("RC") { m.r_contact = v.parse().unwrap(); name += &format!("_rc{v}"); }
    let (l, r) = render(&p, m);
    wav::write_stereo(&format!("out/proto/{name}.wav"), &l, &r, 48000, Some(1.0)).unwrap();
    println!("wrote out/proto/{name}.wav");
}
